//! Lane `rev-w17-clean-reboot`: the hostile independent review of
//! `w17-clean-reboot` (PR #237 -> `wave1/integration`; lane commit
//! `e23461e68` over base `32c9bcca8`, merged at `5087c9bb0`).
//! Verdict: **REVISE** - 0 critical / 0 major / 2 minor / 1 note.
//! Review doc `kernel/logs/rev-w17-clean-reboot/
//! REVIEW-W17-CLEAN-REBOOT.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`df5d6bec...`) + 39,719 line count, the
//! verbatim census tails and ordering (probe skipped :12147 -> five
//! accepted `w16 inj v=0xe` reflects -> starve bound
//! `512 refused injects rip=0xffffffff822ac270 vec=14` :39694 ->
//! `w4 run done: exits=5090` :39696 -> `w17r done: reqs=0` :39717),
//! the doors/commit/restage machinery verbatim at merge tip, the
//! probe gate confined to the leg's own run condition, the bisect
//! log's wedge onset verbatim (reserve disabled -> the accepted
//! probe still wedges at ~exit 22), and the demote machinery live
//! at merge tip (the wedge's precondition is closed kernel-side).
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr leg
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w17cr_rev1_defer_is_one_exit_not_drain` - the
//!   commit block claims "the door drains on a counted exit
//!   first" and the lane pin repeats "the armed vector belongs
//!   to the vCPU state the commit replaces"; the mechanism is a
//!   one-entry defer on a leg-local flag that clears on every
//!   counted exit's RIP read, blind to `staged_inject` /
//!   `staged_inject_tail` / `pending_vector` (door state
//!   `author_vcpu_entry` never touches). A vector parked
//!   kernel-side survives the commit into the re-authored boot.
//!   Correct state: the commit gates on a real occupancy read
//!   (probe inject / door-exposed flag) or the block names the
//!   parked-survivor case.
//! - `defect_m_w17cr_rev2_tracker_row_stale_figures` - the
//!   `| w17-clean-reboot |` TRACK-U row quotes :12146 /
//!   "four accepted" / :39722 / `exits=5095` against the
//!   committed log's :12147 / five / :39694 / `exits=5090` (the
//!   sidecar carries every correct value). Correct state: the
//!   row reads the committed log's figures.
//! - `defect_n_w17cr_rev3_probe_gate_dead_protection` - the
//!   skip gate is dead protection at merged truth:
//!   `inject_demotable`/`inject_pending_demotable` admit the
//!   #PF reflect over a parked 0x40, so the wedge cannot recur
//!   -- while the gate permanently drops the contract probe's
//!   accepted arm on the profile whose inject traffic is
//!   densest. Correct state: the accepted arm returns, or the
//!   gate's comment names the demote machinery that makes it
//!   defensive rather than load-bearing.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const CARRIER_LOG: &str = "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const BISECT_LOG: &str = "kernel/logs/w17-clean-reboot/bisect-noreserve.log";
    const REVIEW_DOC: &str = "kernel/logs/rev-w17-clean-reboot/REVIEW-W17-CLEAN-REBOOT.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w17-clean-reboot.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === A. The committed numbers re-derived ===

    /// The canonical log's integrity pins plus the census tails
    /// verbatim -- every headline figure re-grepped from the
    /// committed artifact, not trusted. `reqs=0` is the honest
    /// bound: no `w17r reset req` line exists anywhere.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 39_719, "carrier log line count");
        for needle in [
            "[vmm_smoke] vm_inject_interrupt probe skipped (w4 payload armed)",
            "[vmm_smoke] w17r starve bound: 512 refused injects rip=0xffffffff822ac270 vec=14",
            "[vmm_smoke] w4 run done: exits=5090 guest_bytes=1338 unsupported_msrs=0",
            "[vmm_smoke] w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 pending=0 script=0/90",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        // Order: probe skip -> the early committed #PF reflects ->
        // starve bound -> run done -> reset census -> teardown.
        let mut at = 0usize;
        for needle in [
            "probe skipped (w4 payload armed)",
            "w16 inj v=0xe",
            "w17r starve bound:",
            "w4 run done: exits=",
            "w17r done: reqs=",
            "exiting; teardown",
        ] {
            let pos = log[at..]
                .find(needle)
                .unwrap_or_else(|| panic!("needle missing/out of order: {needle}"));
            at += pos + needle.len();
        }
        // Five committed reflects, then the refused storm.
        assert_eq!(
            count_lines(&log, "[vmm_smoke] w16 inj v=0xe"),
            5,
            "the committed-reflect ledger is five lines"
        );
        assert_eq!(
            count_lines(&log, "w17r reset req"),
            0,
            "a reset request fired -- reqs=0 must stay honest"
        );
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("df5d6becf414c2b4fabda2b69f7955d213972225b22bc93fb2dc2b3757afa8cd"),
            "canonical log sha drifted: {hex}"
        );
    }

    // === B. Mechanism surface at merge tip ===

    /// The doors/commit machinery verbatim in merged
    /// `linux_leg.rs`: port consts, the 8042 pulse filter and CF9
    /// nonzero latch both ahead of the PCI config window, the
    /// status-read 0x04 arm, the SHUTDOWN arm's cap gate, the
    /// pending/defer/drop/commit shape, the restage + model
    /// reconstruction + re-author + script re-feed, the e820
    /// reserve in both zpage builds, and the starve bound.
    #[test]
    fn mechanism_verbatim_at_merge_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W17R_KBD_PORT: u16 = 0x64;",
            "const W17R_CF9_PORT: u16 = 0xCF9;",
            "const W17R_MAX_RESETS: u64 = 2;",
            "const W17R_STARVE_BOUND: u64 = 512;",
            "v >= 0xF0 && v & 1 == 0",
            "w17r reset req kbd v=",
            "w17r reset req cf9 v=",
            "w17r reset req triple",
            "w17r_cf9_shadow",
            "if w17r_pending {",
            "w17r_defer += 1;",
            "w17r_commit += 1;",
            "w17r reset commit n=",
            "fn w17_restage_frame(",
            "fn author_vcpu_entry(vcpu_cptr: u64) -> bool {",
            "w17r re-authored: flat-32 entry",
            "w17r_script_off = 0;",
            "fn w17r_reserve_payload(",
            "w17r starve bound: ",
            "w17r done: reqs=",
            "pub fn w17r_payload_armed() -> bool",
            "member_count >= 2",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Both door arms sit ahead of the PCI config-window arm
        // (0xCF9 is inside 0xCF8..0xD00 -- the ordering is the
        // mechanism, not a style).
        let wpos = leg
            .find("(PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)")
            .expect("config window arm");
        for door in ["port == W17R_KBD_PORT", "port == W17R_CF9_PORT"] {
            let dpos = leg.find(door).expect("write arm");
            assert!(dpos < wpos, "{door} no longer precedes the CF8 window");
        }
        // The read arms likewise precede the read-side window arm,
        // and the 8042 status read returns 0x04 (IBF clear) so
        // `kb_wait` exits its poll on the first read.
        let rwin = leg
            .rfind("(PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)")
            .expect("read-side config window arm");
        assert!(rwin > wpos, "window arms must appear twice");
        for door in ["port == W17R_CF9_PORT", "port == W17R_KBD_PORT"] {
            let dpos = leg.rfind(door).expect("read arm");
            assert!(dpos > wpos && dpos < rwin, "{door} read arm misplaced");
        }
        // e820 reserve rides BOTH zpage builds (boot-1 + the
        // commit rebuild) -- the payload spans stay RESERVED
        // across the reset boundary.
        assert_eq!(
            leg.matches("w17r_reserve_payload(").count(),
            3,
            "reserve sites must be the def + boot-1 + commit fills"
        );
        // The W17_SCRIPT feed sits behind the w15 drain and the
        // re-armed RDAI/wire-idle gates -- Re-aim (w21-console-open):
        // the RTE[4]-unmasked term is gone (irq=0 polling port), the
        // feed paces one byte per receiver drain.
        let feed = leg
            .find("queue_staged(&W17_SCRIPT[w17r_script_off..w17r_script_off + 1])")
            .expect("w17 script feed");
        let window = &leg[feed.saturating_sub(1200)..feed + 400];
        for needle in [
            "w15_script_off == W15_SCRIPT.len()",
            "rdai_armed()",
            "wire_pending()",
        ] {
            assert!(window.contains(needle), "w17 feed lost gate {needle}");
        }
        // The probe gate calls the leg's helper and the refused
        // arm follows unconditionally.
        let main = read_anchor(MAIN_RS);
        for needle in [
            "w4_payload_armed",
            "linux_leg::w17r_payload_armed()",
            "vm_inject_interrupt probe skipped (w4 payload armed)",
            "vm_inject_interrupt(vm_cptr, 0x40)",
            "vm_inject_interrupt refused on non-vm",
        ] {
            assert!(main.contains(needle), "main.rs lost {needle}");
        }
        let skip = main
            .find("vm_inject_interrupt probe skipped")
            .expect("skip print");
        let refused = main
            .find("vm_inject_interrupt refused on non-vm")
            .expect("refused probe");
        assert!(skip < refused, "the refused arm must follow the gate");
    }

    /// The wedge mechanism is proven by the lane's own bisect log
    /// (e820 reserve disabled -- the accepted probe alone wedges
    /// the boot): accepted 0x40 commit -> the universal
    /// copy_bootdata #PF exits at physmap+0x7000 -> every reflect
    /// refused `interrupt inject slot occupied`.
    #[test]
    fn wedge_bisect_verbatim() {
        let log = read_anchor(BISECT_LOG);
        let mut at = 0usize;
        for needle in [
            "[vmm_smoke] vm_inject_interrupt accepted vector=0x40",
            "w15 efer sce armed exits=22",
            "[vmm_smoke] w4 exception vector=0xe rip=0xffffffff834e374f",
            "qual=0xffff888000007000",
            "interrupt inject slot occupied",
            "[vmm_smoke] w16 ref v=0xe",
        ] {
            let pos = log[at..]
                .find(needle)
                .unwrap_or_else(|| panic!("bisect needle missing/out of order: {needle}"));
            at += pos + needle.len();
        }
        // The refusal storm is dense -- dozens of refused reflects
        // at the wedged rip, none committed.
        assert!(
            log.matches("interrupt inject slot occupied").count() >= 30,
            "the wedge storm must be verbatim"
        );
        assert_eq!(
            count_lines(&log, "w16 inj v=0xe"),
            0,
            "no reflect commits on the wedged run"
        );
    }

    /// The demote machinery is live at merge tip -- the wedge's
    /// precondition is closed kernel-side (the substance of
    /// F-W17CR-REV-3): an exception-class commit demotes a parked
    /// ext-int head/pending latch to the tail instead of starving.
    #[test]
    fn demote_fix_live_at_merge_tip() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub fn inject_pending_demotable(&self, vector: u8) -> bool",
            "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)",
            "pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool",
            "if vector >= 32 {",
            "matches!(vcpu.staged_inject, Some(v) if v >= 32)",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let space = read_anchor(SPACE_RS);
        for needle in ["pending_demotable", "inject_demotable"] {
            assert!(
                space.contains(needle),
                "space.rs door pre-pass missing {needle}"
            );
        }
    }

    /// Review bookkeeping: TRACK-U END row, sorted MODS/ROWS
    /// admits, END decl, sidecar, gitignore negation for the
    /// evidence dir.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-clean-reboot-rev |"),
            "TRACK-U review row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w17_clean_reboot\"",
            "\"| w17-clean-reboot-rev |\"",
            "pub mod r_rev_w17_clean_reboot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR_REV);
        for needle in ["rev-w17-clean-reboot", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w17-clean-reboot/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W17CR-REV-1",
            "F-W17CR-REV-2",
            "F-W17CR-REV-3",
            "df5d6bec",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w17_clean_reboot;"));
        assert!(successor_admits("| w17-clean-reboot-rev |"));
    }

    // === B2. Expected-red defect pins (assert the CORRECT state) ===

    /// F-W17CR-REV-1 (m): the defer arm is a one-entry delay on
    /// the leg-local `w15_inj_in_flight` flag -- cleared on every
    /// counted exit's RIP read (:4995), blind to the kernel-side
    /// `staged_inject`/`staged_inject_tail`/`pending_vector`
    /// latches the commit never touches. A vector parked
    /// kernel-side survives the commit into the re-authored boot
    /// (the block comment's "the door drains on a counted exit"
    /// and the pin comment's "belongs to the vCPU state the commit
    /// replaces" both misstate it). Correct state: the commit
    /// gates on a real occupancy read (a probe inject whose
    /// refusal proves the slot busy, or a door-exposed occupancy
    /// flag) or the block names the parked-survivor case.
    #[test]
    fn defect_m_w17cr_rev1_defer_is_one_exit_not_drain() {
        let leg = read_anchor(LEG_RS);
        let pos = leg.find("if w17r_pending {").expect("commit block");
        let window = &leg[pos..(pos + 8000).min(leg.len())];
        let occupancy_aware = [
            "vm_inject_interrupt(",
            "inject_occupied",
            "InjectOccupied",
            "staged_inject",
            "pending_vector",
            "parked",
            "occup",
        ]
        .iter()
        .any(|t| window.contains(t));
        assert!(
            occupancy_aware,
            "F-W17CR-REV-1: the commit still keys on the leg-local \
             `w15_inj_in_flight` flag alone -- a one-entry defer that \
             cannot see a kernel-side parked vector (staged_inject / \
             staged_inject_tail / pending_vector), which survives the \
             re-author into the fresh boot; gate the commit on a real \
             occupancy read or name the parked-survivor case"
        );
    }

    /// F-W17CR-REV-2 (m): the `| w17-clean-reboot |` TRACK-U row
    /// quotes stale figures -- `:12146` (real :12147), "four
    /// accepted" reflects (real: five), `:39722` (real :39694),
    /// `exits=5095` (real `exits=5090`); the lane's own sidecar
    /// carries every correct value. Correct state: the row reads
    /// the committed log's figures.
    #[test]
    fn defect_m_w17cr_rev2_tracker_row_stale_figures() {
        let tracker = read_anchor(TRACKER);
        let pos = tracker
            .find("| w17-clean-reboot |")
            .expect("w17-clean-reboot row");
        let row = &tracker[pos..(pos + 8000).min(tracker.len())];
        let corrected = row.contains(":12147")
            && row.contains(":39694")
            && row.contains("exits=5090")
            && !row.contains(":12146")
            && !row.contains(":39722")
            && !row.contains("exits=5095")
            && !row.contains("four accepted");
        assert!(
            corrected,
            "F-W17CR-REV-2: the TRACK-U row still cites the stale \
             figures (:12146 / four accepted / :39722 / exits=5095) \
             -- the committed log reads :12147 / five / :39694 / \
             exits=5090"
        );
    }

    /// F-W17CR-REV-3 (n): the probe-skip gate is dead protection
    /// at merged truth -- `inject_demotable` /
    /// `inject_pending_demotable` (794f28019, ancestor of the
    /// merge tip, NOT of lane base 32c9bcca8) admit the #PF
    /// reflect over the parked 0x40, so the wedge cannot recur;
    /// meanwhile the gate drops the contract probe's accepted
    /// arm on the densest inject profile and its comment still
    /// claims a "guaranteed livelock". Correct state: the
    /// accepted arm returns on linux-carrier, or the gate's
    /// comment names the demote machinery that makes it
    /// defensive rather than load-bearing.
    #[test]
    fn defect_n_w17cr_rev3_probe_gate_dead_protection() {
        let main = read_anchor(MAIN_RS);
        if !main.contains("w4_payload_armed") {
            return; // accepted arm restored -- the defect is fixed.
        }
        let pos = main.find("w4_payload_armed").expect("gate");
        let window = &main[pos.saturating_sub(1600)..(pos + 1600).min(main.len())];
        let rescoped = ["demot", "inject_demotable", "starvation", "redundant"]
            .iter()
            .any(|t| window.contains(t));
        assert!(
            rescoped,
            "F-W17CR-REV-3: the probe-skip gate still claims the wedge \
             is live (`a guaranteed livelock`) though the demote \
             machinery merged -- restore the accepted arm on \
             linux-carrier or rescope the gate as defensive"
        );
    }
}
