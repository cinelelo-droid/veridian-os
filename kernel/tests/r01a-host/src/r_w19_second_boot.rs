//! Pins for lane `w19-second-boot` -- the guest survives
//! SYS_VM_RESET and boots again. w19-reset-trampoline closed the
//! delivery-fault wedge (SysRq-C panic -> triple fault -> w17r
//! reset door -> SYS_VM_RESET commit -> re-authored flat-32 entry)
//! and left the second boot's `startup_32+0xfd` #GP as the named
//! bound (a commit-domain restage question).
//!
//! ROOT CAUSE -- DIRTY MEMBER + DIRTY RAM, not a VMCS gap. The
//! SYS_VM_RESET contract preserves all guest RAM; silicon's own
//! warm reset re-POSTs it. Two member-resident mutations boot 1
//! left behind wedged boot 2 on the dirty bytes:
//!
//! - `startup_32+0xfd` `ltr` (0f 00 d8, sel 0x20): boot 1's own
//!   LTR marked the in-image TSS descriptor busy; boot 2's
//!   identical `ltr` #GPs on a busy TSS where boot 1's loaded an
//!   available one.
//! - `startup_32+0x264` `retfq` to CS=0x10: the kernel's lgdt
//!   pseudo-descriptor SELF-RELOCATES (`add [rax+2], rax` at
//!   +0x253 -- not idempotent). Boot 2 recomputed
//!   0xAD9070+0xAD9060=0x15B20D0, a garbage gdtr base; the far
//!   return's descriptor fetch landed on member-image bytes
//!   (P=1 sys-type 0xd) and #GP'd.
//!
//! Both are instances of one class: any member-resident byte the
//! guest rewrote persists across the door, and boot 2's early
//! code re-reads them as the file bytes they no longer are. The
//! w17r commit restages the five authored pages only.
//!
//! FIX (vmm_smoke, zero kernel/src + shared bytes), two halves
//! played at commit time before re-entry:
//!
//! 1. RAM re-POST (`w19sb_rambo`): memset the six zero-cover spans
//!    init's own stager cleared (`con::zero_runs(&plan)`) through
//!    the W11_GVA_BASE flat window -- what silicon's re-POST does.
//! 2. Member restore (`w19sb_snap_restore`): a pre-entry snapshot
//!    (`w19sb_snap_store`) copies the member's file-pristine bytes
//!    through the flat window into 5 grant-band 2 MiB frames at
//!    W11_SNAP_VA (the stage band cannot carry a ~10 MiB member in
//!    .bss); at commit the snapshot writes back over member pages
//!    1..  -- page 0 is the unresolvable cptr hole and stays.
//!
//! The `w19sb_ltr_scrub` stays as defense-in-depth: a post-commit
//! #GP whose RAX holds a GDT selector naming a busy-TSS
//! descriptor still clears the busy bit and re-enters without
//! reflecting (the fault site sits in member page 0 --
//! cptr-unresolvable, so no byte-level `ltr` decode is possible;
//! the selector+descriptor signature is the gate). With the
//! member restored it never fires -- the canonical run's
//! `scrubs=0`.
//!
//! EVIDENCE: the tail prints `w19sb done: resets=N stage=<named>
//! exits=N scrubs=N` per leg exit; the canonical carrier run
//! reached stage=userspace twice (resets=2) -- boot 2 and boot 3
//! each printed the guest banner, mounted initramfs, ran init,
//! and took their own SysRq-C panic -> triple -> reset commit.
//! Forensic probes (`w19sb probe rip=`) dump the live
//! rip/rsp/bytes + the linear->physical GDT/stack resolution on
//! each post-commit exception; a monotone stage ledger
//! (`W19SB_STAGE_NAMES`: committed/re-authored/entered/
//! member-text/ltr-scrub/decomp-high/kernel-hi/console/userspace)
//! records how far the rebooted guest climbed.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W19_SECOND_BOOT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-second-boot.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log";

    /// The fix mechanism: the semantic `ltr` signature (RAX
    /// selector operand + live GDTR naming a busy-TSS
    /// descriptor -- member page 0 is cptr-unresolvable so the
    /// fault bytes cannot be decoded), the busy-TSS type gate,
    /// the single-byte busy-bit scrub through the gwrite arm, and
    /// the re-enter-instead-of-reflect arm -- bounded by the
    /// post-commit gate and the scrub counter.
    #[test]
    fn ltr_scrub_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w19sb_ltr_scrub(",
            "let sel = rax & 0xFFFF;",
            "if sel < 8 || sel & 0x7 != 0",
            "let gdtr = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_GDTR_BASE)",
            "let desc_gpa = gdtr.wrapping_add(sel & !0x7);",
            "d[5] & 0x10 != 0 || (d[5] & 0xF) != 0xB && (d[5] & 0xF) != 0x3",
            "let cleared = d[5] & !0x02;",
            "w19sb_gwrite(gmap, desc_gpa + 5, &[cleared])",
            "\"[vmm_smoke] w19sb ltr-scrub sel=\"",
            "w17r_commit != 0 && vec8 == 13 && w19sb_scrubs < 8",
            "w19sb_ltr_scrub(&gmap, vcpu_cptr)",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The member-snapshot restore + RAM re-POST: the flat-window
    /// copy into grant-band frames before first entry, the
    /// pages-1.. write-back + zero-runs wipe at commit, and the
    /// snap-frame allocation.
    #[test]
    fn member_restore_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w19sb_snap_store(",
            "fn w19sb_snap_restore(",
            "fn w19sb_rambo(",
            "con::zero_runs(&plan)",
            "const W11_SNAP_VA: u64 = W11_GVA_BASE + 0x8_0000_0000;",
            // Re-aim (w22-blk-persist): SNAP_FRAMES literal 5 -> 8 --
            // the constant's value legitimately moved for this
            // build's 3540-page member (marker landed by
            // corr-w22-blk-persist closing F-W22BP-REV-4).
            "const W19SB_SNAP_FRAMES: u64 = 8;",
            "\"[vmm_smoke] w19sb member snap=\"",
            "\"[vmm_smoke] w19sb ram wiped=\"",
            "\"[vmm_smoke] w19sb member restored=\"",
            "w19sb_snap_restore(w19sb_snap_n)",
            "w19sb_snap_store(kernel_member, W19SB_SNAP_FRAMES * 512)",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The stage ledger and the census tail: the monotone ordinals,
    /// the per-exit rip-band bumps, the commit baseline sample, and
    /// the `w19sb done` tail the brief requires verbatim.
    #[test]
    fn stage_ledger_and_tail() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W19SB_STAGE_NAMES: [&str; 10]",
            "\"userspace\",",
            "const W19SB_KERNEL_HI: u8 = 7;",
            "let mut w19sb_stage = 0u8;",
            "let mut w19sb_saw_hi = false;",
            "let mut w19sb_gb0 = 0u64;",
            "w19sb_gb0 = guest_bytes;",
            "w19sb_stage = W19SB_MEMBER_TEXT;",
            "w19sb_stage = W19SB_DECOMP_HIGH;",
            "w19sb_stage = W19SB_KERNEL_HI;",
            "w19sb_stage = W19SB_USERSPACE;",
            "w19sb_stage = W19SB_CONSOLE;",
            "\"[vmm_smoke] w19sb done: resets=\"",
            "W19SB_STAGE_NAMES[w19sb_stage as usize]",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The forensic probes: member-head + `ltr`-site bytes before
    /// entry, and the live rip/rsp/fault-bytes + decoded GDTR
    /// descriptor on each bounded post-commit exception.
    #[test]
    fn probe_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w19sb_probe(",
            "\"[vmm_smoke] w19sb staged head=\"",
            "\" ltrsite=\"",
            "\"[vmm_smoke] w19sb probe rip=\"",
            "\" tss@\"",
            "w17r_commit != 0 && w19sb_probe_n < 8",
            "w19sb_probe(&gmap, vcpu_cptr, true)",
            "w19sb_probe(&gmap, vcpu_cptr, false)",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The carrier evidence: the SysRq-C panic -> triple fault ->
    /// reset-commit -> second-boot sequence verbatim twice (two
    /// commits), the snapshot/wipe/restore fix lines, the guest
    /// banner per boot, and the `w19sb done` tail parsed for
    /// resets>=2 and the achieved userspace stage. Regressing the
    /// milestone fails this pin.
    #[test]
    fn carrier_log_records_second_boot() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "sysrq: Trigger a crash",
            "Kernel panic - not syncing: sysrq triggered crash",
            "[vmm_smoke] w19 dlvry v=0xe -> triple",
            "[vmm_smoke] w17r reset req triple",
            "[vmm_smoke] w17r reset commit n=1",
            "[vmm_smoke] w17r reset commit n=2",
            "[vmm_smoke] w17r re-authored: flat-32 entry",
            "[vmm_smoke] w19sb member snap=",
            "[vmm_smoke] w19sb ram wiped=",
            "[vmm_smoke] w19sb member restored=",
            "[guest] [    0.000000] Linux version 6.6.14-0-virt",
            "[guest] [    0.000000] printk: bootconsole [uart0] enabled",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The second boot's own evidence: the banner appears once
        // per boot -- boot 2 AND boot 3 both reached it.
        assert!(
            log.matches("Linux version 6.6.14-0-virt").count() >= 3,
            "second boot never printed the banner"
        );
        let tails: Vec<&str> = log.lines().filter(|l| l.contains("w19sb done")).collect();
        assert!(!tails.is_empty(), "w19sb done tail missing");
        for tail in tails {
            let resets = tail
                .split_whitespace()
                .find_map(|f| f.strip_prefix("resets="))
                .and_then(|f| f.parse::<u64>().ok())
                .unwrap_or(0);
            let stage = tail
                .split_whitespace()
                .find_map(|f| f.strip_prefix("stage="))
                .unwrap_or("none");
            let stage_ord = [
                "none",
                "committed",
                "re-authored",
                "entered",
                "member-text",
                "ltr-scrub",
                "decomp-high",
                "kernel-hi",
                "console",
                "userspace",
            ]
            .iter()
            .position(|s| *s == stage)
            .unwrap_or(0);
            assert!(resets >= 2, "second boot never committed: {tail}");
            assert!(
                stage_ord >= 9,
                "second boot regressed below userspace: {tail}"
            );
        }
    }

    /// Docs carry the root cause (stale busy-TSS descriptor), the
    /// fix (decode -> name -> scrub -> re-enter), and the census
    /// verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x1000fd",
            "ltr",
            "busy",
            "GDTR",
            "w19sb_ltr_scrub",
            "0f 00 d8",
            "SYS_VM_RESET",
            "w19sb done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-second-boot |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w19_second_boot\"",
            "\"| w19-second-boot |\"",
            "pub mod r_w19_second_boot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w19-second-boot", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w19-second-boot/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w19_second_boot.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w19_second_boot;"));
        assert!(successor_admits("| w19-second-boot |"));
    }
}
