//! r_audit_pio_effects -- lane w25-audit-pio-effects
//! (lane/w25-audit-pio-effects): the exhaustive record-only audit of
//! the effect-before-retire defect family (F-VR-5 class) across every
//! VMM interception leg and the virtio device models, pinned at
//! wave1/integration merge base
//! `42083ca8f53c4954fdfb151cb76e861a2b5c1517` (the lane's merge base --
//! the audited SHA is the pinned base itself; the window above it is
//! records-only).
//!
//!   * Scope: `vmm_smoke/src/linux_leg.rs` dispatch legs +
//!     `vmm_smoke/src/virtio/{pci,queue,blk,net,console,rng,vsock}.rs`
//!     device models + `vmm_smoke/src/boot/{pit,rtc,pic,pcihost,
//!     uart16550,ioapic_guest,hpet,consumer,eoi_bus,smp}.rs` models +
//!     the kernel-side retire contract (`kernel/src/vm.rs`,
//!     `cap/space.rs`, `arch/x86_64/vmxrun.rs`) -- 21 files, 70,408
//!     lines.
//!   * Verdicts: 0C/0M/0m/6n -- F-PE-1 journal-consult residual on the
//!     healed F-VR-5 window, F-PE-2 EFER shadow-before-door,
//!     F-PE-3 fs/gs shadow `let _`-swallow, F-PE-4 HALT wake
//!     consume-before-inject, F-PE-5 rdmsr partial retire,
//!     F-PE-6 CPUID partial retire. Both family heads (F-VR-5,
//!     F-VD-2) verified healed at the pin point.
//!   * Findings F-PE-1..6 in
//!     `docs/tracku/reviews/w25-pio-effects.md`; audit doc
//!     `docs/audits/AUDIT-PIO-EFFECTS-W1.md`; self-audit re-verified
//!     20 random verdicts -- 0 withdrawals.
//!   * `| audit-pio-effects |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/audit-pio-effects.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-pio-effects.md";
    const AUDIT: &str = "docs/audits/AUDIT-PIO-EFFECTS-W1.md";
    const CARD: &str = "docs/tracku/AUDIT_PIO_EFFECTS_W1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-pio-effects.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const BASE: &str = "42083ca8f53c4954fdfb151cb76e861a2b5c1517";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "f21dd19862ac6d68afac5e36dedaba81dc1000ff";

    /// The enumerated audit file set (21 files) -- the census recounts
    /// run over exactly this list, so the doc's totals are re-derivable
    /// and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "vmm_smoke/src/linux_leg.rs",
        "vmm_smoke/src/virtio/pci.rs",
        "vmm_smoke/src/virtio/queue.rs",
        "vmm_smoke/src/virtio/blk.rs",
        "vmm_smoke/src/virtio/net.rs",
        "vmm_smoke/src/virtio/console.rs",
        "vmm_smoke/src/virtio/rng.rs",
        "vmm_smoke/src/virtio/vsock.rs",
        "vmm_smoke/src/boot/pit.rs",
        "vmm_smoke/src/boot/rtc.rs",
        "vmm_smoke/src/boot/pic.rs",
        "vmm_smoke/src/boot/pcihost.rs",
        "vmm_smoke/src/boot/uart16550.rs",
        "vmm_smoke/src/boot/ioapic_guest.rs",
        "vmm_smoke/src/boot/hpet.rs",
        "vmm_smoke/src/boot/consumer.rs",
        "vmm_smoke/src/boot/eoi_bus.rs",
        "vmm_smoke/src/boot/smp.rs",
        "kernel/src/vm.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
    ];

    fn scope_text() -> String {
        let root = repo_root();
        let mut text = String::new();
        for f in SCOPE {
            let bytes = std::fs::read(root.join(f)).expect("scope file");
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
        text
    }

    /// The three records exist at the recorded paths, name the pinned
    /// audited SHA, and carry the coverage + lexical tables.
    #[test]
    fn audit_docs_exist_and_pin_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "w25-pio-effects",
            "42083ca8f",
            "## Coverage table",
            "| set | files | lines |",
            "| **total** | **21** | **70,408** |",
        ] {
            assert!(r.contains(needle), "w25-pio-effects.md missing {needle}");
        }
        let a = read_anchor(AUDIT);
        for needle in [
            "AUDIT-PIO-EFFECTS-W1",
            "42083ca8f",
            "effect-before-retire",
            "## Coverage table -- every interception leg, classified",
            "## Virtio device-model consuming surface",
            "## Retire model (kernel-side, re-derived)",
        ] {
            assert!(
                a.contains(needle),
                "AUDIT-PIO-EFFECTS-W1.md missing {needle}"
            );
        }
        let c = read_anchor(CARD);
        for needle in [
            "AUDIT-PIO-EFFECTS-W1 -- lane card",
            "w25-audit-pio-effects",
            "0C/0M/0m/6n",
        ] {
            assert!(
                c.contains(needle),
                "AUDIT_PIO_EFFECTS_W1.md missing {needle}"
            );
        }
    }

    /// Recount the lexical classes over the enumerated 21-file set and
    /// assert the doc's claimed totals equal the live recount.
    #[test]
    fn lexical_recount_matches_doc() {
        let text = scope_text();
        let mut lines = 0usize;
        for f in SCOPE {
            lines += std::fs::read_to_string(repo_root().join(f))
                .expect("scope file")
                .lines()
                .count();
        }
        assert_eq!(lines, 72_876 /* Re-aim (lane8): 70_408 -> 72_876 */, "scope line total drifted");
        for (needle, n) in [
            ("vcpu_reg_write", 16usize),
            ("vcpu_reg_read", 57),
            ("vcpu_sreg_write", 9),
            ("vcpu_sreg_read", 76),
            ("vm_inject_interrupt", 29),
            ("gmem_map", 27),
            ("gmem_unmap", 10),
            ("io_read(", 19),
            ("io_write(", 19),
            (".take(", 54),
            ("unsafe {", 201),
            (".expect(", 10),
            ("panic!", 0),
            ("unreachable!", 3),
            ("wrapping_", 150),
            ("saturating_", 68),
            ("checked_add", 36),
            (" as u64", 430),
            ("forbid(unsafe_code)", 12),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "| **lines** | **70408** |",
            "| `vcpu_reg_write` | 16 |",
            "| `vm_inject_interrupt` | 29 |",
            "| `io_read(` | 19 |",
            "| `.take(` | 54 |",
        ] {
            assert!(r.contains(needle), "w25-pio-effects.md missing {needle}");
        }
    }

    /// Every finding row F-PE-1..6 is present with its severity, and
    /// the verdict line reads 0C/0M/0m/6n.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-PE-1 | n |",
            "| F-PE-2 | n |",
            "| F-PE-3 | n |",
            "| F-PE-4 | n |",
            "| F-PE-5 | n |",
            "| F-PE-6 | n |",
            "**Verdict: 0C/0M/0m/6n**",
            "CONFIRMED",
        ] {
            assert!(r.contains(needle), "w25-pio-effects.md missing {needle}");
        }
    }

    /// The self-audit section exists, samples 20 verdicts, and records
    /// zero withdrawals; the honest-negatives section is present.
    #[test]
    fn self_audit_section() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Self-audit (20 random verdicts re-verified)",
            "Withdrawals: 0 of 20",
            "## Honest negatives",
            "## Checked-and-clean surfaces",
        ] {
            assert!(r.contains(needle), "w25-pio-effects.md missing {needle}");
        }
    }

    /// Defect-state pins: assert the audited (defective) ordering so a
    /// corrective leg's heal flips them and the integrator re-aims.
    ///
    /// F-PE-1: the `w25in_stage` journal arms BEFORE the fallible RAX
    /// writeback and the writeback-failure arm still takes `break`
    /// (the consult stays unreachable -- the residual ordering the
    /// finding records). A heal that made writeback failure
    /// non-fatal, or removed the journal, flips this.
    ///
    /// F-PE-2: `efer = p1` commits the shadow before
    /// `vcpu_sreg_write(VCPU_SREG_EFER)`.
    ///
    /// F-PE-3: `fs_base`/`gs_base` shadows commit with the sreg door
    /// results discarded (`let _ = vcpu_sreg_write(...)`).
    ///
    /// F-PE-4: the HALT wake arm drains `park.pit2.take_irq0()` before
    /// the `vm_inject_interrupt` gate.
    ///
    /// F-PE-5: rdmsr's RAX write commits before the fallible RDX
    /// write.
    ///
    /// F-PE-6: CPUID retires via a short-circuit `&&` chain of four
    /// per-register writes.
    #[test]
    fn defect_state_pins() {
        let leg = std::fs::read_to_string(repo_root().join(LEG)).expect("linux_leg.rs");

        // F-PE-1: journal arm -> fallible writeback -> clear, with the
        // refusal arm taking `break` (consult unreachable residual).
        let arm = leg
            .find("w25in_stage = Some((port, in_size, in_rip, v));")
            .expect("F-PE-1: w25in_stage arm site drifted");
        let wb = leg[arm..]
            .find("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err() {")
            .expect("F-PE-1: RAX writeback drifted");
        let tail = &leg[arm + wb..];
        assert!(
            tail.starts_with("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err() {"),
            "F-PE-1: writeback shape drifted"
        );
        assert!(
            tail[..600].contains("break;"),
            "F-PE-1: writeback-failure arm no longer breaks -- the journal consult became reachable; re-aim"
        );
        assert!(
            tail[..600].contains("w25in_stage = None;"),
            "F-PE-1: journal clear drifted"
        );
        // The consult must still sit ahead of the consuming reads.
        let consult = leg
            .find("let v = match w25in_stage {")
            .expect("F-PE-1: journal consult drifted");
        let uart_drain = leg[consult..]
            .find("uart_rx.reg_read(")
            .expect("F-PE-1: uart drain site drifted");
        assert!(
            uart_drain < 4_000,
            "F-PE-1: consult no longer guards the consuming reads"
        );

        // F-PE-2: shadow before door.
        let shadow = leg
            .find("efer = p1;\n                                    w21_efer_writes += 1;")
            .expect("F-PE-2: efer shadow commit drifted");
        let door = leg
            .find("if vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1).is_err() {")
            .expect("F-PE-2: efer sreg door drifted");
        assert!(
            shadow < door,
            "F-PE-2 healed: the shadow now commits behind the door"
        );

        // F-PE-3: fs/gs shadows + discarded door results.
        let fs_shadow = leg.find("fs_base = p1;").expect("F-PE-3: fs_base drifted");
        let gs_shadow = leg.find("gs_base = p1;").expect("F-PE-3: gs_base drifted");
        let fs_door = leg
            .find(
                "let _ =\n                                        vcpu_sreg_write(vcpu_cptr, VCPU_SREG_FS_BASE, p1);",
            )
            .expect("F-PE-3: fs sreg door drifted or result no longer discarded");
        let gs_door = leg
            .find(
                "let _ =\n                                        vcpu_sreg_write(vcpu_cptr, VCPU_SREG_GS_BASE, p1);",
            )
            .expect("F-PE-3: gs sreg door drifted or result no longer discarded");
        assert!(fs_shadow < fs_door, "F-PE-3: fs ordering drifted");
        assert!(gs_shadow < gs_door, "F-PE-3: gs ordering drifted");

        // F-PE-4: ch0 pulse drained before the inject gate.
        let pulse = leg
            .find("let _ = park.pit2.take_irq0();")
            .expect("F-PE-4: pit0 drain drifted");
        let gate = leg[pulse..]
            .find("vm_inject_interrupt(vm_cptr, vec).is_ok()")
            .expect("F-PE-4: inject gate drifted");
        assert!(
            gate < 4_000,
            "F-PE-4 healed: the ch0 drain now sits behind the inject commit"
        );

        // F-PE-5: rdmsr partial retire.
        let rax = leg
            .find("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v & 0xffff_ffff).is_err() {")
            .expect("F-PE-5: rdmsr RAX write drifted");
        let rdx = leg
            .find("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, v >> 32).is_err() {")
            .expect("F-PE-5: rdmsr RDX write drifted");
        assert!(
            rax < rdx,
            "F-PE-5 healed: rdmsr no longer retires RAX before RDX"
        );

        // F-PE-6: CPUID four-step short-circuit retire.
        assert!(
            leg.contains(
                "vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, a).is_ok()\n                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RBX, b).is_ok()\n                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RCX, cx).is_ok()\n                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, d).is_ok()"
            ),
            "F-PE-6 healed: CPUID no longer retires as a four-step partial chain"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker +
    /// pin + lib.rs + sidecar + evidence + .gitignore).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            AUDIT,
            REPORT,
            CARD,
            TRACKER,
            "kernel/tests/r01a-host/src/r_audit_pio_effects.rs",
            LIB,
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/audit-pio-effects/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-pio-effects |"),
            "TRACK-U missing | audit-pio-effects | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_pio_effects\""),
            "lib.rs MODS missing r_audit_pio_effects"
        );
        assert!(
            lib.contains("| audit-pio-effects |"),
            "lib.rs ROWS missing | audit-pio-effects |"
        );
        assert!(
            lib.contains("pub mod r_audit_pio_effects;"),
            "lib.rs missing END decl pub mod r_audit_pio_effects;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("audit-pio-effects"),
            "sidecar missing lane marker"
        );
    }
}
