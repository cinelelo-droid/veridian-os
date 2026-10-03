//! Pins for lane `w24-ap-bringup-bound` -- the 2nd-vCPU (AP) bringup
//! continuation past the `unhandled-AP-EPT` bound at GPA 0x7000 that
//! ext-smp-ipi named.
//!
//! THE BOUND (committed prior evidence, `kernel/logs/ext-smp-ipi/
//! carrier.log`): after INIT->deassert->2xSIPI->10 real exits, the AP's
//! exit 11 was an EPT EXEC violation (`qual=0x19c` bit2) at GPA 0x7000
//! -- the authored ZPAGE mapped `perms_rw`. The trampoline page itself
//! (0x99000, inside the [0xA000,0xF0000) zero run) was always backed;
//! the fault was an invented NX bit on conventional sub-1MiB RAM.
//!
//! THE TWO LAYERS: the upstream trigger (a stale parked image resumed
//! after the CR-emulation fold -- F-SMP-2/F-SMP-3) was closed by
//! ext-vmcs-state (db1292091) between lanes: the new run's exit-10 door
//! print shows the evolved `cr0=0x80050033 efer=0xd01`, and the AP
//! resumes into `ljmp` -> `jmpq *tr_start` -> the kernel-VA
//! `secondary_startup_64` path. This lane closes the model layer: the
//! authored ZPAGE (0x7000), GDT (0x9000) and ACPI (0xF0000) pages are
//! mapped `perms_rwx`, matching silicon -- sub-1MiB conventional RAM
//! has no execute distinction. A bounded `w24_ept_diag` dump now arms
//! every `unhandled-AP-EPT` stop so a future recurrence carries the
//! bytes the guest fetched.
//!
//! THE NEW FRONTIER (committed carrier log): 36 AP exits ending inside
//! `cpuhp_ap_sync_alive` at rip=0xffffffff812ffbab -- the AP published
//! SYNC_STATE_ALIVE and spins for the BSP-side SYNC_STATE_SHOULD_ONLINE
//! write. Census `bound=entry-budget`, `long=1`, `ap-exits=36`,
//! `ap-failures=0`; the cpu1 per-cpu threads (`cpuhp/1`, `migration/1`,
//! `ksoftirqd/1`) exist in the w16 task dump. A companion base+diag run
//! (perms_rw restored) reached the identical frontier -- the old bound
//! is gone at the upstream layer and its model surface is removed here.
//! See docs/tracku/W24_AP_BRINGUP_BOUND.md for the evidence map.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const LANE_DOC: &str = "docs/tracku/W24_AP_BRINGUP_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.log";
    const BASE_DIAG_LOG: &str = "kernel/logs/w24-ap-bringup-bound/carrier-base-diag.log";

    /// The fix: authored sub-1MiB pages (ZPAGE/GDT/ACPI) carry
    /// silicon's perms_rwx, the W24 rationale comment is present, and
    /// the initrd keeps its data-only perms_rw.
    #[test]
    fn authored_pages_execute_like_silicon() {
        let leg = read_anchor(LEG);
        for needle in [
            "W24 (ap-bringup-bound): the authored sub-1MiB pages model",
            "if gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rwx).is_err()",
            "gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rwx)",
            "gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rwx)",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The data-payload distinction is preserved: initrd stays rw.
        assert!(
            leg.contains("perms_rw -- a high-GPA data payload outside this class"),
            "initrd perms_rw rationale lost"
        );
        // No authored sub-1MiB page may regress to perms_rw.
        assert!(
            !leg.contains("gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rw)"),
            "ZPAGE regressed to exec-deny"
        );
        assert!(
            !leg.contains("gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rw)"),
            "GDT regressed to exec-deny"
        );
        assert!(
            !leg.contains("gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rw)"),
            "ACPI regressed to exec-deny"
        );
    }

    /// The bound diagnostic: every unhandled-AP-EPT arm spills the
    /// fault page, the rip page, the blob's .text32/.text64/pgd/header
    /// windows and the kernel-VA pointer scan before stopping.
    #[test]
    fn ept_bound_diag_armed() {
        let entry = read_anchor(SMP_ENTRY);
        for needle in [
            "w24_ept_diag(gmap, p0, p1, rip);",
            "fn w24_ept_diag(gmap: &GpaMap, gpa: u64, p1: u64, rip: u64)",
            "self.stop(\"unhandled-AP-EPT\");",
            "[vmm_smoke] w24 diag gpa=",
            "[vmm_smoke] w24 diag @",
            "[vmm_smoke] w24 diag kptr @",
        ] {
            assert!(entry.contains(needle), "smp_entry.rs lost {needle}");
        }
        for window in ["0x99f00", "0x9a000", "0x9c000", "0x9d000"] {
            assert!(
                entry.contains(window),
                "smp_entry.rs lost diag window {window}"
            );
        }
    }

    /// The committed carrier log: the AP progressed to the kernel-VA
    /// cpuhp park. `long=1`, 36 exits, the kernel-VA exit ledger, the
    /// serviced LAPIC MMIO, the GS_BASE percpu write, and the parked
    /// cpuhp spin -- and the old bound's name is absent.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0",
            "ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x80050033 efer=0xd01 cs=0x8",
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b",
            "ext-smp AP exit: n=20 kind=0x7 p0=0xfee00020",
            "ext-smp AP exit: n=21 kind=0x4 p0=0x1c0000101 p1=0xffff88808bc8c000",
            "ext-smp AP exit: n=32 kind=0xc p0=0x0 p1=0x0 rip=0xffffffff812ffbab",
            "ap-attempts=36 ap-exits=36 ap-failures=0",
            "protected=1 long=1 cpl3=0 bound=entry-budget",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The old bound's name never appears on the new run.
        assert!(
            !log.contains("ext-smp AP bound: unhandled-AP-EPT"),
            "unhandled-AP-EPT bound recurred on the fixed run"
        );
        assert!(
            !log.contains("p0=0x7000"),
            "an EPT exit at the authored ZPAGE recurred"
        );
        // cpu1's per-cpu threads exist in the w16 task dump: pid 21
        // is cpuhp/1 (comm LE `0x312f7068757063`).
        assert!(
            log.contains("0x312f7068757063"),
            "cpuhp/1 task absent from w16 dump"
        );
        // The AP parked on the cpuhp spin: timer exits at the
        // cpuhp_ap_sync_alive rip dominate the tail of the ledger.
        let park = log.matches("rip=0xffffffff812ffb").count();
        assert!(park >= 5, "expected >=5 cpuhp-park timer exits, got {park}");
    }

    /// The companion run (perms_rw restored on authored pages, diag
    /// armed): identical frontier, proving the old bound did not
    /// depend on the perms field alone -- the upstream stale-resume
    /// layer is gone -- while the diag stayed silent (no EPT bound).
    #[test]
    fn base_diag_log_evidence() {
        let log = read_anchor(BASE_DIAG_LOG);
        for needle in [
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b",
            "rip=0xffffffff812ffbab",
            "ap-attempts=36 ap-exits=36 ap-failures=0",
            "protected=1 long=1 cpl3=0 bound=entry-budget",
        ] {
            assert!(log.contains(needle), "base-diag log lost {needle}");
        }
        assert!(
            !log.contains("w24 diag gpa="),
            "base-diag run hit an unhandled-AP-EPT bound"
        );
        assert!(
            !log.contains("ext-smp AP bound: unhandled-AP-EPT"),
            "base-diag run reproduced the old bound"
        );
    }

    /// Docs carry the two-layer mechanism (ext-vmcs-state's upstream
    /// closure + this lane's model-layer fix), the blob layout, the
    /// named next bound, and the honest perms-vs-outcome record.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-ap-bringup-bound",
            "unhandled-AP-EPT",
            "0x7000",
            "perms_rwx",
            "perms_rw",
            "ext-vmcs-state",
            "cpuhp_ap_sync_alive",
            "0xffffffff812ffbab",
            "SYNC_STATE_SHOULD_ONLINE",
            "secondary_startup_64",
            "trampoline_header",
            "w24_ept_diag",
            "entry-budget",
            "long=1",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-ap-bringup-bound |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w24_ap_bringup_bound\"",
            "\"| w24-ap-bringup-bound |\"",
            "pub mod r_w24_ap_bringup_bound;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-ap-bringup-bound", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-ap-bringup-bound/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w24_ap_bringup_bound.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w24_ap_bringup_bound;"));
        assert!(successor_admits("| w24-ap-bringup-bound |"));
    }
}
