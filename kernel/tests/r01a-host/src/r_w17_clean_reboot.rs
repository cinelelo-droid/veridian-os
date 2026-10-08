//! Pins for lane `w17-clean-reboot` -- the guest reset path
//! mapped and armed end-to-end, with the honest bounds named
//! verbatim where the base stops the guest before any reset
//! request can reach a door:
//!
//! * the reset doors the image can take are all armed leg-side:
//!   the 8042 pulse command at port 0x64 (`v >= 0xF0 && v&1==0`
//!   -- `reboot -f` writes 0xFE there before falling to CF9),
//!   the PCI reset-control write at 0xCF9 (an LPC port, NOT a
//!   CF8 byte lane -- the arm sits ahead of the config window),
//!   and the triple-fault SHUTDOWN exit. Each latches
//!   `w17r_pending`; a top-of-loop commit re-stages the authored
//!   pages, reconstructs the legacy models, clears the leg's
//!   segment shadows, and re-authors the flat-32 entry. The
//!   bzImage/initrd spans ride e820 RESERVED entries so a
//!   second boot reads them intact.
//! * a base regression unblocked in-leg: the contract probe's
//!   `vm_inject_interrupt(vm_cptr, 0x40)` commits an ext-int
//!   that parks `staged_inject` across the whole IF=0 early
//!   boot. The w16-pf-delivery bitmap now exits copy_bootdata's
//!   universal #PF, and every reflect starves on the occupied
//!   slot -- a guaranteed livelock inside the first exits. The
//!   probe's accepted arm is skipped on the linux-carrier
//!   profile; every other payload profile keeps it.
//! * the honest bound, verbatim: past the probe fix the guest
//!   boots into a demand-page storm where the same class recurs
//!   deeper -- the guest's own timer inject (vec=0xec) arms the
//!   slot while a write-#PF reflect starves at
//!   `rip=0xffffffff822ac270` (the F-W16XI class; the
//!   queue-side fix belongs to w17-inject-starvation, not this
//!   lane). `w17r starve bound` closes the run with census
//!   after 512 refused reflects at one rip instead of riding
//!   the exit cap into the QEMU timeout.
//!
//! Canonical evidence:
//! `kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log`
//! -- probe skipped, early #PF reflects deliver cleanly, the
//!   starve bound names the occupied-slot storm, the run closes
//!   with `w17r done:` census (reqs=0: no reset path is ever
//!   reached -- the doors sit armed behind a bound the guest
//!   cannot pass on this base).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const MAIN: &str = "vmm_smoke/src/main.rs";
    const NEW_LOG: &str = "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_CLEAN_REBOOT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w17-clean-reboot.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The reset doors are verbatim: port consts, the 8042 pulse
    /// filter, the CF9 reset-control arm + shadow, the status-read
    /// arm, and the triple-fault SHUTDOWN arm.
    #[test]
    fn reset_doors_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "const W17R_KBD_PORT: u16 = 0x64;",
            "const W17R_CF9_PORT: u16 = 0xCF9;",
            "port == W17R_KBD_PORT",
            "v >= 0xF0 && v & 1 == 0",
            "w17r reset req kbd v=",
            "port == W17R_CF9_PORT",
            "w17r reset req cf9 v=",
            "w17r_cf9_shadow",
            "w17r reset req triple",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The 8042 status-read arm returns 0x04 (system flag set,
        // IBF clear) so `kb_wait` exits its poll on the first read.
        let status = leg
            .find("the reset door's poll")
            .expect("status arm comment");
        let window = &leg[status..status + 1200];
        assert!(window.contains("0x04"), "status arm lost its value");
        // Both write arms sit ahead of the PCI config window arm.
        for door in ["port == W17R_KBD_PORT", "port == W17R_CF9_PORT"] {
            let pos = leg.find(door).expect("write arm");
            let after = &leg[pos..];
            let window_pos = after
                .find("PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4")
                .expect("config window follows the door arm");
            assert!(
                window_pos < 16000, /* Re-aim (w25-acpi-poweroff): 4000
                                    -> 16000 -- the lane's PM1a + extended-sleep
                                    arms landed between the reset doors and the PCI
                                    window; ordering (door ahead of CF8) unchanged */
                "door arm is not ahead of CF8 window"
            );
        }
    }

    /// The commit machinery is verbatim: pending latch, defer on
    /// the in-flight door, the bound drop, restage + model
    /// reconstruction + re-author, the script re-feed, and the
    /// census print.
    #[test]
    fn commit_machinery_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "w17r_pending = true;",
            "if w17r_pending {",
            "if w15_inj_in_flight {",
            "w17r_defer += 1;",
            "const W17R_MAX_RESETS: u64 = 2;",
            "w17r reset commit n=",
            "w17r_reserve_payload(",
            "fn author_vcpu_entry(vcpu_cptr: u64) -> bool {",
            "author_vcpu_entry(vcpu_cptr)",
            "w17r re-authored: flat-32 entry",
            "w17r_script_off = 0;",
            "fn w17_restage_frame(",
            "w17r done: reqs=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The commit defers while the inject door is in flight --
        // the armed vector belongs to the vCPU state the commit
        // replaces.
        let pending = leg.find("if w17r_pending {").expect("commit block");
        let window = &leg[pending..pending + 700];
        let defer = window.find("w17r_defer += 1;").expect("defer arm");
        let commit = window.find("w17r_commit += 1;").expect("commit arm");
        assert!(defer < commit, "defer must precede the commit arm");
    }

    /// Re-aim (corr-w17-clean-reboot): the probe-skip gate is
    /// REMOVED (F-W17CR-REV-3) -- the demote machinery merged via
    /// w17-inject-starvation closes the wedge precondition, so the
    /// gate was dead protection dropping the accepted arm on the
    /// densest profile. This pin now asserts the restored state:
    /// the accepted arm runs unconditionally (no `w4_payload_armed`
    /// gate in main.rs, no `w17r_payload_armed` helper in the leg),
    /// and the refused arm still follows.
    #[test]
    fn probe_skip_gate_verbatim() {
        let main = read_anchor(MAIN);
        for needle in [
            "vm_inject_interrupt(vm_cptr, 0x40)",
            "vm_inject_interrupt accepted vector=0x40",
            "vm_inject_interrupt refused on non-vm",
        ] {
            assert!(main.contains(needle), "main.rs lost {needle}");
        }
        for gone in [
            "w4_payload_armed",
            "linux_leg::w17r_payload_armed()",
            "vm_inject_interrupt probe skipped",
        ] {
            assert!(
                !main.contains(gone),
                "main.rs kept the dropped gate token {gone}"
            );
        }
        assert_eq!(
            main.matches("boot::").count(),
            0,
            "main.rs gained a boot:: site -- the parked consumer bound moved"
        );
        let leg = read_anchor(LINUX_LEG);
        for gone in ["pub fn w17r_payload_armed() -> bool", "member_count >= 2"] {
            assert!(
                !leg.contains(gone),
                "linux_leg.rs kept the dropped helper token {gone}"
            );
        }
        // The accepted arm precedes the refused arm -- the contract
        // probe now commits before the wrong-cap refusal on every
        // profile.
        let accepted = main
            .find("vm_inject_interrupt(vm_cptr, 0x40)")
            .expect("accepted arm");
        let refused = main
            .find("vm_inject_interrupt refused on non-vm")
            .expect("refused probe");
        assert!(
            accepted < refused,
            "refused arm must follow the accepted arm"
        );
    }

    /// The starvation bound is verbatim: the rip-tracked refusal
    /// counter and its close print.
    #[test]
    fn starve_bound_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "const W17R_STARVE_BOUND: u64 = 512;",
            "w17r_starve_rip",
            "w17r_starve_n += 1;",
            "w17r starve bound: ",
            " refused injects rip=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The canonical log records the lane: the probe skipped, the
    /// early #PF reflects delivered, the starve bound named the
    /// storm, and the census closed the run. The reset census is
    /// the honest bound verbatim: no reset request reached a door
    /// on this base.
    #[test]
    fn log_records_the_lane() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[vmm_smoke] vm_inject_interrupt probe skipped (w4 payload armed)",
            "[vmm_smoke] w4 exception vector=0xe",
            "[vmm_smoke] w17r starve bound: ",
            " refused injects rip=",
            "[vmm_smoke] w4 run done: exits=",
            "[vmm_smoke] w17r done: reqs=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // Order: probe skip -> early reflected #PFs -> the starve
        // bound -> run-done -> reset census -> teardown.
        let mut pos = 0usize;
        for needle in [
            "probe skipped (w4 payload armed)",
            "vector=0xe",
            "w17r starve bound:",
            "w4 run done: exits=",
            "w17r done: reqs=",
            "exiting; teardown",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The honest bound: the census carries zero requests --
        // no guest reset path ran (the doors sit armed but the
        // starve bound fires before userspace can issue one).
        let census = log
            .find("[vmm_smoke] w17r done: reqs=")
            .expect("w17r census");
        let tail = &log[census..log.len().min(census + 200)];
        assert!(
            tail.contains("reqs=0"),
            "a reset request fired -- census must stay honest"
        );
        // A clean first-boot #PF reflect exists before the storm --
        // the probe skip held its promise.
        let first_pf = log.find("w4 exception vector=0xe").expect("first #PF");
        let window = &log[first_pf..first_pf + 400];
        assert!(
            !window.contains("interrupt inject slot occupied"),
            "the first reflect was refused"
        );
    }

    /// Docs carry the mechanism + named bounds verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x64",
            "0xCF9",
            "triple",
            "w17r_pending",
            "w17r_reserve_payload",
            "author_vcpu_entry",
            // Re-aim (corr-w17-clean-reboot): the doc now carries the
            // drain machinery + the dropped gate's correction instead
            // of the removed `w4_payload_armed` gate name.
            "W17R_DRAIN_EXITS",
            "inject_demotable",
            "w17r starve bound",
            "F-W16XI",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation for the canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-clean-reboot |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w17_clean_reboot\"",
            "\"| w17-clean-reboot |\"",
            "pub mod r_w17_clean_reboot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w17-clean-reboot", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w17-clean-reboot/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w17_clean_reboot;"));
        assert!(successor_admits("| w17-clean-reboot |"));
    }
}
