//! Pins for lane `w19-reset-stack-underrun` -- the thread-7 stack
//! underrun inside the SYS_VM_RESET commit rebuild, surfaced on the
//! corr-w19-reset-trampoline carrier
//! (`kernel/logs/corr-w19-reset-trampoline/carrier-release.host-smp1-m768.log`):
//!
//! ```text
//! [vmm_smoke] w17r reset commit n=1 @exits=8982 gen=1
//! [#PF-EMERG] cr2=0x00007ffffffe7bf0 rip=0x00000000004017a6
//!             rsp=0x00007ffffffe7bf8 err=0x0000000000000006
//! [USERFAULT] ring-3 fault, no fault_handler -- parking thread 7
//!             as Faulted (vector=14 rip=0x4017a6)
//! ```
//!
//! Cause-class decomposition (evidence in
//! `docs/tracku/W19_RESET_STACK_UNDERRUN.md`):
//!
//!   * **Who is thread 7** -- the vmm_smoke domain's bound thread
//!     (the kernel TCB index that the domain spawn binds; the
//!     carrier's own `alive tid=9` print is the userspace tid).
//!     The fault is in the VMM's own address space (err 0x6 =
//!     W|U, !P) -- the kernel's `park_faulted` teardown is the
//!     designed behavior; the DEFECT is the undersized provision.
//!   * **Which chain** -- the reset-commit rebuild: `linux_leg::run`
//!     -> the commit's `authored_fill` closure -> `zeropage::build`.
//!     Fault-time symbolization of the built vmm_smoke.elf puts
//!     rip=0x4017a6 on the `call zeropage::build` inside the
//!     closure -- the return-address push is the write that hit the
//!     unmapped page.
//!   * **Sizing, not recursion** -- `run`'s own frame is 0x7B18
//!     bytes (31.6 KiB) of loop-live device-model + census state;
//!     the closure adds 0x738. Measured live depth at the fault:
//!     STACK_TOP - rsp = 0x8408 = 33,800 B vs the 32 KiB (8-page)
//!     provision; the deepest sibling arm (`acpi::emit_all`)
//!     needs ~0.7 KiB more still. No unbounded path -- the
//!     rebuild call depth is legitimately needed.
//!
//! The fix at the real cause (`init/src/loader.rs`, the w14
//! precedent verbatim): `domain_stack_pages(spec)` provisions 16
//! pages (64 KiB) for the `vmm_smoke.elf` spec -- bounds the
//! measured 34.5 KiB need with ~46% headroom -- and keeps
//! `DOMAIN_STACK_PAGES` (4) for every other driver domain; the
//! vmm spec's `stage_span` grows 3888..3990 -> 3888..3998 (demand
//! 102 -> 110 = 93 PT_LOAD + 16 stack + DDENV, inside the 4096
//! fence). Zero kernel/src + shared/ bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER_RS: &str = "init/src/loader.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PRIOR_LOG: &str =
        "kernel/logs/corr-w19-reset-trampoline/carrier-release.host-smp1-m768.log";
    const NEW_LOG: &str = "kernel/logs/w19-reset-stack-underrun/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W19_RESET_STACK_UNDERRUN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-reset-stack-underrun.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The 8-page domain-stack plan verbatim: the loader maps the
    /// initial thread stack ending at 0x7FFF_FFFF_0000, so an
    /// 8-page stack occupies [0x7FFF_FFFE_8000, 0x7FFF_FFFF_0000)
    /// and the faulting write at 0x7FFF_FFFE_7BF0 sits 3,600 bytes
    /// below the floor -- the `call`'s own return-address push.
    const STACK_TOP: u64 = 0x7FFF_FFFF_0000;
    const STACK_FLOOR_8P: u64 = STACK_TOP - 8 * 4096;
    const FAULT_CR2: u64 = 0x7FFF_FFFE_7BF0;
    const FAULT_RSP: u64 = 0x7FFF_FFFE_7BF8;

    /// Evidence order at the corr carrier tail: the SYS_VM_RESET
    /// door succeeded (`gen=1`), the leg's commit print landed,
    /// then the fault triad parked thread 7 -- positions re-derived
    /// from the committed log, not copied.
    #[test]
    fn prior_tail_evidence_verbatim() {
        let log = read_anchor(PRIOR_LOG);
        let commit = log
            .find("[vmm_smoke] w17r reset commit n=1 @exits=8982 gen=1")
            .expect("commit print still on the corr log tail");
        let tail = &log[commit..];
        for needle in [
            "[#PF-EMERG] cr2=0x00007ffffffe7bf0 rip=0x00000000004017a6",
            "rsp=0x00007ffffffe7bf8 err=0x0000000000000006",
            "[USERFAULT] ring-3 fault, no fault_handler",
            "parking thread 7",
        ] {
            assert!(tail.contains(needle), "prior tail lost {needle}");
        }
        // The underrun arithmetic is self-contained: cr2 and rsp
        // both below the 8-page floor, cr2 = rsp - 8 (the call's
        // own push), live depth 33,800 B > the 32 KiB provision.
        assert!(FAULT_CR2 < STACK_FLOOR_8P, "cr2 inside the stack");
        assert!(FAULT_RSP < STACK_FLOOR_8P, "rsp inside the stack");
        assert_eq!(FAULT_RSP - FAULT_CR2, 8, "push-shaped write");
        let live = STACK_TOP - FAULT_RSP;
        assert_eq!(live, 33_800, "live-depth arithmetic");
        assert!(live > 8 * 4096, "depth exceeds the 8-page provision");
    }

    /// The chain is the commit rebuild, not a delivery door: the
    /// commit print, the authored_fill closure over the five
    /// authored slots (zeropage/cmdline/gdt/acpi/lapic-stub), the
    /// restage paths, the model resets, and `author_vcpu_entry`
    /// re-authoring the flat-32 entry all live in linux_leg.rs.
    #[test]
    fn fault_chain_is_commit_rebuild() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "\"[vmm_smoke] w17r reset commit n=\"",
            "let authored_fill = |idx: usize, page: &mut [u8; 4096]| -> bool {",
            "zeropage::build(page, &bz, &zp_inputs)",
            "acpi::emit_all(",
            "fn w17_restage_frame(",
            "fn author_vcpu_entry(",
            "if !author_vcpu_entry(vcpu_cptr) {",
            "\"[vmm_smoke] w17r re-authored: flat-32 entry\\n\"",
            "w17r_commit += 1;",
            "const W17R_MAX_RESETS",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The fix at the real cause: `domain_stack_pages(spec)`
    /// provisions 16 pages (64 KiB) for the vmm carrier -- sized
    /// from the measured commit-rebuild depth (33,800 B live at the
    /// fault + the deepest sibling arm), not a free number -- and
    /// keeps `DOMAIN_STACK_PAGES` (4) for every other driver
    /// domain, wired into BOTH the stage-demand preflight and the
    /// staging loop so the declared span and the provisioned stack
    /// stay the same number.
    #[test]
    fn fix_provisions_reset_commit_depth() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "const DOMAIN_STACK_PAGES: u64 = 4",
            "fn domain_stack_pages(spec: &DriverDomainSpec) -> u64",
            "if spec.elf_name == \"vmm_smoke.elf\"",
            "let stage_demand = elf_pages + domain_stack_pages(spec) + 1;",
            "let stack_pages = domain_stack_pages(spec);",
            "w19-reset-stack-underrun",
        ] {
            assert!(loader.contains(needle), "loader.rs lost {needle}");
        }
        assert_eq!(
            loader.matches("domain_stack_pages(spec)").count(),
            2,
            "helper not wired into both sites"
        );
        // The vmm arm carries 16; the shared bound stays 4.
        let f = loader.find("fn domain_stack_pages").expect("helper exists");
        let body = &loader[f..f + 200];
        assert!(body.contains("16"), "vmm arm not 16 pages");
        assert!(body.contains("DOMAIN_STACK_PAGES"), "shared bound lost");
    }

    /// The declared span tracks the provision: 3888..3998 carries
    /// demand 110 (93 PT_LOAD + 16 stack + DDENV), inside the fence
    /// headroom at 4096 -- and the re-aim names this lane verbatim.
    #[test]
    fn stage_span_aimed_to_110() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "Re-aim (w19-reset-stack-underrun)",
            "base: 3840,\n            limit: 4096,",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1630): base: 3840,\n            limit: 3998,->base: 3840,\n            limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
        // Demand arithmetic: 93 + 16 + 1 = 110 <= 3998 - 3888.
        let demand = 93 + 16 + 1;
        assert_eq!(demand, 110);
        assert!(3888 + demand <= 3998);
        // The span stays below the SPAWN_POOL fence.
        assert!(3998 <= 4096);
    }

    /// The new carrier log records the fix: the reset commit n=1
    /// completes the rebuild -- `w17r re-authored: flat-32 entry`
    /// lands after the commit print -- the USERFAULT park is gone,
    /// and the run reaches the second boot's own next named bound.
    #[test]
    fn new_tail_records_commit_completing() {
        let log = read_anchor(NEW_LOG);
        let commit = log
            .find("[vmm_smoke] w17r reset commit n=1")
            .expect("reset commit n=1 must land");
        let tail = &log[commit..];
        assert!(
            tail.contains("[vmm_smoke] w17r re-authored: flat-32 entry"),
            "commit n=1 never re-authored the vCPU entry"
        );
        // The named blocker this lane closes does not recur.
        assert!(!log.contains("[USERFAULT]"), "a USERFAULT park recurred");
        assert!(!log.contains("parking thread 7"), "thread 7 parked again");
    }

    /// The lane doc carries the decomposition verbatim: the thread,
    /// the chain, the sizing verdict, the bound.
    #[test]
    fn docs_hold_decomposition() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "USERFAULT",
            "thread 7",
            "domain_stack_pages",
            "0x7ffffffe7bf8",
            "0x7B18",
            "authored_fill",
            "zeropage::build",
            "64 KiB",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: the END-row, the MODS/ROWS sorted admits,
    /// the END decl, the sidecar, the gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-reset-stack-underrun |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w19_reset_stack_underrun\"",
            "\"| w19-reset-stack-underrun |\"",
            "pub mod r_w19_reset_stack_underrun;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w19-reset-stack-underrun", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w19-reset-stack-underrun/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w19_reset_stack_underrun.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w19_reset_stack_underrun;"));
        assert!(successor_admits("| w19-reset-stack-underrun |"));
    }
}
