//! Lane `w14-vmm-stack`: host pins for the per-spec domain stack sizing
//! that closes the halt-census overflow bound (the committed
//! w13-guest-oom carrier's `[#PF-EMERG]` park).
//!
//! The defect, verbatim from
//! `kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`:
//! the guest completes kernel init (Freeing unused kernel image /
//! initmem), the leg's halt waypoint fires (`w4 guest halt after
//! exits=31760`), and the `w9_halt_census` call faults on a
//! stack-proximate user WRITE at `cr2=0x00007ffffffeb430`
//! (`rsp=0x00007ffffffeb408`) — `0x7FFF_FFFF_0000 - 0x7FFF_FFFE_B430`
//! = `0x4BD0` (19,408 B ≈ 19 KiB) below the fixed top, ~3 KiB past
//! the 4-page (16 KiB) provision. The kernel parks thread 7 as
//! Faulted; the runner's terminal marker never emits.
//!
//! The fix: `DriverDomainSpec.stack_pages` — every domain declares its
//! stack size; the stage-demand preflight counts it and the staging
//! loop maps exactly that many zeroed pages below the fixed top. The
//! vmm declares 16 pages (64 KiB, 0xB430 ≈ 45 KiB margin over the
//! deepest observed write — the census faulted early in its walk, so
//! the unmeasured tail rides the margin); every other domain keeps
//! `DOMAIN_STACK_PAGES` (4).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER_RS: &str = "init/src/loader.rs";
    const PM_RS: &str = "init/src/pm_delegation.rs";
    const LANE_DOC: &str = "docs/tracku/W14_VMM_STACK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w14-vmm-stack.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CANON_LOG: &str =
        "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";

    /// The field + both consumption sites.
    #[test]
    fn spec_field_and_consumption_sites() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "pub stack_pages: u64,",
            "let stage_demand = elf_pages + spec.stack_pages + 1;",
            "let stack_pages = spec.stack_pages;",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let pm = read_anchor(PM_RS);
        assert!(
            pm.contains("stack_pages: DOMAIN_STACK_PAGES,"),
            "pm spec missing the default stack_pages arm"
        );
    }

    /// Every spec literal declares its stack; exactly one (the vmm)
    /// names the 16-page const.
    #[test]
    fn every_spec_declares_its_stack() {
        let loader = read_anchor(LOADER_RS);
        let defaults = loader.matches("stack_pages: DOMAIN_STACK_PAGES,").count();
        let vmm = loader.matches("stack_pages: VMM_DOMAIN_STACK_PAGES,").count();
        assert_eq!(defaults, 9, "nine loader specs carry the default");
        assert_eq!(vmm, 1, "exactly one spec (the vmm) declares 16 pages");
    }

    /// The consts: default 4, vmm 16, and the sizing rationale pinned
    /// in the source.
    #[test]
    fn stack_consts_and_sizing() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "const DOMAIN_STACK_PAGES: u64 = 4;",
            "const VMM_DOMAIN_STACK_PAGES: u64 = 16;",
            "cr2=0x7FFF_FFFE_B430",
            "0x4BD0 (19,408 B",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // Sizing arithmetic: the deepest observed write is 0x4BD0
        // below the top; 16 pages = 0x10000 covers it with 0xB430
        // (~45 KiB) margin.
        let deepest = 0x7FFF_FFFF_0000u64 - 0x7FFF_FFFE_B430u64;
        assert_eq!(deepest, 0x4BD0);
        let provision = 16u64 * 4096;
        assert!(deepest < provision);
        assert_eq!(provision - deepest, 0xB430);
    }

    /// The vmm band covers the demand arithmetic exactly.
    #[test]
    fn vmm_band_covers_demand() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains(
                "stage_span: SlotSpan {\n            base: 3888,\n            limit: 3983,\n        },"
            ),
            "vmm stage_span band drifted off 3888..3983"
        );
        // demand = 78 PT_LOAD + 16 stack + DDENV = 95 = limit - base.
        assert_eq!(3983 - 3888, 95);
        // The fence headroom holds: 3983..4096 = 113 slots.
        assert_eq!(4096 - 3983, 113);
    }

    /// The bound evidence stays pinned in the committed carrier log:
    /// the fault triple + the park + the terminal-marker miss.
    #[test]
    fn bound_evidence_in_canonical_log() {
        let log = read_anchor(CANON_LOG);
        for needle in [
            "Freeing unused kernel image (initmem) memory: 2636K",
            "[vmm_smoke] w4 guest halt after exits=31760",
            "[#PF-EMERG] cr2=0x00007ffffffeb430 rip=0x0000000000410092 rsp=0x00007ffffffeb408 err=0x0000000000000006",
            "[USERFAULT] ring-3 fault, no fault_handler — parking thread 7 as Faulted",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        assert!(
            !log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker present — the bound moved, update the pins"
        );
    }

    /// The lane doc names the defect, the evidence, the fix, and the
    /// honest bound (K-leg proof is silicon-side).
    #[test]
    fn lane_doc_names_bound_and_fix() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "cr2=0x7FFF_FFFE_B430",
            "0x4BD0",
            "stack_pages",
            "VMM_DOMAIN_STACK_PAGES",
            "3888..3983",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w14-vmm-stack |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w14_vmm_stack;" || successor_admits(last_mod)
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 582, /* this lane's END row (581 wave1 + 1) */
            "TRACK-U row census drifted"
        );
    }
}
