import sys

def C(s):
    if isinstance(s, str):
        return s.replace('\n', '\r\n').encode()
    return s.replace(b'\n', b'\r\n')

def patch(path, pairs, inserts):
    data = open(path, 'rb').read()
    assert b'\r\n' in data, path
    for anchor, text in inserts:
        anchor = C(anchor)
        assert data.count(anchor) == 1, (path, anchor[:40])
        data = data.replace(anchor, C(text))
    for old, new in pairs:
        old = C(old)
        assert data.count(old) == 1, (path, old[:60])
        data = data.replace(old, C(new))
    open(path, 'wb').write(data)
    print(path, "patched")

infra = '''// --- L13-9: consume-provenance ring -----------------------------------
// The storage-profile kernel #PF at RIP=0 (lane07, kept alive through
// L13-7/L13-8) showed a `ret` consuming a zeroed slot on a live kernel
// stack while every validator stayed silent. To name the producer/
// consumer pair on the next recurrence, every path that hands the CPU
// another thread's frame records the tuple here; the fatal fault path
// drains the rings so the last consume before the crash is
// self-describing. Per-cpu rings: writers never share state across
// cores (a fault-side reader may still tear a foreign entry -- the seq
// field exposes that honestly).
#[derive(Clone, Copy)]
pub struct SwTraceEntry {
    pub seq: u64,
    pub kind: u8,
    pub cpu: u8,
    pub old_idx: i64,
    pub new_idx: i64,
    pub new_rsp: u64,
    pub ret_slot: u64,
}

const SWTRACE_CAP: usize = 8;

const SWTRACE_EMPTY: SwTraceEntry = SwTraceEntry {
    seq: 0,
    kind: 0,
    cpu: 0,
    old_idx: -1,
    new_idx: -1,
    new_rsp: 0,
    ret_slot: 0,
};

static mut SWTRACE: [[SwTraceEntry; SWTRACE_CAP]; 4] = [[SWTRACE_EMPTY; SWTRACE_CAP]; 4];
static SWTRACE_SEQ: AtomicU64 = AtomicU64::new(0);

/// kind: 0 = execute_switch/switch_to consume; 1 = fastpath CALL direct
/// resume; 2 = fastpath REPLY direct resume; 3 = fastpath chained
/// requeue of a frame-published client (its published mock is later
/// consumed by a normal pick).
pub fn swtrace_record(
    kind: u8,
    cpu: usize,
    old_idx: i64,
    new_idx: i64,
    new_rsp: u64,
    ret_slot: u64,
) {
    if cpu >= 4 {
        return;
    }
    let seq = SWTRACE_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    unsafe {
        SWTRACE[cpu][(seq as usize) % SWTRACE_CAP] = SwTraceEntry {
            seq,
            kind,
            cpu: cpu as u8,
            old_idx,
            new_idx,
            new_rsp,
            ret_slot,
        };
    }
}

/// Drained by the kernel-origin fatal fault path: the last per-cpu
/// consumes plus the slot state of the thread that was current when
/// the fault fired.
pub fn dump_fault_provenance() {
    let cpu = crate::mm::tlb::current_cpu_index();
    crate::serial_println!(
        "[L13-9] consume provenance (kind 0=switch_to 1=fp-call 2=fp-reply 3=fp-requeue):"
    );
    for c in 0..4usize {
        let mut seqs = [0u64; SWTRACE_CAP];
        let mut count = 0usize;
        for i in 0..SWTRACE_CAP {
            let e = unsafe { SWTRACE[c][i] };
            if e.seq != 0 {
                seqs[count] = e.seq;
                count += 1;
            }
        }
        for i in 1..count {
            let mut j = i;
            while j > 0 && seqs[j - 1] > seqs[j] {
                seqs.swap(j - 1, j);
                j -= 1;
            }
        }
        for s in 0..count {
            let e = unsafe { SWTRACE[c][(seqs[s] as usize) % SWTRACE_CAP] };
            if e.seq != seqs[s] {
                continue;
            }
            crate::serial_println!(
                "[L13-9]   seq={} kind={} cpu={} old={} new={} new_rsp={:#x} ret_slot={:#x}",
                e.seq, e.kind, e.cpu, e.old_idx, e.new_idx, e.new_rsp, e.ret_slot
            );
        }
    }
    if cpu < 4 {
        let cur = unsafe { LAST_SWITCHED_OUT[cpu] };
        crate::serial_println!("[L13-9] cpu={} last_switched_out={:?}", cpu, cur);
    }
    if let Some(idx) = current_thread_idx() {
        let info = THREADS[idx].try_lock().and_then(|g| {
            g.as_ref().map(|e| {
                (
                    e.tcb.state,
                    e.tcb.tid,
                    e.tcb.kernel_stack_top,
                    e.switch_ctx.rsp,
                    e.tcb.syscall_frame,
                    e.tcb.assigned_cpu,
                    e.tcb.reply_thread,
                )
            })
        });
        crate::serial_println!(
            "[L13-9] current idx={} (state,tid,kstack_top,sw_rsp,sysframe,cpu,reply_thread)={:?}",
            idx, info
        );
    } else {
        crate::serial_println!("[L13-9] current idx=None");
    }
}

'''

patch('kernel/src/sched/scheduler.rs',
      pairs=[(
'''                panic!(
                    "L13-7 corrupt resume frame: new_idx={} switch_rsp={:#x}",
                    new_idx, new_rsp
                );
            }
        }
        unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };''',
'''                panic!(
                    "L13-7 corrupt resume frame: new_idx={} switch_rsp={:#x}",
                    new_idx, new_rsp
                );
            }
            swtrace_record(
                0,
                cpu,
                pending.old_idx.map(|i| i as i64).unwrap_or(-1),
                new_idx as i64,
                new_rsp,
                ret_slot,
            );
        }
        unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };'''
      )],
      inserts=[(b'fn execute_switch(pending: PendingSwitch) {', infra + 'fn execute_switch(pending: PendingSwitch) {')])

patch('kernel/src/arch/x86_64/syscall.rs',
      pairs=[
        ('''                CPU_LOCAL[cpu].target_kframe = rx_frame_addr;
        }
''',
         '''                CPU_LOCAL[cpu].target_kframe = rx_frame_addr;
        }

        crate::sched::scheduler::swtrace_record(
            1,
            cpu,
            current_idx as i64,
            receiver_idx as i64,
            rx_frame_addr,
            0,
        );
'''),
        ('''                    CPU_LOCAL[cpu].target_kframe = tx_frame_addr;
                }
''',
         '''                    CPU_LOCAL[cpu].target_kframe = tx_frame_addr;
                }

                crate::sched::scheduler::swtrace_record(
                    2,
                    cpu,
                    current_idx as i64,
                    reply_idx as i64,
                    tx_frame_addr,
                    0,
                );
'''),
        ('''        // Transition old client to Ready
        client_entry.tcb.state = ThreadState::Ready;
        client_entry.tcb.active_on_cpu = None;''',
         '''        // Transition old client to Ready
        client_entry.tcb.state = ThreadState::Ready;
        client_entry.tcb.active_on_cpu = None;
        crate::sched::scheduler::swtrace_record(
            3,
            cpu,
            current_idx as i64,
            reply_idx as i64,
            client_entry.switch_ctx.rsp,
            0,
        );'''),
      ],
      inserts=[])

patch('kernel/src/arch/x86_64/interrupts.rs',
      pairs=[
        ('''    dump_kernel_stack_window(frame.rsp);
    fatal_halt("general protection fault", frame);''',
         '''    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("general protection fault", frame);'''),
        ('''    dump_kernel_stack_window(frame.rsp);
    fatal_halt("page fault", frame);''',
         '''    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("page fault", frame);'''),
      ],
      inserts=[])
