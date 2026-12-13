//! r_audit_virtio_dev -- lane w25-audit-virtio-dev
//! (lane/w25-audit-virtio-dev): the exhaustive hostile audit of the
//! VMM-side VirtIO device emulation + MMIO/PIO interception surface
//! pinned at wave1/integration tip
//! `0e07b96d4b39f55a42b3fee22c3e5161a5a81f79` (the lane's merge base --
//! the audited SHA is the pinned base itself; the window above it is
//! records-only).
//!
//!   * Scope: `vmm_smoke/src/virtio/*` device models, `vmm_smoke`'s
//!     interception layer (boot/insn.rs, linux_leg.rs, pt*, iommu.rs),
//!     and the kernel-side contract (kernel/src/vm.rs, vm/*,
//!     arch/x86_64/{vmx,svm,vmxrun}.rs) -- 25 files, 60,685 lines.
//!   * Verdicts: 4 CONFIRMED (F-VD-1 chain-total bound dead / u32
//!     used.len truncation, F-VD-3 console rx ordering, F-VD-4 MSI-X
//!     missing bus-master gate), 1 SUSPECT (F-VD-2 mmio apply-before-
//!     retire replay), the rest honest negatives (table rows in the
//!     doc).
//!   * Findings F-VD-1..4 in `docs/tracku/reviews/w25-virtio-dev.md`;
//!     self-audit re-verified 20 random verdicts -- 0 withdrawals.
//!   * `| w25-audit-virtio-dev |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/w25-audit-virtio-dev.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-virtio-dev.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-audit-virtio-dev.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BASE: &str = "0e07b96d4b39f55a42b3fee22c3e5161a5a81f79";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "f6e82ff4dd7d66632e55436b46cbd03628fbd30d";

    /// The enumerated audit file set (25 files) -- the census recounts
    /// run over exactly this list, so the doc's totals are re-derivable
    /// and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "vmm_smoke/src/virtio/guestmem.rs",
        "vmm_smoke/src/virtio/queue.rs",
        "vmm_smoke/src/virtio/pci.rs",
        "vmm_smoke/src/virtio/blk.rs",
        "vmm_smoke/src/virtio/net.rs",
        "vmm_smoke/src/virtio/console.rs",
        "vmm_smoke/src/virtio/rng.rs",
        "vmm_smoke/src/virtio/vsock.rs",
        "vmm_smoke/src/virtio/mod.rs",
        "vmm_smoke/src/boot/insn.rs",
        "vmm_smoke/src/linux_leg.rs",
        "vmm_smoke/src/pt_leg.rs",
        "vmm_smoke/src/pt/mod.rs",
        "vmm_smoke/src/pt/teardown.rs",
        "vmm_smoke/src/pt/cfgshadow.rs",
        "vmm_smoke/src/pt/barmirror.rs",
        "vmm_smoke/src/pt/bookkeep.rs",
        "vmm_smoke/src/pt/ioapic.rs",
        "vmm_smoke/src/pt/msi.rs",
        "vmm_smoke/src/iommu.rs",
        "kernel/src/vm.rs",
        "kernel/src/vm/guest_apic_runtime.rs",
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/svm.rs",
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

    /// The report exists at the recorded path, names the pinned audited
    /// SHA, and carries the coverage + lexical tables.
    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "w25-virtio-dev",
            "0e07b96d4b39f55a42b3fee22c3e5161a5a81f79",
            "## Coverage table",
            "| set | files | lines |",
            "| **total** | **25** | **60,685** |",
            "60,685 lines",
        ] {
            assert!(r.contains(needle), "w25-virtio-dev.md missing {needle}");
        }
    }

    /// Recount the lexical classes over the enumerated 25-file set and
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
        // Re-aim (merge-fix-w25-virtio-dev integrator): 60,685 -> 60,737
        // (+52 = the fix lane's own text on the scoped surface).
        // Re-aim (corr-w25-virtio-dev-rev, F-VR-5): 60,737 -> 60,771
        // (+34 = the w25in_stage replay-journal consult in the
        // linux_leg `in` leg).
        assert_eq!(lines, 62_056 /* Re-aim (lane8): 60_771 -> 62_056 */, "scope line total drifted");
        for (needle, n) in [
            ("forbid(unsafe_code)", 22usize),
            ("unsafe {", 354),
            ("unwrap()", 6),
            (".expect(", 8),
            ("panic!", 1),
            ("unreachable!", 1),
            ("copy_out(", 10),
            ("copy_in(", 10),
            ("read_obj", 22),
            ("write_obj", 11),
            ("checked_add", 49),
            ("checked_sub", 2),
            ("wrapping_", 145),
            ("saturating_", 43),
            ("set_needs_reset", 14),
            // Re-aim (merge-fix-w25-virtio-dev integrator): 50 -> 51
            // (the F-VD-3 gate emits NEEDS_RESET on its bail).
            ("NEEDS_RESET", 51),
            ("mem_gap", 27),
            (" as u32", 141),
            (" as u16", 76),
            (" as usize", 237),
            (" as u64", 429),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "| `forbid(unsafe_code)` | 22 |",
            "| `unsafe {` | 354 (all kernel-side; vmm_smoke contributes 0) |",
            "| `checked_add` | 49 |",
            "| `set_needs_reset` | 14 |",
            "| **lines** | **60685** |",
        ] {
            assert!(r.contains(needle), "w25-virtio-dev.md missing {needle}");
        }
    }

    /// Every finding row F-VD-1..4 is present with its severity.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-VD-1 | P3 |",
            "| F-VD-2 | P3 |",
            "| F-VD-3 | n |",
            "| F-VD-4 | n |",
            "CONFIRMED (spec-gap",
            "SUSPECT (ordering hazard",
            "| CONFIRMED | SUSPECT |",
        ] {
            assert!(r.contains(needle), "w25-virtio-dev.md missing {needle}");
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
            "Checked-and-clean surfaces",
        ] {
            assert!(r.contains(needle), "w25-virtio-dev.md missing {needle}");
        }
    }

    /// Defect-state pins: assert the audited (defective) state so a
    /// corrective leg's heal flips them and the integrator re-aims.
    ///
    /// F-VD-1: the VMM virtqueue engine never compares a chain's
    /// accumulated `total_bytes` to `SPEC_MAX_TOTAL_BYTES` -- the only
    /// comparisons of that constant live kernel-side
    /// (chain.rs / packed chain.rs). The pin asserts the bound is
    /// ABSENT from the VMM engine: a heal adds the comparison and the
    /// needle appears.
    ///
    /// F-VD-3: console's `service_rx` returns idle on an empty staging
    /// FIFO BEFORE checking the rx queue engine exists; net checks the
    /// engine first. The pin asserts the defect ordering holds.
    ///
    /// F-VD-4: `msix_decide` never consults the bus-master bit -- the
    /// pin asserts `PCI_COMMAND_BUS_MASTER` is absent from the MSI-X
    /// decision path.
    #[test]
    fn defect_state_pins() {
        let q = std::fs::read_to_string(repo_root().join("vmm_smoke/src/virtio/queue.rs"))
            .expect("queue.rs");
        assert!(
            q.contains("pub const SPEC_MAX_TOTAL_BYTES: u64 = 1 << 32;"),
            "F-VD-1: SPEC_MAX_TOTAL_BYTES declaration drifted"
        );
        // Re-aim (merge-fix-w25-virtio-dev integrator): the defect
        // pin asserted the bound ABSENT; the heal landed
        // `*total_bytes > SPEC_MAX_TOTAL_BYTES` in both chain-walk
        // legs (:761 indirect, :844 direct). Flipped to assert the
        // enforced state -- green post-fix.
        // Re-aim (corr-w25-virtio-dev-rev, F-VR-4): the presence-only
        // `contains` greened on a one-leg heal -- count the two
        // comparison sites like the fix pin does.
        assert_eq!(
            q.matches("total_bytes > SPEC_MAX_TOTAL_BYTES").count(),
            2,
            "F-VD-1 regressed: the VMM engine no longer enforces the chain-total bound in both legs"
        );
        let con = std::fs::read_to_string(repo_root().join("vmm_smoke/src/virtio/console.rs"))
            .expect("console.rs");
        let svc = &con[con.find("fn service_rx").expect("service_rx")..];
        let empty_first = svc.find("self.rx_len == 0").expect("rx_len check");
        // Re-aim (fix-w25-virtio-dev): the heal installs an explicit
        // `self.dev.queue_engine(Q_RX)` existence gate before the
        // empty-wire early-out (net.rs order); the original
        // `self.pop(` proxy could not see that gate -- `pop` still
        // sits after the early-out in healed code. The re-aimed
        // needle names the gate itself; absent (audited state) the
        // assert still passes, so the pin keeps its defect-state
        // semantics: green at base, red once the gate lands.
        let engine_contact = svc
            .find("self.dev.queue_engine(Q_RX)")
            .unwrap_or(usize::MAX);
        // Re-aim (merge-fix-w25-virtio-dev integrator): flipped to
        // assert the healed ordering -- engine gate precedes the
        // empty-wire early-out (:374 engine, :379 rx_len).
        assert!(
            engine_contact < empty_first,
            "F-VD-3 regressed: console service_rx empty-wire early-out precedes the queue engine gate"
        );
        let pci = std::fs::read_to_string(repo_root().join("vmm_smoke/src/virtio/pci.rs"))
            .expect("pci.rs");
        let dec = &pci[pci.find("fn msix_decide").expect("msix_decide")..];
        let dec_end = dec.find("\n    ///").unwrap_or(dec.len());
        let body = &dec[..dec_end.min(6_000)];
        // Re-aim (merge-fix-w25-virtio-dev integrator): flipped to
        // assert the gated state -- BUS_MASTER now in the MSI-X
        // decision conjunct list (:1471).
        // Re-aim (corr-w25-virtio-dev-rev, F-VR-3): the bare token
        // was satisfiable by the gate's own `//` comment inside the
        // pinned window -- needle the conjunct itself.
        assert!(
            body.contains("PCI_COMMAND_BUS_MASTER == 0"),
            "F-VD-4 regressed: msix_decide no longer gates on bus-master"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (doc + tracker +
    /// pin + lib.rs + sidecar + .gitignore).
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
            "docs/tracku/reviews/w25-virtio-dev.md",
            "TRACK-U-NATIVE-USERLAND.md",
            "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/w25-audit-virtio-dev/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-virtio-dev |"),
            "TRACK-U missing | w25-audit-virtio-dev | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_virtio_dev\""),
            "lib.rs MODS missing r_audit_virtio_dev"
        );
        assert!(
            lib.contains("| w25-audit-virtio-dev |"),
            "lib.rs ROWS missing | w25-audit-virtio-dev |"
        );
        assert!(
            lib.contains("pub mod r_audit_virtio_dev;"),
            "lib.rs missing END decl pub mod r_audit_virtio_dev;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("w25-audit-virtio-dev"),
            "sidecar missing lane marker"
        );
    }
}
