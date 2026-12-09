//! # System Call Interface
//!
//! Handles x86_64 `syscall`/`sysret` configuration and the low-level entry point.

use crate::ipc::message::MessageRegisters;
use crate::sched::lifetime::{self, SwitchTarget, TcbIdentity};
use crate::sched::scheduler::{self, SwitchCompletion, THREADS};
use crate::sched::tcb::ThreadState;
use core::arch::asm;

// MSR registers
const IA32_EFER: u32 = 0xC000_0080;
const IA32_STAR: u32 = 0xC000_0081;
const IA32_LSTAR: u32 = 0xC000_0082;
const IA32_FMASK: u32 = 0xC000_0084;
const IA32_GS_BASE: u32 = 0xC000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xC000_0102;

/// Initialize system call MSRs for a specific core.
pub fn init_core(cpu_id: usize) {
    // Defensive: CPU_LOCAL has 4 entries; skip if out of range (matches
    // the guard in tss::init_core). Without the r02b-i1-logical-topology
    // feature, cpu_id may be a raw APIC ID > 3 on non-contiguous hardware.
    if cpu_id >= 4 {
        return;
    }
    unsafe {
        // Enable SCE (System Call Enable) in EFER
        let mut efer_low: u32;
        let mut efer_high: u32;
        asm!("rdmsr", in("ecx") IA32_EFER, out("eax") efer_low, out("edx") efer_high);
        efer_low |= 1; // Bit 0 is SCE
        asm!("wrmsr", in("ecx") IA32_EFER, in("eax") efer_low, in("edx") efer_high);

        // Configure STAR: CS/SS for user and kernel mode
        // AMD SYSRET does not force RPL=3 on SS. It just sets SS = STAR[63:48] + 8.
        // Therefore, STAR[63:48] MUST include RPL=3 so that SS ends up with RPL=3.
        let kernel_cs = 0x08u16; // KCode (index 1)
        let sysret_cs = 0x13u16; // UCode (0x20) - 16 = 0x10, but we MUST add RPL=3!
        let star_high: u32 = ((sysret_cs as u32) << 16) | (kernel_cs as u32);
        asm!("wrmsr", in("ecx") IA32_STAR, in("eax") 0, in("edx") star_high);

        // LSTAR: System call entry point
        let lstar = syscall_entry as *const () as usize as u64;
        asm!("wrmsr", in("ecx") IA32_LSTAR, in("eax") lstar as u32, in("edx") (lstar >> 32) as u64 as u32);

        // FMASK: Clear IF (interrupts disabled) upon syscall
        let fmask = 0x200; // IF flag
        asm!("wrmsr", in("ecx") IA32_FMASK, in("eax") fmask, in("edx") 0);

        // GS_BASE & KERNEL_GS_BASE: Point to CPU_LOCAL[cpu_id] for stack switching
        let gs_base = &raw mut CPU_LOCAL[cpu_id] as usize as u64;
        asm!("wrmsr", in("ecx") IA32_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
        asm!("wrmsr", in("ecx") IA32_KERNEL_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
    }
}

/// Initialize system call MSRs on BSP.
pub fn init() {
    init_core(0);
    crate::serial_println!("[KERN] System call interface (syscall/sysret) configured");
}

/// System call entry point (trampoline).
///
/// Preserves registers, switches stack, and calls the Rust dispatcher.
#[unsafe(naked)]
pub unsafe extern "C" fn syscall_entry() {
    core::arch::naked_asm!(
        // Switch to kernel stack
        "swapgs",
        "mov gs:[0], rsp",       // Save user RSP into GS base struct
        "mov rsp, gs:[8]",       // Load kernel RSP from GS base struct

        // Push SyscallFrame
        "push rcx",              // User RIP
        "push r11",              // User RFLAGS
        "push gs:[0]",           // User RSP
        "push r15",
        "push r14",
        "push r13",
        "push r12",
        "push r10",
        "push r9",
        "push r8",
        "push rbp",
        "push rbx",
        "push rdi",
        "push rsi",
        "push rdx",
        "push rax",              // Syscall number

        // Check if fastpath candidate
        "cmp rax, 33",           // SYS_CALL
        "je 10f",
        "cmp rax, 34",           // SYS_REPLY_RECV
        "je 10f",
        "jmp 11f",               // Go to slowpath

        "10:",
        // Call fastpath lookup
        "mov rdi, rsp",          // Pass SyscallFrame pointer
        "call {try_fastpath_lookup}",

        "cmp rax, 1",
        "je 20f",                // Success! Switch context and return

        "11:",
        // Slow path: Dispatch to Rust
        "mov rdi, rsp",
        "call {dispatcher}",

        // Restore context from SyscallFrame
        "add rsp, 8",            // Skip RAX
        "pop rdx",
        "pop rsi",
        "pop rdi",
        "pop rbx",
        "pop rbp",
        "pop r8",
        "pop r9",
        "pop r10",
        "pop r12",
        "pop r13",
        "pop r14",
        "pop r15",

        "mov r11, [rsp + 8]",    // user RFLAGS
        "mov rcx, [rsp + 16]",   // user RIP
        "mov rsp, [rsp]",        // user RSP
        "swapgs",
        "sysretq",

        "20:",
        // Fastpath success!
        // Write mock switch_to frame on current thread's stack (below the SyscallFrame at rsp)
        // so that if it is resumed via slowpath switch_to, it returns to fastpath_resume_trampoline.
        "lea rax, [rip + {fastpath_resume}]",
        "mov [rsp - 8], rax",
        "mov qword ptr [rsp - 16], 0", // r15
        "mov qword ptr [rsp - 24], 0", // r14
        "mov qword ptr [rsp - 32], 0", // r13
        "mov qword ptr [rsp - 40], 0", // r12
        "mov qword ptr [rsp - 48], 0", // rbp
        "mov qword ptr [rsp - 56], 0", // rbx

        // Switch CR3 to target VSpace
        "mov rax, gs:[24]",      // Target CR3
        "mov cr3, rax",          // Switch CR3

        // Switch stack pointer to target thread's kernel stack frame
        "mov rsp, gs:[88]",      // rsp = target's SyscallFrame pointer

        // AUD-055: publish the outgoing context only after CR3 and RSP have
        // moved to the incoming thread. This runs on the incoming stack.
        "sub rsp, 8",
        "call {complete_fastpath_switch}",
        "add rsp, 8",

        // Restore target's callee-saved registers from its SyscallFrame
        "mov rbp, [rsp + 40]",
        "mov rbx, [rsp + 32]",
        "mov r12, [rsp + 72]",
        "mov r13, [rsp + 80]",
        "mov r14, [rsp + 88]",
        "mov r15, [rsp + 96]",

        // Load payload registers from gs:
        "mov rax, gs:[56]",      // Target RAX
        "mov rsi, gs:[64]",      // Target RSI
        "mov rdi, gs:[72]",      // Target RDI
        "mov rdx, gs:[80]",      // Target RDX

        // Restore target's user state and switch stack to user stack
        "mov r11, [rsp + 112]",  // target user RFLAGS
        "mov rcx, [rsp + 120]",  // target user RIP
        "mov rsp, [rsp + 104]",  // target user RSP

        "swapgs",
        "sysretq",

        dispatcher = sym crate::syscall::dispatch,
        try_fastpath_lookup = sym try_fastpath_lookup,
        fastpath_resume = sym crate::arch::x86_64::context::fastpath_resume_trampoline,
        complete_fastpath_switch = sym complete_fastpath_switch,
    );
}

#[derive(Clone, Copy)]
struct FastpathSwitch {
    completion: SwitchCompletion,
    old_vspace: u64,
    new_vspace: u64,
}

static mut FASTPATH_SWITCH: [Option<FastpathSwitch>; 4] = [None; 4];

/// Runs in the incoming thread's context after the fastpath assembly has
/// installed its CR3 and kernel stack. Completes the outgoing TCB exactly once.
#[unsafe(no_mangle)]
pub extern "C" fn complete_fastpath_switch() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    crate::mm::tlb::synchronize_current_vspace(cpu);
    let record = unsafe { FASTPATH_SWITCH[cpu].take() };
    if let Some(record) = record {
        crate::mm::vmm::update_vspace_affinity(
            crate::mm::address::PhysAddr::new(record.old_vspace),
            crate::mm::address::PhysAddr::new(record.new_vspace),
            cpu,
        );
        scheduler::complete_switch_out_record(record.completion);
    }
}

/// Struct placed at KERNEL_GS_BASE to handle stack switching.
#[repr(C)]
pub struct CpuLocal {
    pub user_rsp: u64,             // offset 0
    pub kernel_rsp: u64,           // offset 8
    pub usercopy_recover_rip: u64, // offset 16
    pub target_cr3: u64,           // offset 24
    pub target_rsp: u64,           // offset 32
    pub target_rip: u64,           // offset 40
    pub target_rflags: u64,        // offset 48
    pub target_rax: u64,           // offset 56
    pub target_rsi: u64,           // offset 64
    pub target_rdi: u64,           // offset 72
    pub target_rdx: u64,           // offset 80
    pub target_kframe: u64,        // offset 88
    pub usercopy_start_rip: u64,   // offset 96
    pub usercopy_end_rip: u64,     // offset 104
}

pub static mut CPU_LOCAL: [CpuLocal; 4] = [
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
];

pub fn set_kernel_stack(rsp: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    unsafe {
        CPU_LOCAL[cpu].kernel_rsp = rsp;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn try_fastpath_lookup(frame: &mut crate::syscall::SyscallFrame) -> u64 {
    crate::sched::scheduler::clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();
    // Defensive: without r02b-i1-logical-topology, cpu may be a raw APIC
    // ID > 3. Fall back to slowpath instead of OOB-accessing CORE_QUEUES.
    if cpu >= 4 {
        return 0;
    }
    crate::mm::tlb::synchronize_current_vspace(cpu);
    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return 0,
    };

    // Lane 7 sec19: try-take EDIT before the first THREADS lock
    // (sec12 option (a)); bail to the slowpath while holding
    // nothing when a funnel editor owns EDIT. The guard drops
    // after the REPLY_RECV copy below, before any blocking
    // re-lock in the chained arm.
    let _edit_guard = match crate::mm::vmm::try_page_table_edit_locked() {
        Some(guard) => guard,
        None => return 0,
    };

    let mut current_thread_lock = THREADS[current_idx].lock();
    let current_entry = match current_thread_lock.as_mut() {
        Some(entry) => entry,
        None => return 0,
    };

    if current_entry.sched_ctx.remaining == 0 {
        return 0;
    }

    if frame.rax == 33 {
        // SYS_CALL
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0; // fastpath doesn't support extra words/caps
        }

        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => cap.object_ref,
            _ => return 0,
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let endpoint_cap = match cap_space.lookup_slot_cap(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::WRITE) =>
            {
                cap
            }
            _ => return 0,
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => return 0,
        };

        let receiver_idx = match ep.recv_head() {
            Some(idx) => idx,
            None => return 0,
        };

        let mut receiver_lock = match THREADS[receiver_idx].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let receiver_entry = match receiver_lock.as_mut() {
            Some(entry) => entry,
            None => return 0,
        };

        if receiver_entry.tcb.is_migrating
            || receiver_entry.tcb.dying
            || receiver_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu
            || receiver_entry.tcb.active_on_cpu.is_some()
            || receiver_entry.tcb.state != ThreadState::BlockedOnReceive
        {
            return 0;
        }

        let rx_frame_addr = receiver_entry.tcb.syscall_frame;
        if rx_frame_addr == 0 {
            return 0;
        }
        let rx_frame = unsafe { &mut *(rx_frame_addr as *mut crate::syscall::SyscallFrame) };
        if rx_frame.rax != 34 {
            // SYS_REPLY_RECV
            return 0;
        }

        let current_identity = TcbIdentity::new(current_idx, current_entry.tcb.generation);
        let receiver_identity = TcbIdentity::new(receiver_idx, receiver_entry.tcb.generation);
        if lifetime::claim_blocked_handoff(
            receiver_entry.tcb.state,
            receiver_entry.tcb.active_on_cpu,
            receiver_entry.tcb.assigned_cpu,
            cpu as u8,
            receiver_entry.tcb.is_migrating,
            receiver_entry.tcb.dying,
        )
        .is_err()
        {
            return 0;
        }

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };

        let peer = match ep.pop_recv_already_locked(receiver_idx, receiver_entry) {
            Some(peer) => peer,
            None => return 0,
        };
        if peer.idx != receiver_idx || peer.generation != receiver_identity.generation {
            return 0;
        }

        // Fastpath success!
        // Save caller's context and enter the quiescence fence; the completion
        // hook runs in the incoming context after CR3/RSP move.
        current_entry.tcb.context.rip = frame.user_rip;
        current_entry.tcb.context.rsp = frame.user_rsp;
        current_entry.tcb.context.rflags = frame.user_rflags;
        let completion = match scheduler::begin_switch_out_locked(
            current_entry,
            current_idx,
            cpu as usize,
            SwitchTarget::Blocked(ThreadState::BlockedOnReceive),
        ) {
            Ok(completion) => completion,
            Err(_) => {
                // Drop the receiver THREADS guard before push_recv:
                // its blocking locks would self-deadlock on the held
                // receiver slot (sec21).
                drop(receiver_lock);
                ep.push_recv(receiver_idx);
                return 0;
            }
        };
        current_entry.tcb.set_reply_target(receiver_idx, receiver_identity.generation);
        receiver_entry.tcb.set_reply_target(current_idx, current_identity.generation);

        let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
        current_entry.tcb.syscall_frame = frame_addr;

        // Populate switch_ctx for slowpath resume
        current_entry.switch_ctx.rsp = frame_addr - 56;

        receiver_entry.tcb.state = ThreadState::Running;
        receiver_entry.tcb.active_on_cpu = Some(cpu as u8);

        q.current = Some(receiver_idx);
        receiver_entry.sched_ctx.replenish(q.local_ticks);

        let sender_tid = current_entry.tcb.tid;

        let old_vspace = current_entry.tcb.vspace_root;
        let new_vspace = receiver_entry.tcb.vspace_root;
        unsafe {
            FASTPATH_SWITCH[cpu] = Some(FastpathSwitch {
                completion,
                old_vspace: old_vspace.as_u64(),
                new_vspace: new_vspace.as_u64(),
            });
        }

        unsafe {
            // Update CPU_LOCAL and TSS with receiver's kernel stack top!
            let rx_kstack = receiver_entry.tcb.kernel_stack_top;
            CPU_LOCAL[cpu].kernel_rsp = rx_kstack;
            crate::arch::x86_64::tss::set_rsp0(rx_kstack);

            CPU_LOCAL[cpu].target_cr3 = receiver_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = rx_frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = rx_frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = rx_frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = frame.rsi; // message word0
            CPU_LOCAL[cpu].target_rsi = sender_tid;
            CPU_LOCAL[cpu].target_rdi = endpoint_cap.badge;
            CPU_LOCAL[cpu].target_rdx = frame.rdx; // label
            CPU_LOCAL[cpu].target_kframe = rx_frame_addr;
        }

        // crate::serial_println!("[FASTPATH CALL] current_idx={} -> receiver_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
        //     current_idx, receiver_idx, rx_frame.user_rip, rx_frame.user_rsp, frame.rsi);

        crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
        return 1;
    } else if frame.rax == 34 {
        // SYS_REPLY_RECV
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0;
        }

        let reply_identity = match current_entry.tcb.take_reply_target_any() {
            Some(identity) => identity,
            None => return 0,
        };
        let reply_idx = reply_identity.index;

        let mut client_lock = match THREADS[reply_idx].try_lock() {
            Some(lk) => lk,
            None => {
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };
        let client_entry = match client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        if client_entry.tcb.generation != reply_identity.generation
            || client_entry.tcb.dying
            || client_entry.tcb.active_on_cpu.is_some()
        {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        if client_entry.tcb.is_migrating {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        if client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        if client_entry.tcb.state != ThreadState::BlockedOnReceive {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        let tx_frame_addr = client_entry.tcb.syscall_frame;
        if tx_frame_addr == 0 {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }
        let tx_frame = unsafe { &mut *(tx_frame_addr as *mut crate::syscall::SyscallFrame) };

        current_entry.tcb.syscall_frame = frame as *mut crate::syscall::SyscallFrame as u64;

        // Perform reply usercopy if client is not in SYS_CALL (which uses registers)
        if tx_frame.rax != 33 {
            // SYS_CALL
            let tx_out_ptr = tx_frame.rsi;
            if tx_out_ptr != 0 {
                let msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
                let slots = [0u64; 3];
                let _ = crate::syscall::write_recv_output(tx_out_ptr, 0, &msg, &slots, 0);
            }
        }
        // Lane 7 sec19: EDIT spans the peer copy only on this arm;
        // drop it before CAP_SPACE / push_ready below.
        drop(_edit_guard);

        // Try to pop next client
        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => cap.object_ref,
            _ => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };
        let endpoint_cap = match cap_space.lookup_slot_cap(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::READ) =>
            {
                cap
            }
            _ => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        let next_client_idx = match ep.send_head() {
            Some(idx) => idx,
            None => {
                let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
                    Some(lk) => lk,
                    None => {
                        drop(client_lock);
                        current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                        return 0;
                    }
                };

                current_entry.tcb.context.rip = frame.user_rip;
                current_entry.tcb.context.rsp = frame.user_rsp;
                current_entry.tcb.context.rflags = frame.user_rflags;
                let completion = match scheduler::begin_switch_out_locked(
                    current_entry,
                    current_idx,
                    cpu as usize,
                    SwitchTarget::Blocked(ThreadState::BlockedOnReceive),
                ) {
                    Ok(completion) => completion,
                    Err(_) => {
                        drop(client_lock);
                        drop(current_thread_lock);
                        ep.push_recv(current_idx);
                        return 0;
                    }
                };

                // Populate switch_ctx for slowpath resume
                let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
                current_entry.tcb.syscall_frame = frame_addr;
                current_entry.switch_ctx.rsp = frame_addr - 56;

                client_entry.tcb.state = ThreadState::Running;
                client_entry.tcb.active_on_cpu = Some(cpu as u8);

                q.current = Some(reply_idx);
                client_entry.sched_ctx.replenish(q.local_ticks);

                let old_vspace = current_entry.tcb.vspace_root;
                let new_vspace = client_entry.tcb.vspace_root;
                unsafe {
                    FASTPATH_SWITCH[cpu] = Some(FastpathSwitch {
                        completion,
                        old_vspace: old_vspace.as_u64(),
                        new_vspace: new_vspace.as_u64(),
                    });
                }

                unsafe {
                    // Update CPU_LOCAL and TSS with client's kernel stack top!
                    let client_kstack = client_entry.tcb.kernel_stack_top;
                    CPU_LOCAL[cpu].kernel_rsp = client_kstack;
                    crate::arch::x86_64::tss::set_rsp0(client_kstack);

                    CPU_LOCAL[cpu].target_cr3 = client_entry.tcb.vspace_root.as_u64();
                    CPU_LOCAL[cpu].target_rsp = tx_frame.user_rsp;
                    CPU_LOCAL[cpu].target_rip = tx_frame.user_rip;
                    CPU_LOCAL[cpu].target_rflags = tx_frame.user_rflags;
                    CPU_LOCAL[cpu].target_rax = frame.rsi; // reply word0
                    CPU_LOCAL[cpu].target_rsi = 0;
                    CPU_LOCAL[cpu].target_rdi = 0;
                    CPU_LOCAL[cpu].target_rdx = frame.rdx; // reply label
                    CPU_LOCAL[cpu].target_kframe = tx_frame_addr;
                }

                // Drop client_lock and current_thread_lock before push_recv to avoid self-deadlock!
                drop(client_lock);
                drop(current_thread_lock);

                ep.push_recv(current_idx);

                // crate::serial_println!("[FASTPATH REPLY] current_idx={} -> client_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
                //     current_idx, reply_idx, tx_frame.user_rip, tx_frame.user_rsp, frame.rsi);

                crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
                return 1;
            }
        };

        let mut next_client_lock = match THREADS[next_client_idx].try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };
        let next_client_entry = match next_client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        if next_client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu
            || next_client_entry.tcb.dying
            || next_client_entry.tcb.is_migrating
            || next_client_entry.tcb.active_on_cpu.is_some()
            || next_client_entry.tcb.state != ThreadState::BlockedOnSend
        {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        let next_frame_addr = next_client_entry.tcb.syscall_frame;
        if next_frame_addr == 0 {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }
        let next_frame = unsafe { &mut *(next_frame_addr as *mut crate::syscall::SyscallFrame) };

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };

        let next_peer = match ep.pop_send_already_locked(next_client_idx, next_client_entry) {
            Some(peer) => peer,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };
        if next_peer.idx != next_client_idx
            || next_peer.generation != next_client_entry.tcb.generation
        {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
            return 0;
        }

        // Update old client's reply registers in its SyscallFrame
        tx_frame.rax = frame.rsi;
        tx_frame.rsi = 0;
        tx_frame.rdi = 0;
        tx_frame.rdx = frame.rdx;

        // Transition the old (quiescent) client to Ready.
        client_entry.tcb.state = ThreadState::Ready;
        client_entry.tcb.active_on_cpu = None;
        let client_identity = TcbIdentity::new(reply_idx, reply_identity.generation);
        drop(client_lock);
        // Lane 7 sec13 (wave 15): quiet site — plain removal of the
        // former reply-chain serial print (sec12 audit, condition 2),
        // matching the sec11 validator-print removal. The enqueue
        // attempt and its internal stale-event accounting are
        // unchanged; only the result discard and logging changed, so
        // no serial output can run under a prospective EDIT hold
        // here. Shape: the `push_ready_checked_inner` result is
        // discarded via `let _ =`.
        let _ = crate::sched::scheduler::push_ready_checked_inner(
            &mut q,
            cpu as usize,
            reply_idx,
            client_identity,
        );

        // Next client becomes BlockedOnReceive (waiting for server reply)
        next_client_entry.tcb.state = ThreadState::BlockedOnReceive;
        let next_identity =
            TcbIdentity::new(next_client_idx, next_client_entry.tcb.generation);
        let server_identity = TcbIdentity::new(current_idx, current_entry.tcb.generation);
        current_entry.tcb.set_reply_target(next_identity.index, next_identity.generation);
        next_client_entry.tcb.set_reply_target(server_identity.index, server_identity.generation);

        // Deliver new client's message to server
        // NO usercopy for server! It's registers-only!
        let next_tid = next_client_entry.tcb.tid;

        // Server stays Running. Since server is current thread, no kernel stack switch is needed.
        unsafe {
            CPU_LOCAL[cpu].target_cr3 = current_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = next_frame.rsi; // new client's word0
            CPU_LOCAL[cpu].target_rsi = next_tid;
            CPU_LOCAL[cpu].target_rdi = endpoint_cap.badge;
            CPU_LOCAL[cpu].target_rdx = next_frame.rdx; // new client's label
            CPU_LOCAL[cpu].target_kframe = frame as *mut crate::syscall::SyscallFrame as u64;
        }

        // crate::serial_println!("[FASTPATH CALL NEXT] current_idx={} stays running, next_client={} -> server, rip={:#x}, rsp={:#x}",
        //     current_idx, next_client_idx, frame.user_rip, frame.user_rsp);

        crate::mm::tlb::publish_pending_vspace(cpu, current_entry.tcb.vspace_root);
        return 1;
    }

    0
}
