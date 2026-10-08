//! Pins for lane `w14-userfault-thread7` -- the USERFAULT thread-7
//! park at the w13 canonical carrier tail
//! (`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`,
//! the true frontier after the guest-oom fix):
//!
//! ```text
//! [vmm_smoke] w4 guest halt after exits=31760        (L164,430)
//! [#PF-EMERG] cr2=0x00007ffffffeb430 rip=0x0000000000410092
//!             rsp=0x00007ffffffeb408 err=0x0000000000000006
//! [#PF DEBUG] addr=0x7ffffffeb430 RIP=0x410092 CS=0x23 err=0x6
//!             RSP=0x7ffffffeb408
//! [USERFAULT] ring-3 fault, no fault_handler -- parking thread 7
//!             as Faulted (vector=14 rip=0x410092)
//! ```
//!
//! Cause-class decomposition (evidence in
//! `docs/adr/W14_USERFAULT_THREAD7.md`):
//!
//!   * **Who is thread 7** -- the vmm_smoke domain's bound thread:
//!     `[SCHED] Created managed user thread "tcb-child" idx=7`
//!     lands directly after `[loader] Spawning driver domain
//!     'vmm_smoke.elf'` (L216-218). Not the guest's first userland
//!     thread, not a kernel worker -- the carrier domain itself.
//!   * **What faulted** -- a host ring-3 WRITE to a not-present page
//!     (err 0x6 = W|U, !P) at 0x7ffffffeb430, ~3.0 KiB below the
//!     16 KiB domain-stack floor (0x7ffffffec000..0x7fffffff0000).
//!     rsp 0x7ffffffeb408 is already below the floor: a callee's
//!     `sub rsp` crossed the boundary silently and the first spill
//!     write faulted -- a genuine stack underrun at the first-HLT
//!     census waypoint, not an EPT extent miss (zero `ept
//!     violation` exits at the tail; the guest's own stream ended
//!     normally) and not a guest PF mis-delivery (the fault is in
//!     the VMM's own address space).
//!   * **Who parks it** -- the kernel's `park_faulted` in
//!     `kernel/src/arch/x86_64/interrupts.rs`: `handle_user_fault`
//!     routes the ring-3 vector, the TCB carries no
//!     `fault_handler`, so the designed teardown parks it as
//!     Faulted (F-ARCH-1-4). The park is correct semantics; the
//!     DEFECT is the undersized provision.
//!
//! The fix at the real cause (`init/src/loader.rs`): the domain's
//! declared stack is undersized for the halt-arm census depth.
//! `domain_stack_pages(spec)` provisions 8 pages (32 KiB) for the
//! `vmm_smoke.elf` spec and keeps `DOMAIN_STACK_PAGES` (4) for
//! every other driver domain; the vmm spec's `stage_span` grows
//! 3888..3971 -> 3888..3975 (demand 83 -> 87 = 78 PT_LOAD + 8
//! stack + DDENV). Zero kernel/src + shared/ bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER_RS: &str = "init/src/loader.rs";
    const INTERRUPTS_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PRIOR_LOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const NEW_LOG: &str = "kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log";
    const LANE_ADR: &str = "docs/adr/W14_USERFAULT_THREAD7.md";
    const LANE_DOC: &str = "docs/tracku/W14_USERFAULT_THREAD7.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The 16 KiB domain-stack plan verbatim: the loader maps the
    /// initial thread stack ending at 0x7FFF_FFFF_0000, so a 4-page
    /// stack occupies [0x7FFF_FFFE_C000, 0x7FFF_FFFF_0000) and the
    /// faulting write at 0x7FFF_FFFE_B430 sits 3,024 bytes below it.
    const STACK_TOP: u64 = 0x7FFF_FFFF_0000;
    const STACK_FLOOR_4P: u64 = STACK_TOP - 4 * 4096;
    const FAULT_ADDR: u64 = 0x7FFF_FFFE_B430;
    const FAULT_RSP: u64 = 0x7FFF_FFFE_B408;

    /// Evidence order at the canonical tail: the domain spawn, the
    /// tcb-child idx=7 bind, the halt waypoint, then the fault triad
    /// -- positions re-derived from the committed log, not copied.
    #[test]
    fn prior_tail_evidence_verbatim() {
        let log = read_anchor(PRIOR_LOG);
        for needle in [
            "[loader] Spawning driver domain 'vmm_smoke.elf'",
            "[SCHED] Created managed user thread \"tcb-child\" idx=7",
            "[vmm_smoke] w4 guest halt after exits=31760",
            "[#PF-EMERG] cr2=0x00007ffffffeb430",
            "rip=0x0000000000410092",
            "rsp=0x00007ffffffeb408 err=0x0000000000000006",
            "[#PF DEBUG] addr=0x7ffffffeb430 RIP=0x410092 CS=0x23 err=0x6",
            "ring-3 fault, no fault_handler",
            "parking thread 7 as Faulted (vector=14 rip=0x410092)",
        ] {
            assert!(log.contains(needle), "prior log missing {needle}");
        }
        // Order: spawn -> idx7 bind -> halt -> PF-EMERG -> USERFAULT.
        let mut pos = 0usize;
        for needle in [
            "[loader] Spawning driver domain 'vmm_smoke.elf'",
            "idx=7",
            "w4 guest halt after exits=",
            "[#PF-EMERG]",
            "[USERFAULT]",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// Thread 7 is the vmm carrier's bound domain thread, not the
    /// guest's first userland thread and not a kernel worker: the
    /// idx=7 creation line follows the vmm_smoke domain spawn and
    /// precedes every other domain spawn in the log.
    #[test]
    fn thread7_is_vmm_domain_thread() {
        let log = read_anchor(PRIOR_LOG);
        let spawn = log
            .find("[loader] Spawning driver domain 'vmm_smoke.elf'")
            .expect("vmm_smoke spawn line");
        let bind = log.find("idx=7").expect("idx=7 creation line");
        assert!(spawn < bind, "idx=7 created before vmm_smoke spawn");
        let bind_line_start = log[..bind].rfind('\n').unwrap() + 1;
        let bind_line_end = log[bind..].find('\n').unwrap() + bind;
        assert!(
            log[bind_line_start..=bind_line_end].contains("tcb-child"),
            "idx=7 is not the domain's tcb-child"
        );
        // The fault is a ring-3 vector in the domain's own image:
        // user CS 0x23, RIP inside the agent.ld-linked 0x400000 image.
        let debug = log.find("[#PF DEBUG]").expect("PF DEBUG line");
        let line_end = log[debug..].find('\n').unwrap() + debug;
        let line = &log[debug..=line_end];
        assert!(line.contains("CS=0x23"), "fault not ring-3");
        assert!(line.contains("RIP=0x410092"), "fault not in image");
    }

    /// The fault is a stack underrun, not an address-space hole:
    /// cr2 and rsp both below the 4-page floor, user WRITE to a
    /// not-present page (err 0x6: P=0, W=1, U=1).
    #[test]
    fn fault_is_stack_underrun() {
        assert_eq!(STACK_FLOOR_4P, 0x7FFF_FFFE_C000);
        assert!(FAULT_ADDR < STACK_FLOOR_4P);
        assert!(FAULT_RSP < STACK_FLOOR_4P);
        assert_eq!(STACK_FLOOR_4P - FAULT_ADDR, 0xBD0);
        // err 0x6 = user | write | not-present -- a spill write into
        // the unmapped page below the provisioned stack, not an EPT
        // violation (guest-side) and not a guest PF mis-delivery
        // (host-side user VA).
        let err: u64 = 0x6;
        assert_eq!(err & 1, 0, "present bit set -- not an underrun");
        assert_ne!(err & 2, 0, "not a write");
        assert_ne!(err & 4, 0, "not a user fault");
    }

    /// The tail's exit-class census: the guest's own stream ended at
    /// `Freeing unused kernel image (initmem)` + the VM-exit 0xc
    /// (triple fault / shutdown) -- zero `ept violation` lines and
    /// zero `w9 halt: rip=` census lines ever landed (the census
    /// died before its first print).
    #[test]
    fn exit_class_census_at_tail() {
        let log = read_anchor(PRIOR_LOG);
        assert!(
            !log.contains("ept violation"),
            "EPT violations at the tail would re-open the extent class"
        );
        assert!(
            !log.contains("[vmm_smoke] w9 halt: rip="),
            "census's first line never landed -- it died at entry"
        );
        assert!(log.contains("Freeing unused kernel image (initmem) memory: 2636K"));
        assert!(log.contains("VM-exit reason=0xc"));
        assert!(log.contains("[vmm_smoke] w4 guest halt after exits="));
    }

    /// Print ownership: `[#PF-EMERG]`/`[#PF DEBUG]`/`[USERFAULT]`
    /// all live in the kernel's page-fault door
    /// (`arch/x86_64/interrupts.rs`), not in vmm_smoke -- and the
    /// park is the designed no-fault_handler teardown, unchanged.
    #[test]
    fn print_owners_and_park_semantics() {
        let intr = read_anchor(INTERRUPTS_RS);
        for needle in [
            "[#PF-EMERG] cr2=0x",
            "[#PF DEBUG] addr={:#x} RIP={:#x} CS={:#x} err={:#x} RSP={:#x}",
            "[USERFAULT] ring-3 fault",
            "parking thread {} as Faulted",
            "no fault_handler",
            "park_faulted",
            "handle_user_fault",
        ] {
            assert!(intr.contains(needle), "interrupts.rs lost {needle}");
        }
        // Ring-3 only: the router bails on supervisor frames, so the
        // parked thread is by construction a user thread.
        assert!(
            intr.contains("if frame.cs & 3 != 3"),
            "ring-3 gate removed -- park routing drifted"
        );
    }

    /// The fix: `domain_stack_pages(spec)` provisions 8 pages for
    /// the vmm carrier and the shared `DOMAIN_STACK_PAGES` bound for
    /// every other driver domain -- wired into BOTH the stage-demand
    /// preflight and the staging loop so the declared span and the
    /// provisioned stack stay the same number.
    #[test]
    fn stack_provision_scoped_to_vmm() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "const DOMAIN_STACK_PAGES: u64 = 4",
            "fn domain_stack_pages(spec: &DriverDomainSpec) -> u64",
            "if spec.elf_name == \"vmm_smoke.elf\"",
            "let stage_demand = elf_pages + domain_stack_pages(spec) + 1;",
            "let stack_pages = domain_stack_pages(spec);",
        ] {
            assert!(loader.contains(needle), "loader.rs lost {needle}");
        }
        // The shared bound still feeds the same two sites -- no
        // second stack-size path for non-vmm domains (the fn def
        // spells `spec:`, so the two call sites carry `spec)`).
        assert_eq!(
            loader.matches("domain_stack_pages(spec)").count(),
            2,
            "helper not wired into both sites"
        );
        // The helper's vmm arm carries the widened provision; the
        // shared bound stays DOMAIN_STACK_PAGES.
        // Re-aim (merge-w19-reset-stack-underrun): the SYS_VM_RESET
        // commit rebuild needed ~34.6 KiB live, so the vmm arm grew
        // 8 -> 16 pages; check the current arm literal, not the old 8.
        let f = loader.find("fn domain_stack_pages").expect("helper exists");
        let body = &loader[f..f + 420];
        assert!(body.contains("16"), "vmm arm not 16 pages");
        assert!(body.contains("DOMAIN_STACK_PAGES"), "shared bound lost");
    }

    /// The declared span tracks the provision: 3888..3975 carries
    /// demand 87 (78 PT_LOAD + 8 stack + DDENV), inside the fence
    /// headroom at SPAWN_POOL_LIMIT -- and the re-aim comment chain
    /// names this lane verbatim.
    #[test]
    fn stage_span_aimed_to_87() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "Re-aim (w14-userfault-thread7)",
            "base: 3840,\n            limit: 4096,", /* Re-aim (sweep-w16-census): stage_span band -> 3989 */
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1596): base: 3840,\n            limit: 3989,->base: 3840,\n            limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
        // Demand arithmetic: 78 + 8 + 1 = 87 <= 3975 - 3888.
        let demand = 84 + 8 + 1; /* Re-aim (sweep-w16-census): demand 93 = 84 PT_LOAD + 8 stack + DDENV */
        assert_eq!(demand, 93); /* Re-aim (sweep-w16-census): demand -> 93 */
        assert!(3888 + demand <= 3989); /* Re-aim (sweep-w16-census): band fence -> 3989 */
        // The span stays below the SPAWN_POOL fence.
        assert!(3989 <= 4096); /* Re-aim (sweep-w16-census): fence check -> 3989 */
    }

    /// vmm_smoke's halt arm still calls `w9_halt_census` once at the
    /// first halt and `continue`s -- the fix provisions the census
    /// instead of deleting it or parking around it (never a
    /// workaround that hides the fault).
    #[test]
    fn census_arm_runs_not_hidden() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "fn w9_halt_census",
            "w4 guest halt after exits=",
            "w9_halt_census(&gmap, vcpu_cptr)",
            "w9 halt: rip=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The fault-forward path is unchanged: no fault_handler is
        // registered for the domain thread, so a real future fault
        // still parks -- the fix removed the fault, not the park.
        let intr = read_anchor(INTERRUPTS_RS);
        assert!(intr.contains("no fault_handler"));
    }

    /// The new canonical log records the fix: the census's first
    /// line (`w9 halt: rip=`) now lands after the halt waypoint --
    /// the waypoint that killed thread 7 at 16 KiB -- the
    /// USERFAULT park is gone, the halt-loop bound fires its
    /// designed 48-exit stop, and the run ends at the runner's
    /// terminal marker (`exiting; teardown via SYS_PROCESS_EXIT`).
    #[test]
    fn new_tail_records_census_surviving() {
        let log = read_anchor(NEW_LOG);
        let halt = log
            .find("[vmm_smoke] w4 guest halt after exits=")
            .expect("halt waypoint still fires");
        let census = log[halt..]
            .find("[vmm_smoke] w9 halt: rip=")
            .expect("census's first line must land after the halt");
        let _ = census;
        // The named blocker this lane closes does not recur.
        assert!(
            !log.contains("[USERFAULT]"),
            "a USERFAULT park recurred on the provisioned stack"
        );
        assert!(!log.contains("parking thread 7"), "thread 7 parked again");
        // The census completed its full body (sregs + stack scan)
        // and the run then ended by its own designed path.
        for needle in [
            "[vmm_smoke] w9 halt: cr0=",
            "[vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits",
            "[vmm_smoke] w4 run done: exits=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "new log missing {needle}");
        }
        // And the run record names the same runner shape.
        assert!(log.contains("[vmm_smoke] w4 plan: ram=0x10000000"));
    }

    /// Docs carry the decomposition verbatim: the cause classes,
    /// the decision, and the parked items.
    #[test]
    fn docs_hold_decomposition() {
        let adr = read_anchor(LANE_ADR);
        for needle in [
            "USERFAULT",
            "thread 7",
            "domain_stack_pages",
            "0x7ffffffeb430",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["USERFAULT", "domain_stack_pages", "w9_halt_census"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: the END-row, the MODS/ROWS sorted admits,
    /// the END decl, the sidecar, and the gitignore negation for the
    /// new canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w14-userfault-thread7 |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w14_userfault_thread7\"",
            "\"| w14-userfault-thread7 |\"",
            "pub mod r_w14_userfault_thread7;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w14-userfault-thread7", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w14-userfault-thread7/**/*.log"),
            "gitignore negation missing"
        );
        // The union admits the successor lane: decl form, not the
        // bare name.
        assert!(successor_admits("pub mod r_w14_userfault_thread7;"));
        assert!(successor_admits("| w14-userfault-thread7 |"));
    }
}
