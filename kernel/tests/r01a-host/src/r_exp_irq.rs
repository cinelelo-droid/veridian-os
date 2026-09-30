//! EXP-IRQ — host pins for the `vorflux/exp-irq-notification` lane
//! (A-EXP-IRQ-1, ABI row 88 `SYS_IRQ_CONTROL`): IRQ delivery via
//! notifications. Stacked on `corr/ipc-fase1` (row 87 +
//! `SYS_ERR_IPC_NO_RECV_SLOTS` = MAX-20 are its predecessors).
//!
//! Kernel legs:
//!   * `cap/space.rs` — `irq_control`: one call mints an IrqHandler (a
//!     singleton `Interrupt` cap, `READ | GRANT`, CDT child of the
//!     Interrupt+GRANT control cap — no new cap type) into an empty root
//!     slot AND binds it to a Notification+WRITE with a non-zero
//!     kernel-stamped badge. Refusal order: vector → badge → control
//!     (plumbing) → notification → slot (plumbing) → bound.
//!   * `syscall/abi.rs` — `irq_deliver`: the shared top-half delivery
//!     core (rows 32/77/88) ORs ONLY the bind-time badge, pops + takes
//!     under one `CAP_SPACE` hold (`Notification::signal_and_take`), and
//!     commits the wake instance-exactly
//!     (`scheduler::commit_notification_wake` — generation +
//!     `ipc_block_seq`); a refused commit re-posts the word.
//!     `BoundInterrupt::handler` records the handler edge; a dead edge
//!     is `Dead` at delivery and evicted by `reap_dead_bound_interrupts`.
//!   * `syscall/mod.rs` — the row-88 dispatch arm; the ISR's
//!     `trigger_hardware_interrupt` calls `abi::irq_deliver`.
//!   * `arch/x86_64/idt.rs` — stubs `isr_48..=isr_55`, dispatch window
//!     `33..=55` (IOAPIC lines 1..=23). The IPI cluster 250..=254 and
//!     the exception space < 32 stay unreachable through row 88.
//!
//! Host pins: census (own_row, kernel/src LoC, unsafe-neutral, dispatch
//! arm/member count, `SYS_*` const census, object-type census),
//! source-shape pins (arm shape, idt hook, commit predicate) and
//! behavioral fixtures driven through the real door + delivery core
//! (refusal order, IPI/exception-range refusal, badge=0 refusal, bound
//! refusal, program-failure unwind, badge-only OR, coalescing
//! idempotence, instance-exact wake, lapsed-waiter re-post, dead handler
//! edge). Software-model evidence only — the real-hardware IRQ leg is
//! parked (see the sidecar).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        with_notification_mut, CapabilitySpace, IrqControlError, IrqControlOutcome, CAP_SPACE,
    };
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::syscall::{self, BoundInterrupt, IrqDelivery, BOUND_INTERRUPTS};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ADR: &str = "docs/adr/EXP-IRQ-NOTIFICATION.md";
    const DECISION: &str = "docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/exp-irq.cmd.txt";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";

    /// Root-CNode slots of the global fixture.
    const CTL: u64 = 3;
    const NOTIF_SLOT: u64 = 4;
    const NOTIF2_SLOT: u64 = 5;
    const CNODE_SLOT: u64 = 6;
    const RO_NOTIF_SLOT: u64 = 7;
    const OUT: u64 = 10;
    const OUT2: u64 = 11;
    const BADGE: u64 = 0x40;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Lexical unsafe / asm census, R0_14 convention (per-file match
    /// count of the three unsafe spellings + `asm!`).
    fn kernel_census() -> (usize, usize, usize, usize) {
        let root = anchor_path("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("kernel/src readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files += 1;
                    let text = String::from_utf8_lossy(
                        &std::fs::read(&path).expect("source readable"),
                    )
                    .into_owned();
                    loc += text.matches('\n').count();
                    unsafe_n += text.matches("unsafe {").count()
                        + text.matches("unsafe fn").count()
                        + text.matches("unsafe impl").count();
                    asm_n += text.matches("asm!").count();
                }
            }
        }
        (files, loc, unsafe_n, asm_n)
    }

    fn cluster_loc(rel_dir: &str) -> usize {
        let root = anchor_path(rel_dir);
        let mut total = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("cluster readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    total += std::fs::read(&path)
                        .expect("source readable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        total
    }

    /// The `pub const SYS_*` decl names of one twin (non-error rows and
    /// the error alphabet separately).
    fn sys_const_census(src: &str) -> (usize, usize) {
        let decls: Vec<&str> = src
            .lines()
            .filter(|l| l.starts_with("pub const SYS_"))
            .collect();
        let errs = decls.iter().filter(|l| l.starts_with("pub const SYS_ERR_")).count();
        (decls.len() - errs, errs)
    }

    /// The dispatch-match body text from `let ret = match syscall_num`
    /// up to the unknown-syscall `_ =>` arm (the r40_1 bound).
    fn dispatch_region(src: &str) -> &str {
        let start = src.find("let ret = match syscall_num").expect("dispatch match");
        let end = src[start..].find("\n        _ => {").expect("unknown-syscall arm") + start;
        &src[start..end]
    }

    /// One dispatch arm's text: from `pattern` to the next top-level
    /// (8-space) arm opener.
    fn arm_body<'a>(src: &'a str, pattern: &str) -> &'a str {
        let start = src.find(pattern).unwrap_or_else(|| panic!("arm {pattern} missing"));
        let rest = &src[start + pattern.len()..];
        let mut end = rest.len();
        for (idx, _) in rest.match_indices("\n        ") {
            let tail = &rest[idx + 9..];
            if !tail.starts_with(' ') && !tail.starts_with('}') && !tail.starts_with('/') {
                end = idx;
                break;
            }
        }
        &rest[..end]
    }

    // ── global fixture ──────────────────────────────────────────────

    /// A fresh global `CAP_SPACE` with a radix-6 root: control cap
    /// (Interrupt, ALL, range 1..=23) at `CTL`, two notifications, a
    /// CNode (wrong-type notification), and a READ-only notification
    /// (wrong-rights). Registry + thread slots 0..4 reset.
    fn fixture() -> u64 {
        CDT.lock().init(2048);
        crate::platform::ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        for idx in 0..4 {
            *THREADS[idx].lock() = None;
        }
        let mut space = CAP_SPACE.lock();
        *space = CapabilitySpace::new();
        let root = space.test_create_cnode(6).expect("global root");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self cap");
        space
            .test_insert_cap(
                root,
                CTL as usize,
                Capability::new(CapType::Interrupt, CapRights::ALL, (23u64 << 16) | 1),
            )
            .expect("IRQ control cap");
        space.test_create_notification(root, NOTIF_SLOT as usize).expect("notification");
        space.test_create_notification(root, NOTIF2_SLOT as usize).expect("notification 2");
        let other = space.test_create_cnode(4).expect("side cnode");
        space
            .test_insert_cap(
                root,
                CNODE_SLOT as usize,
                Capability::new(CapType::CNode, CapRights::ALL, other),
            )
            .expect("side cnode cap");
        let full = {
            space.test_create_notification(root, 20).expect("ro source");
            space.test_slot_cap(root, 20).expect("ro source cap")
        };
        let mut ro = full.clone();
        ro.rights = CapRights::READ;
        ro.cdt_node = crate::cap::capability::CDT_NODE_NONE;
        space
            .test_insert_cap(root, RO_NOTIF_SLOT as usize, ro)
            .expect("read-only notification cap");
        root
    }

    fn teardown() {
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        for idx in 0..4 {
            *THREADS[idx].lock() = None;
        }
        *CAP_SPACE.lock() = CapabilitySpace::new();
    }

    fn control_with<P>(
        root: u64,
        ctl: u64,
        vector: u64,
        notif: u64,
        badge: u64,
        out: u64,
        program: P,
    ) -> Result<IrqControlOutcome, IrqControlError>
    where
        P: FnOnce(u16, u8, Option<crate::cap::capability::InterruptAuthored>) -> Result<(), &'static str>,
    {
        let mut space = CAP_SPACE.lock();
        let handle = space.test_handle_for(CapType::CNode, root).expect("root handle");
        space.irq_control(handle, ctl, vector, notif, badge, out, program)
    }

    fn control(
        root: u64,
        vector: u64,
        notif: u64,
        badge: u64,
        out: u64,
    ) -> Result<IrqControlOutcome, IrqControlError> {
        control_with(root, CTL, vector, notif, badge, out, |_, _, _| Ok(()))
    }

    fn slot_cap(root: u64, slot: u64) -> Option<Capability> {
        CAP_SPACE.lock().test_slot_cap(root, slot as usize)
    }

    fn registry_entries() -> Vec<BoundInterrupt> {
        BOUND_INTERRUPTS.lock().iter().flatten().cloned().collect()
    }

    fn spawn_waiter(idx: usize, generation: u64) {
        let mut tcb = TestTcb::new();
        tcb.generation = generation;
        *THREADS[idx].lock() = Some(ThreadEntry { tcb });
    }

    /// `SYS_WAIT`'s notification leg for thread `idx`: `Some(word)` when
    /// the word was pending, `None` when the thread blocked.
    fn wait_on(root: u64, slot: u64, idx: usize) -> Option<u64> {
        let cap = slot_cap(root, slot).expect("notification cap");
        with_notification_mut(&cap, |n| n.wait(idx)).expect("live notification")
    }

    fn tcb_state(idx: usize) -> (ThreadState, u64) {
        let g = THREADS[idx].lock();
        let t = &g.as_ref().expect("thread").tcb;
        (t.state, t.notification_bits)
    }

    // ── census + registration pins ──────────────────────────────────

    #[test]
    fn tracker_row_and_registration() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| exp-irq |"))
            .expect("TRACK-U carries the lane's END row");
        assert!(
            row.contains("vorflux/exp-irq-notification") && row.contains("A-EXP-IRQ-1"),
            "own_row names the branch + amendment"
        );
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 530, "TRACK-U `| ` census at lane head (529 + this lane's END row)");
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(last_row.starts_with("| exp-irq |") || crate::successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_exp_irq;" || crate::successor_admits(last_mod));
        assert!(lib.contains("\"r_exp_irq\""), "sorted MODS admit");
        assert!(lib.contains("\"| exp-irq |\""), "sorted ROWS admit");
    }

    /// kernel/src recount at the lane head: 157,964 base + 523 lane
    /// lines; the lane adds ZERO unsafe spellings and ZERO `asm!`.
    #[test]
    fn kernel_census_at_lane_head() {
        let (files, loc, unsafe_n, asm_n) = kernel_census();
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (248, 158_502, 633, 141),
            "files/loc/unsafe/asm — the lane adds no file, no unsafe, no asm"
        );
        assert_eq!(cluster_loc("kernel/src/cap"), 17_801, "cap/ cluster");
        assert_eq!(cluster_loc("kernel/src/syscall"), 10_738, "syscall/ cluster");
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("158,502"), "sidecar carries the recount");
    }

    /// Row 88 + the four typed refusals, both twins; the `SYS_*` const
    /// census (98 rows-names + 24 errors per twin) and the lapse floor.
    #[test]
    fn abi_row_error_band_and_const_census() {
        use crate::syscall_abi as sabi;
        assert_eq!(sabi::SYS_IRQ_CONTROL, 88);
        assert_eq!(syscall::SYS_IRQ_CONTROL, 88);
        assert_eq!(sabi::SYS_TCB_SET_IPC_BUFFER + 1, sabi::SYS_IRQ_CONTROL, "dense after row 87");
        assert_eq!(
            (sabi::IRQ_CONTROL_VECTOR_FIRST, sabi::IRQ_CONTROL_VECTOR_LAST),
            (33, 55)
        );
        assert_eq!(
            (syscall::IRQ_CONTROL_VECTOR_FIRST, syscall::IRQ_CONTROL_VECTOR_LAST),
            (33, 55)
        );
        for (s, k, n) in [
            (sabi::SYS_ERR_IRQ_VECTOR, syscall::SYS_ERR_IRQ_VECTOR, 21u64),
            (sabi::SYS_ERR_IRQ_NOTIFICATION, syscall::SYS_ERR_IRQ_NOTIFICATION, 22),
            (sabi::SYS_ERR_IRQ_BOUND, syscall::SYS_ERR_IRQ_BOUND, 23),
            (sabi::SYS_ERR_IRQ_BADGE, syscall::SYS_ERR_IRQ_BADGE, 24),
        ] {
            assert_eq!(s, u64::MAX - n);
            assert_eq!(k, s, "kernel twin mirrors the shared value");
            assert!(sabi::is_lapse_word(s), "MAX-{n} is in the lapse band");
        }
        assert_eq!(sabi::LAPSE_BAND_FLOOR, sabi::SYS_ERR_IRQ_BADGE, "floor = lowest armed refusal");
        assert!(!sabi::is_lapse_word(u64::MAX - 25), "MAX-25 stays data");
        for twin in [SHARED_ABI, KERNEL_ABI] {
            assert_eq!(
                sys_const_census(&read_anchor(twin)),
                (98, 24),
                "{twin}: SYS_* row names / SYS_ERR_* alphabet census"
            );
        }
        let freeze = read_anchor(FREEZE);
        assert!(freeze.contains("98 `pub const SYS_*` names over 89 rows"));
        assert!(freeze.contains("89 dispatch arm-pattern members"));
        let contract = read_anchor(CONTRACT);
        for needle in [
            "u64::MAX-1 ..= u64::MAX-24",
            "SYS_ERR_IRQ_VECTOR",
            "SYS_ERR_IRQ_NOTIFICATION",
            "SYS_ERR_IRQ_BOUND",
            "SYS_ERR_IRQ_BADGE",
        ] {
            assert!(contract.contains(needle), "contract error table missing {needle}");
        }
    }

    /// Dispatch census: 87 arms / 89 members in the manifest, exactly one
    /// row-88 arm, rows 32 and 36 still served.
    #[test]
    fn dispatch_arm_census() {
        let manifest = read_anchor(MANIFEST);
        assert!(manifest.contains("\narms = 87\n"), "manifest arm census");
        assert!(manifest.contains("\nmembers = 89\n"), "manifest member census");
        assert!(manifest.contains("arm SYS_IRQ_CONTROL"), "manifest names the arm");
        let src = read_anchor(MOD_RS);
        let region = dispatch_region(&src);
        let members = region
            .lines()
            .filter(|l| l.starts_with("        ") && !l.starts_with("         "))
            .flat_map(|l| l.match_indices("SYS_").map(|(i, _)| i).collect::<Vec<_>>())
            .count();
        assert_eq!(members, 89, "dispatch arm-pattern member census");
        assert_eq!(src.matches("abi::SYS_IRQ_CONTROL => {").count(), 1, "exactly one row-88 arm");
        assert!(region.contains("SYS_INTERRUPT_BIND"), "row 32 still served");
        assert!(region.contains("SYS_IRQ_ACK"), "row 36 still served");
    }

    /// Object-type census: no new cap type — the IrqHandler IS an
    /// `Interrupt` (9) singleton; 14 `CapType` discriminants.
    #[test]
    fn object_type_census() {
        assert_eq!(CapType::Interrupt as u8, 9);
        let cap = read_anchor(CAPABILITY);
        let start = cap.find("pub enum CapType").expect("CapType");
        let body = &cap[start..start + cap[start..].find("\n}").expect("enum close")];
        let variants = body
            .lines()
            .map(str::trim)
            .filter(|l| {
                l.split_once(" = ").is_some_and(|(name, rest)| {
                    name.chars().all(|c| c.is_ascii_alphanumeric())
                        && rest.trim_end_matches(',').parse::<u8>().is_ok()
                })
            })
            .count();
        assert_eq!(variants, 19, "CapType discriminant census unchanged (Null..=Authority)");
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains(
            "Capability::new(CapType::Interrupt,CapRights::READ|CapRights::GRANT,(u64::from(line)<<16)|u64::from(line),)"
        ), "the handler mint shape");
        assert!(space.contains(
            ".insert_derived_cap(root_cnode.id,out_slot,minted,control.cdt_node,control.cdt_gen)"
        ), "the handler is a CDT child of the control edge");
    }

    // ── source-shape pins ───────────────────────────────────────────

    /// Arm shape: reap-before-hold, register order RDI/RSI/RDX/R10/R9,
    /// the masked RTE program, and the typed return.
    #[test]
    fn row88_arm_shape() {
        let src = read_anchor(MOD_RS);
        let arm = flat(arm_body(&src, "abi::SYS_IRQ_CONTROL => {"));
        let reap = arm.find("abi::reap_dead_bound_interrupts()").expect("reap leg");
        let hold = arm.find("CAP_SPACE.lock()").expect("CAP_SPACE hold");
        assert!(reap < hold, "the reap runs before the CAP_SPACE hold");
        assert!(arm.contains(
            "space.irq_control(caller_root,frame.rdi,frame.rsi,frame.rdx,frame.r10,frame.r9,"
        ), "register order");
        assert!(
            arm.contains("configure_irq_shaped(line,vector,true,shape)"),
            "the RTE is programmed MASKED — row 36 arms it"
        );
        assert!(arm.contains("err.as_return_code()"));
        assert!(!arm.contains("frame.r8"), "R8 is reserved");
        // The ISR routes every binding through the shared core.
        let isr = src.find("pub fn trigger_hardware_interrupt").expect("ISR");
        let isr_body = &src[isr..isr + 4000.min(src.len() - isr)];
        assert!(isr_body.contains("abi::irq_deliver(u16::from(irq))"));
        assert!(!isr_body.contains("signal_and_consume(bound.badge)"), "old OR path retired");
        let lv = read_anchor(LIBVERIDIAN);
        assert!(lv.contains("pub fn irq_control("), "libveridian wrapper");
    }

    /// The idt.rs hook: stubs 48..=55 installed and the IOAPIC dispatch
    /// window is exactly 33..=55 (the IPI cluster stays separate).
    #[test]
    fn idt_hook_shape() {
        let idt = read_anchor(IDT);
        for v in 48..=55 {
            assert!(idt.contains(&format!("isr_no_error!(isr_{v}, {v});")), "stub isr_{v}");
        }
        assert!(!idt.contains("isr_no_error!(isr_56, 56);"), "window ends at 55");
        let f = flat(&idt);
        assert!(f.contains("33..=55=>{"), "IOAPIC dispatch window");
        assert!(!f.contains("33..=47=>"), "old window retired");
        assert!(f.contains("set(48+i,ioapic_hi_stubs[i],0);"));
    }

    /// The commit predicate (production scheduler) — generation, wait
    /// instance, blocked state, not dying, not timed out — under one hold.
    #[test]
    fn commit_predicate_and_take_shape() {
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains(
            "ifentry.tcb.generation==generation&&entry.tcb.ipc_block_seq==block_seq&&entry.tcb.state==ThreadState::BlockedOnNotification&&!entry.tcb.dying&&!entry.tcb.ipc_timed_out=>"
        ));
        let notif = flat(&read_anchor(NOTIF));
        assert!(notif.contains("pubfnsignal_and_take(&mutself,bits:u64)->Option<NotificationWake>"));
        assert!(notif.contains("letpeer=self.pop_wait()?;"), "one queue: pop is the bound-here walk");
        let kabi = flat(&read_anchor(KERNEL_ABI));
        assert!(kabi.contains("letmutbits=bound.badge;"), "the OR word is the bind-time badge");
        assert!(kabi.contains("bits=wake.word;"), "a refused commit re-posts the word");
    }

    /// Review fixes (exp-irq): a notification word committed in the
    /// commit→unblock window outranks a suspend-armed cancel at
    /// consume; the door unwind drops the handler's claim linkage
    /// before killing its edge.
    #[test]
    fn review_fix_shapes() {
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains(
            "ifentry.tcb.notification_bits!=0{entry.tcb.ipc_wait_cancelled=false;returnfalse;}"
        ), "a committed notification word outranks the cancel consume");
        assert!(sched.contains(
            "atalatercancelconsume.entry.tcb.notification_bits=0;"
        ), "the destroy consume drops a stale committed word");
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains(
            "ownership::unbind_cap(installed.cdt_node,installed.cdt_gen);CDT.lock().revoke(installed.cdt_node);"
        ));
    }

    // ── behavioral fixtures (the real door + delivery core) ─────────

    /// Vector refusal: exceptions (<32), the timer (32), past the IOAPIC
    /// window (56+), the MSI band (152), the IPI cluster 250..=254, the
    /// spurious vector (255) and wide values — all SYS_ERR_IRQ_VECTOR,
    /// no side effect.
    #[test]
    fn vector_refusal_covers_ipi_and_exception_ranges() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let mut refused: Vec<u64> = vec![0, 1, 14, 31, 32, 56, 100, 152, 249, 255, 256, u64::MAX];
        refused.extend(250..=254);
        for v in refused {
            let err = control(root, v, NOTIF_SLOT, BADGE, OUT).unwrap_err();
            assert_eq!(err, IrqControlError::Vector, "vector {v}");
            assert_eq!(err.as_return_code(), syscall::SYS_ERR_IRQ_VECTOR);
        }
        assert!(registry_entries().is_empty(), "no binding on refusal");
        assert!(slot_cap(root, OUT).is_none(), "no mint on refusal");
        // The window's edges serve.
        control(root, 33, NOTIF_SLOT, BADGE, OUT).expect("vector 33 (line 1)");
        control(root, 55, NOTIF2_SLOT, BADGE, OUT2).expect("vector 55 (line 23)");
        teardown();
    }

    #[test]
    fn badge_zero_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let err = control(root, 36, NOTIF_SLOT, 0, OUT).unwrap_err();
        assert_eq!(err, IrqControlError::Badge);
        assert_eq!(err.as_return_code(), syscall::SYS_ERR_IRQ_BADGE);
        assert!(registry_entries().is_empty());
        assert!(slot_cap(root, OUT).is_none());
        teardown();
    }

    /// Refusal ORDER: vector → badge → control (plumbing) → notification
    /// → slot (plumbing) → bound. Each leg is proven by breaking every
    /// later argument too.
    #[test]
    fn refusal_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        const EMPTY: u64 = 30;
        // bad vector + zero badge + bad everything → Vector.
        assert_eq!(control_with(root, EMPTY, 250, EMPTY, 0, CTL, |_, _, _| Ok(())).unwrap_err(), IrqControlError::Vector);
        // zero badge + bad control → Badge.
        assert_eq!(control_with(root, EMPTY, 36, EMPTY, 0, CTL, |_, _, _| Ok(())).unwrap_err(), IrqControlError::Badge);
        // bad control (empty / not Interrupt) + bad notification → plumbing.
        for bad_ctl in [EMPTY, NOTIF_SLOT] {
            let err = control_with(root, bad_ctl, 36, EMPTY, BADGE, CTL, |_, _, _| Ok(())).unwrap_err();
            assert!(matches!(err, IrqControlError::CapPlumbing(_)), "{err:?}");
            assert_eq!(err.as_return_code(), u64::MAX);
        }
        // good control, bad notification (missing / wrong type / no
        // WRITE) + occupied out slot → Notification.
        for bad_notif in [EMPTY, CNODE_SLOT, RO_NOTIF_SLOT] {
            let err = control(root, 36, bad_notif, BADGE, CTL).unwrap_err();
            assert_eq!(err, IrqControlError::Notification, "notif slot {bad_notif}");
            assert_eq!(err.as_return_code(), syscall::SYS_ERR_IRQ_NOTIFICATION);
        }
        // good notification, occupied out slot → plumbing (before Bound).
        control(root, 36, NOTIF_SLOT, BADGE, OUT).expect("first bind");
        let err = control(root, 36, NOTIF_SLOT, BADGE, CTL).unwrap_err();
        assert!(matches!(err, IrqControlError::CapPlumbing(_)), "slot before bound: {err:?}");
        // everything good but the line → Bound.
        let err = control(root, 36, NOTIF2_SLOT, BADGE, OUT2).unwrap_err();
        assert_eq!(err, IrqControlError::Bound);
        assert_eq!(err.as_return_code(), syscall::SYS_ERR_IRQ_BOUND);
        assert!(slot_cap(root, OUT2).is_none(), "a Bound refusal mints nothing");
        teardown();
    }

    /// The control range must cover the line; a range 1..=4 control
    /// refuses vector 37 (line 5) as plumbing.
    #[test]
    fn control_range_gates_the_line() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        CAP_SPACE
            .lock()
            .test_insert_cap(root, 12, Capability::new(CapType::Interrupt, CapRights::ALL, (4u64 << 16) | 1))
            .expect("narrow control");
        let err = control_with(root, 12, 37, NOTIF_SLOT, BADGE, OUT, |_, _, _| Ok(())).unwrap_err();
        assert!(matches!(err, IrqControlError::CapPlumbing(_)));
        control_with(root, 12, 36, NOTIF_SLOT, BADGE, OUT, |_, _, _| Ok(())).expect("line 4 covered");
        // A control without GRANT refuses.
        CAP_SPACE
            .lock()
            .test_insert_cap(root, 13, Capability::new(CapType::Interrupt, CapRights::READ, (23u64 << 16) | 1))
            .expect("no-grant control");
        let err = control_with(root, 13, 40, NOTIF_SLOT, BADGE, OUT2, |_, _, _| Ok(())).unwrap_err();
        assert!(matches!(err, IrqControlError::CapPlumbing(_)));
        teardown();
    }

    /// Success: the handler is minted (Interrupt singleton, READ|GRANT,
    /// CDT child of the control) and bound with the stamped badge; the
    /// RTE program runs once with (line, vector).
    #[test]
    fn bind_mints_handler_and_stamps_badge() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let mut programmed = Vec::new();
        let outcome = control_with(root, CTL, 36, NOTIF_SLOT, BADGE, OUT, |line, vector, authored| {
            programmed.push((line, vector, authored.is_none()));
            Ok(())
        })
        .expect("bind");
        assert_eq!(programmed, vec![(4, 36, true)]);
        assert_eq!((outcome.line, outcome.vector), (4, 36));
        let handler = slot_cap(root, OUT).expect("handler minted");
        assert_eq!(handler.cap_type, CapType::Interrupt);
        assert_eq!(handler.rights, CapRights::READ | CapRights::GRANT);
        assert_eq!(handler.object_ref, (4u64 << 16) | 4);
        assert_eq!(handler.interrupt_singleton_line(), Some(4));
        assert_eq!(handler.cdt_node, outcome.handler.cdt_node);
        let entries = registry_entries();
        assert_eq!(entries.len(), 1);
        let bound = &entries[0];
        assert_eq!((bound.irq, bound.badge), (4, BADGE));
        assert_eq!(bound.handler, Some((handler.cdt_node, handler.cdt_gen)));
        assert!(bound.msi.is_none() && bound.claim.is_none());
        // Revoking the control kills the child handler edge.
        let control_cap = slot_cap(root, CTL).expect("control");
        CDT.lock().revoke(control_cap.cdt_node);
        assert!(!CDT.lock().is_valid_at(handler.cdt_node, handler.cdt_gen), "handler is a CDT child");
        teardown();
    }

    /// A row-32-style binding (no handler) on the line also refuses.
    #[test]
    fn already_bound_by_row32_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let notif = slot_cap(root, NOTIF_SLOT).expect("notif");
        BOUND_INTERRUPTS.lock()[0] = Some(BoundInterrupt {
            irq: 7,
            notification: notif,
            badge: 1,
            claim: None,
            msi: None,
            handler: None,
        });
        assert_eq!(control(root, 39, NOTIF2_SLOT, BADGE, OUT).unwrap_err(), IrqControlError::Bound);
        assert!(slot_cap(root, OUT).is_none());
        teardown();
    }

    /// An RTE programming refusal unwinds the registry entry AND the
    /// minted handler (slot empty, edge dead).
    #[test]
    fn program_failure_unwinds() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let err = control_with(root, CTL, 36, NOTIF_SLOT, BADGE, OUT, |_, _, _| Err("ioapic refused"))
            .unwrap_err();
        assert_eq!(err, IrqControlError::CapPlumbing("ioapic refused"));
        assert!(registry_entries().is_empty(), "registry entry unwound");
        assert!(slot_cap(root, OUT).is_none(), "handler unwound");
        // The line is free again.
        control(root, 36, NOTIF_SLOT, BADGE, OUT).expect("retry binds");
        teardown();
    }

    /// Badge-only OR + coalescing idempotence: N deliveries on a line
    /// leave `word == badge`; two lines on one notification compose by
    /// OR; an unbound line touches nothing.
    #[test]
    fn delivery_ors_only_the_bound_badge_and_coalesces() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        control(root, 37, NOTIF_SLOT, 0x1, OUT).expect("line 5");
        control(root, 38, NOTIF_SLOT, 0x4, OUT2).expect("line 6");
        for _ in 0..5 {
            assert!(matches!(syscall::irq_deliver(5), IrqDelivery::Latched));
        }
        assert!(matches!(syscall::irq_deliver(9), IrqDelivery::Unbound));
        spawn_waiter(0, 1);
        assert_eq!(wait_on(root, NOTIF_SLOT, 0), Some(0x1), "5 deliveries coalesce to one badge");
        for _ in 0..3 {
            assert!(matches!(syscall::irq_deliver(5), IrqDelivery::Latched));
            assert!(matches!(syscall::irq_deliver(6), IrqDelivery::Latched));
        }
        assert_eq!(wait_on(root, NOTIF_SLOT, 0), Some(0x5), "lines compose by OR only");
        teardown();
    }

    /// Instance-exact wake: the blocked waiter is committed with the
    /// badge word, its deadline cleared, and made Ready; the next
    /// delivery latches.
    #[test]
    fn delivery_wakes_the_waiter_instance_exactly() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        control(root, 36, NOTIF_SLOT, BADGE, OUT).expect("bind");
        spawn_waiter(2, 5);
        assert_eq!(wait_on(root, NOTIF_SLOT, 2), None, "blocks");
        THREADS[2].lock().as_mut().unwrap().tcb.ipc_deadline = 99;
        assert!(matches!(syscall::irq_deliver(4), IrqDelivery::Woke(2)));
        {
            let g = THREADS[2].lock();
            let t = &g.as_ref().unwrap().tcb;
            assert_eq!(t.state, ThreadState::Ready);
            assert_eq!(t.notification_bits, BADGE);
            assert_eq!(t.ipc_deadline, 0);
        }
        assert!(matches!(syscall::irq_deliver(4), IrqDelivery::Latched), "no waiter left");
        teardown();
    }

    /// A lapsed waiter (timed out after it was queued) refuses the
    /// commit; the word is re-posted and reaches the next live waiter —
    /// or stays latched. The interrupt is never lost.
    #[test]
    fn lapsed_waiter_refuses_commit_and_word_is_reposted() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        control(root, 36, NOTIF_SLOT, BADGE, OUT).expect("bind");
        spawn_waiter(2, 5);
        spawn_waiter(3, 6);
        assert_eq!(wait_on(root, NOTIF_SLOT, 2), None);
        assert_eq!(wait_on(root, NOTIF_SLOT, 3), None);
        THREADS[2].lock().as_mut().unwrap().tcb.ipc_timed_out = true;
        assert!(matches!(syscall::irq_deliver(4), IrqDelivery::Woke(3)), "the live waiter gets it");
        assert_eq!(tcb_state(2), (ThreadState::BlockedOnNotification, 0), "lapsed waiter untouched");
        assert_eq!(tcb_state(3), (ThreadState::Ready, BADGE));
        // Only a lapsed waiter queued: the word latches.
        *THREADS[2].lock() = None;
        *THREADS[3].lock() = None;
        spawn_waiter(2, 7);
        assert_eq!(wait_on(root, NOTIF_SLOT, 2), None);
        THREADS[2].lock().as_mut().unwrap().tcb.ipc_timed_out = true;
        assert!(matches!(syscall::irq_deliver(4), IrqDelivery::Latched));
        assert_eq!(tcb_state(2).1, 0, "no bits committed to the lapsed waiter");
        spawn_waiter(3, 8);
        assert_eq!(wait_on(root, NOTIF_SLOT, 3), Some(BADGE), "the word was re-posted, not lost");
        teardown();
    }

    /// A dead handler edge: delivery refuses (`Dead`) and the reap
    /// evicts the binding; a handler-less row-32 binding with a live
    /// notification survives the same reap.
    #[test]
    fn dead_handler_edge_is_dead_and_reaped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fixture();
        let outcome = control(root, 36, NOTIF_SLOT, BADGE, OUT).expect("bind");
        let notif2 = slot_cap(root, NOTIF2_SLOT).expect("notif 2");
        BOUND_INTERRUPTS.lock()[5] = Some(BoundInterrupt {
            irq: 9,
            notification: notif2,
            badge: 2,
            claim: None,
            msi: None,
            handler: None,
        });
        CDT.lock().revoke(outcome.handler.cdt_node);
        assert!(matches!(syscall::irq_deliver(4), IrqDelivery::Dead(_)));
        let evicted = syscall::reap_dead_bound_interrupts();
        assert!(evicted.contains(&4), "dead-handler binding evicted: {evicted:?}");
        assert!(!evicted.contains(&9), "row-32 binding survives");
        let lines: Vec<u16> = registry_entries().iter().map(|b| b.irq).collect();
        assert_eq!(lines, vec![9]);
        // The line is re-bindable after the reap.
        control(root, 36, NOTIF_SLOT, BADGE, OUT2).expect("re-bind after reap");
        teardown();
    }

    // ── evidence ────────────────────────────────────────────────────

    #[test]
    fn adr_decision_and_sidecar() {
        let adr = read_anchor(ADR);
        for needle in ["Poll", "Wait-set", "Shared-memory mailbox", "exactly one queue", "I-IRQ-1"] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let decision = read_anchor(DECISION);
        assert!(decision.contains("Surface touched") && decision.contains("SYS_IRQ_CONTROL"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BRANCH: vorflux/exp-irq-notification", "GATES:", "PARKED", "abi-freeze"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
