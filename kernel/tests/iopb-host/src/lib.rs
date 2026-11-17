#[cfg(test)]
mod mm {
    pub mod tlb {
        pub fn current_cpu_index() -> usize {
            panic!("IOPB replacement must use the caller's known local CPU");
        }
    }
}

#[cfg(test)]
#[allow(dead_code, static_mut_refs)]
#[path = "../../../src/arch/x86_64/tss.rs"]
mod production;

#[cfg(test)]
mod tests {
    use super::production::{self, TaskStateSegment};

    fn assert_ports(tss: &TaskStateSegment, allowed: impl Fn(u16) -> bool) {
        for port in 0..=u16::MAX {
            let enabled = tss.iopb[usize::from(port / 8)] & (1 << (port % 8)) == 0;
            assert_eq!(enabled, allowed(port), "port {port}");
        }
        assert_eq!(tss.iopb_end, 0xFF);
    }

    #[test]
    fn initial_bitmap_denies_every_port_and_preserves_layout() {
        let tss = TaskStateSegment::new();
        assert_ports(&tss, |_| false);
        let iomap_base = tss.iomap_base;
        assert_eq!(iomap_base, 104);
        assert_eq!(core::mem::offset_of!(TaskStateSegment, iopb), 104);
        assert_eq!(
            core::mem::offset_of!(TaskStateSegment, iopb_end),
            104 + 8192
        );
        assert_eq!(core::mem::size_of::<TaskStateSegment>(), 104 + 8192 + 1);
    }

    #[test]
    fn range_is_inclusive_across_byte_boundaries() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[Some((7, 16))]);
        assert_ports(&tss, |port| (7..=16).contains(&port));
        assert_eq!(&tss.iopb[..3], &[0x7F, 0, 0xFE]);
    }

    #[test]
    fn port_zero_is_not_a_vacant_slot() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[None, Some((0, 0)), None, None]);
        assert_ports(&tss, |port| port == 0);
    }

    #[test]
    fn last_port_is_inclusive_without_overflow() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[Some((u16::MAX, u16::MAX))]);
        assert_ports(&tss, |port| port == u16::MAX);
    }

    #[test]
    fn overlapping_and_duplicate_ranges_form_a_union() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[
            Some((0, 8)),
            Some((4, 15)),
            Some((0, 8)),
            Some((u16::MAX, u16::MAX)),
        ]);
        assert_ports(&tss, |port| port <= 15 || port == u16::MAX);
    }

    #[test]
    fn replacement_removes_stale_grants_but_keeps_surviving_overlap() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[Some((0, 8)), Some((4, 15)), Some((65535, 65535))]);
        tss.replace_ioport_ranges(&[None, Some((4, 15)), None, None]);
        assert_ports(&tss, |port| (4..=15).contains(&port));
        tss.replace_ioport_ranges(&[Some((0x3F8, 0x3FF))]);
        assert_ports(&tss, |port| (0x3F8..=0x3FF).contains(&port));
    }

    #[test]
    fn inverted_ranges_never_grant_ports() {
        let mut tss = TaskStateSegment::new();
        tss.replace_ioport_ranges(&[Some((0, u16::MAX))]);
        tss.replace_ioport_ranges(&[Some((u16::MAX, 0)), Some((20, 19))]);
        assert_ports(&tss, |_| false);
        tss.replace_ioport_ranges(&[Some((20, 19)), Some((8, 8)), None]);
        assert_ports(&tss, |port| port == 8);
    }

    #[test]
    fn empty_and_vacant_ranges_deny_all_after_full_grant() {
        let mut tss = TaskStateSegment::new();
        for empty in [&[][..], &[None; 4][..]] {
            tss.replace_ioport_ranges(&[Some((0, u16::MAX))]);
            assert_ports(&tss, |_| true);
            tss.replace_ioport_ranges(empty);
            assert_ports(&tss, |_| false);
        }
    }

    #[test]
    fn replacement_restores_sentinel_and_leaves_other_tss_fields_unchanged() {
        let mut tss = TaskStateSegment::new();
        tss.rsp = [11, 22, 33];
        tss.ist = [44; 7];
        tss.iopb_end = 0;
        tss.replace_ioport_ranges(&[Some((0, u16::MAX))]);
        assert_ports(&tss, |_| true);
        let rsp = tss.rsp;
        let ist = tss.ist;
        let iomap_base = tss.iomap_base;
        assert_eq!(rsp, [11, 22, 33]);
        assert_eq!(ist, [44; 7]);
        assert_eq!(iomap_base, 104);
    }

    #[test]
    fn explicit_cpu_wrapper_touches_only_the_supplied_slot_without_discovery() {
        production::replace_local_ioport_ranges(2, &[Some((0, 0)), Some((65535, 65535))]);
        for cpu in 0..4 {
            let tss = unsafe { core::ptr::addr_of!(production::CORE_TSS[cpu]).read_unaligned() };
            assert_ports(&tss, |port| cpu == 2 && (port == 0 || port == u16::MAX));
        }
        production::replace_local_ioport_ranges(2, &[]);
        let tss = unsafe { core::ptr::addr_of!(production::CORE_TSS[2]).read_unaligned() };
        assert_ports(&tss, |_| false);
    }

    #[test]
    #[should_panic]
    fn invalid_cpu_does_not_report_a_successful_refresh() {
        production::replace_local_ioport_ranges(usize::MAX, &[]);
    }
}

#[cfg(test)]
mod source_wiring {
    const SCHED: &str = include_str!("../../../src/sched/scheduler.rs");
    const SYS: &str = include_str!("../../../src/syscall/mod.rs");
    const FAST: &str = include_str!("../../../src/arch/x86_64/syscall.rs");
    const CONSUMER: &str = include_str!("../../../src/component/consumer.rs");
    const TSS: &str = include_str!("../../../src/arch/x86_64/tss.rs");

    fn region<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
        source
            .split_once(start)
            .expect(start)
            .1
            .split_once(end)
            .expect(end)
            .0
    }

    fn code(source: &str) -> String {
        source
            .lines()
            .flat_map(|line| line.split("//").next().unwrap().chars())
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    fn ordered(source: &str, needles: &[&str]) {
        let mut rest = source;
        for needle in needles {
            rest = rest
                .split_once(needle)
                .unwrap_or_else(|| panic!("missing ordered {needle}"))
                .1;
        }
    }

    #[test]
    fn refresh_keeps_irq_exclusion_and_queue_then_thread_holds_through_install() {
        let body = code(region(
            SCHED,
            "fn refresh_current_ioport_ranges()",
            "/// Get the cache color",
        ));
        ordered(
            &body,
            &[
                "interrupts::without_interrupts(||{",
                "letcpu=crate::mm::tlb::current_cpu_index();",
                "letq=CORE_QUEUES[cpu].lock();",
                "ifletSome(current_idx)=q.current{",
                "letthread=THREADS[current_idx].lock();",
                "ifletSome(entry)=thread.as_ref(){",
                "tss::replace_local_ioport_ranges(cpu,&entry.tcb.allowed_io_ranges,);return;",
                "tss::replace_local_ioport_ranges(cpu,&[]);",
            ],
        );
        assert!(!body.contains("drop("));
        assert!(!body.contains("try_lock"));
        assert!(!body.contains("CAP_SPACE"));
        let wrapper = code(region(
            TSS,
            "fn replace_local_ioport_ranges(",
            "/// Enable a specific I/O port",
        ));
        assert!(wrapper.contains("CORE_TSS[cpu].replace_ioport_ranges(ranges);"));
        assert!(!wrapper.contains("current_cpu_index"));
        assert!(!wrapper.contains(".lock("));
    }

    #[test]
    fn sweep_keeps_cap_liveness_and_refreshes_after_unlock_and_uart_poll() {
        let body = code(region(
            SYS,
            "fn recompute_ioport_ranges()",
            "/// T6: translate",
        ));
        ordered(
            &body,
            &[
                "letspace=crate::cap::space::CAP_SPACE.lock();",
                "foridxin0..scheduler::MAX_THREADS{",
                "scheduler::with_tcb_mut(idx,|tcb|{",
                "tcb.allowed_io_ranges=matchtcb.cspace_root.clone(){",
                "Some(root_cap)ifspace.cap_usable(&root_cap)=>{",
                "space.ioport_ranges_for_root(root_cap.object_handle().id)",
                "_=>[None;crate::sched::tcb::MAX_IO_RANGES],",
                "drop(space);",
                "crate::serial::uart_claim_poll();",
                "scheduler::refresh_current_ioport_ranges();",
            ],
        );
        assert_eq!(code(SYS).matches("recompute_ioport_ranges();").count(), 5);
        assert_eq!(
            code(CONSUMER).matches("recompute_ioport_ranges();").count(),
            2
        );
    }

    #[test]
    fn enable_keeps_authority_gates_and_replaces_stale_incremental_install() {
        let body = code(region(
            SYS,
            "SYS_IOPORT_ENABLE => {",
            "SYS_INTERRUPT_BIND => {",
        ));
        ordered(
            &body,
            &[
                "ensure_tcb_target_isolation(caller_root,target_root,&tcb_cap)",
                "letspace=crate::cap::space::CAP_SPACE.lock();",
                "scheduler::with_tcb_mut(target_idx,|tcb|{",
                "iftcb.generation!=target_gen",
                "iftcb.cspace_root.as_ref().map(|cap|cap.object_handle())!=Some(target_root)",
                "ioport_ranges_for_root(target_root.id)",
                "grant_io_range(tcb,start,end)",
                "drop(space);",
                "Some(Ok(()))=>{crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();0}",
                "Some(Err(err))=>{",
                "None=>{",
            ],
        );
        assert!(!body.contains("enable_io_port"));
        assert!(!body.contains("forportinstart..=end"));
    }

    #[test]
    fn repick_rebuilds_under_existing_thread_hold_before_early_return() {
        let body = code(region(
            SCHED,
            "if old_idx == new_idx {",
            "let mut force_tlb_flush",
        ));
        ordered(
            &body,
            &[
                "letmutthread=THREADS[old_idx].lock();",
                "ifletSome(refmutentry)=*thread{",
                "tss::replace_local_ioport_ranges(cpu,&entry.tcb.allowed_io_ranges,);",
                "}else{crate::arch::x86_64::tss::replace_local_ioport_ranges(cpu,&[]);}",
                "returnNone;",
            ],
        );
        assert_eq!(body.matches(".lock()").count(), 1);
        assert!(!body.contains("current_cpu_index"));
    }

    #[test]
    fn real_switch_rebuilds_using_existing_ordered_thread_holds() {
        let switch = region(SCHED, "fn do_switch_inner(", "/// F-SCHED-2");
        let body = code(region(
            switch,
            "let mut force_tlb_flush",
            "q.current = Some(new_idx);",
        ));
        ordered(
            &body,
            &[
                "letmutfirst_lock=THREADS[first].lock();",
                "letmutsecond_lock=THREADS[second].lock();",
                "tss::replace_local_ioport_ranges(cpu,&entry.tcb.allowed_io_ranges,);",
                "}else{crate::arch::x86_64::tss::replace_local_ioport_ranges(cpu,&[]);}",
            ],
        );
        assert_eq!(body.matches(".lock()").count(), 2);
        assert!(!body.contains("current_cpu_index"));
        assert!(!body.contains("reset_io_ports"));
        assert!(!body.contains("enable_io_port"));
    }

    fn fast_handoff(start: &str, target: &str) {
        let body = code(region(FAST, start, "return 1;"));
        let install = format!(
            "crate::arch::x86_64::tss::replace_local_ioport_ranges(cpu,&{target}.tcb.allowed_io_ranges,);"
        );
        assert!(body.starts_with(&install));
        assert_eq!(body.matches("replace_local_ioport_ranges").count(), 1);
        let before_install = body.split_once(&install).unwrap().0;
        assert!(!before_install.contains("drop("));
        assert!(!before_install.contains(".lock("));
        assert!(!before_install.contains("current_cpu_index"));
        assert_eq!(code(FAST).matches("q.current=Some(").count(), 2);
    }

    #[test]
    fn call_fastpath_wires_receiver_ranges_before_ring3_return() {
        fast_handoff("q.current = Some(receiver_idx);", "receiver_entry");
    }

    #[test]
    fn reply_fastpath_wires_client_ranges_before_ring3_return() {
        fast_handoff("q.current = Some(reply_idx);", "client_entry");
    }
}
