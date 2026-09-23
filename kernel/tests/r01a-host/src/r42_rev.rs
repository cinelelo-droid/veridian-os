//! Phase 42-rev (p42/rev): the phase exit-gate review's own structural
//! pins — the P39/P40/P41-R8 report shape at `docs/audits/`, the six
//! verbatim axes each carried to a verdict, the `--verify` re-run's sha
//! set recorded against the committed manifest, the pending-signoff
//! marker still unpromoted (no unearned R0.14 close-out claim), ledger
//! completeness 42-plan..42-rev with this lane's row at END, and the
//! sidecar's field set. Structural `read_anchor` pins only — the review
//! lane lands zero functional surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const PLAN: &str = "PLAN-PHASE42.md";
    const REPORT: &str = "docs/audits/REVIEW-INTERNAL-PHASE42-2026-09-23.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-rev.cmd.txt";
    const ROADMAP: &str = "docs/ring0/RING0_ROADMAP.md";

    fn ledger() -> String {
        read_anchor(PLAN)
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing")
            .to_string()
    }

    /// The review report exists under docs/audits/ and carries the field
    /// shape the R8 convention requires: axes table, findings at
    /// severity, the verify re-run verbatim, the coverage count, the
    /// reproduction ledger, and the verdict line.
    #[test]
    fn report_present_with_field_shape() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Per-axis verdicts",
            "## Findings",
            "## The `--verify` re-run verbatim",
            "## Coverage",
            "## Reproduction ledger",
            "Verdict: SOUND",
            "0 critical / 0 major / 2 minor / 2 notes",
        ] {
            assert!(r.contains(needle), "report missing `{needle}`");
        }
    }

    /// All six verbatim axes appear in the axes table, each closed to a
    /// verdict — an axis left open is a review defect.
    #[test]
    fn axes_table_covers_the_six_axes() {
        let r = read_anchor(REPORT);
        for needle in [
            "(i) gate-audit re-derived",
            "(ii) `tools/release.sh --verify`",
            "(iii) boundary lists fidelity",
            "(iv) roadmap exit tested literally",
            "(v) evasion hunt",
            "(vi) reproduction pass",
        ] {
            assert!(r.contains(needle), "axes table missing `{needle}`");
        }
        // No axis may carry an unresolved verdict.
        assert!(!r.contains("| open |"), "an axis is still open");
    }

    /// The verify re-run's evidence is recorded in the report: the
    /// artefact count, the byte-identical verdict, and the wall-clock —
    /// and its artefact sha set matches the committed manifest copy the
    /// sidecar embeds verbatim (the re-run reproduced the input-pinned
    /// set, never a summary).
    #[test]
    fn verify_rerun_sha_set_matches_committed_manifest() {
        let r = read_anchor(REPORT);
        for needle in [
            "25/25",
            "byte-identical",
            "wall-clock",
            "R42REV_VERIFY_RC=0",
            "[VERIFY] PASS — manifest reproduced byte-identical on the pinned inputs (25 artefacts)",
        ] {
            assert!(r.contains(needle), "verify record missing `{needle}`");
        }
        let s = read_anchor(SIDECAR);
        // The sidecar embeds this lane's re-run manifest verbatim — the
        // artefact sha set the second build reproduced byte-identical.
        for needle in [
            "# VeridianOS MANIFEST.sha256",
            "esp/EFI/BOOT/BOOTX64.EFI",
            "esp/EFI/veridian/kernel.bin",
            "esp/EFI/veridian/init.elf",
            "esp/EFI/veridian/initramfs.tar",
            "disks/d1.img",
            "linux-guest/bzImage",
            "linux-guest/initramfs.cpio",
            "vmm_smoke.elf",
            "source_commit=681237db",
            "089ab768af7b3b16b396b57782abc11c2ec0c7f7098fa53058cef6194a8807e0  esp/EFI/veridian/initramfs.tar",
            "1935e6a9a35ec3caf628c187a62b5c1ca8109033a830e88d4b21d30f37366313  esp/EFI/veridian/kernel.bin",
            "6f325f921436b0af1d28a19e67d6fae25c99bf0fedad21ef1c20a0dbe7230aac  vmm_smoke.elf",
        ] {
            assert!(s.contains(needle), "sidecar manifest missing `{needle}`");
        }
        // The re-run's artefact sha set is complete in the sidecar.
        let sha_lines = s
            .lines()
            .filter(|l| {
                let t = l.trim();
                t.len() > 66
                    && t.as_bytes()[64] == b' '
                    && t.as_bytes()[65] == b' '
                    && t[..64].chars().all(|c| c.is_ascii_hexdigit())
            })
            .count();
        assert!(sha_lines >= 25, "sidecar carries {sha_lines} sha lines, want >=25");
    }

    /// The pending-signoff marker still stands unpromoted in the
    /// roadmap body — the review produces the taggable state; it never
    /// declares the tag itself.
    #[test]
    fn pending_signoff_marker_unpromoted() {
        let rm = read_anchor(ROADMAP);
        assert!(
            rm.contains("<!-- pending-signoff"),
            "roadmap lost the pending-signoff marker"
        );
        assert!(
            rm.contains("Never a closed claim unearned"),
            "marker lost its unearned-claim bound"
        );
        // No unearned R0.14 close-out claim may appear anywhere in the
        // doc body outside the marker's own "never" wording.
        for line in rm.lines() {
            if line.contains("R0.14") {
                assert!(
                    !line.contains("CLOSED") || line.contains("never") || line.contains("pending"),
                    "unearned R0.14 close-out claim: {line}"
                );
            }
        }
    }

    /// Ledger completeness: every phase row landed in order and the
    /// review row appended at END — nothing may follow `42-rev`.
    #[test]
    fn ledger_complete_and_rev_row_last() {
        let l = ledger();
        for row in [
            "| 42-plan |", "| 42.1 |", "| 42.2 |", "| 42.3 |",
            "| 42.4 |", "| 42.5 |", "| 42.6 |", "| 42-rev |",
        ] {
            assert!(l.contains(row), "ledger missing row {row}");
        }
        let after = l
            .split("| 42-rev |")
            .nth(1)
            .expect("ledger missing the 42-rev row");
        for row_id in after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            panic!("a ledger row follows 42-rev: {row_id}");
        }
    }

    /// The 42-rev ledger row records the verdict verbatim in the
    /// `SOUND|REVISE` column position and names the findings count.
    #[test]
    fn rev_row_records_verdict_verbatim() {
        let l = ledger();
        let row = l
            .lines()
            .find(|l| l.starts_with("| 42-rev |"))
            .expect("42-rev row missing");
        for needle in ["SOUND", "F-42rev", "phase42 42-rev:"] {
            assert!(row.contains(needle), "42-rev row missing `{needle}`");
        }
    }

    /// Every finding id the report files also appears in the ledger
    /// row's record — no finding may be dropped between report and
    /// ledger.
    #[test]
    fn findings_ids_consistent_report_to_ledger() {
        let r = read_anchor(REPORT);
        let l = ledger();
        for id in ["F-42rev-1", "F-42rev-2", "F-42rev-3", "F-42rev-4"] {
            assert!(r.contains(id), "report missing {id}");
            assert!(l.contains(id), "ledger row missing {id}");
        }
    }

    /// The sidecar carries the lane's field set — lane, base, the six
    /// axes' disposition, the verify record, suite and freeze gates,
    /// and the verdict.
    #[test]
    fn sidecar_field_set() {
        let s = read_anchor(SIDECAR);
        for needle in [
            "lane=42-rev",
            "base=hoplite/parion-f1e092d0@681237db",
            "axis(i)=",
            "axis(ii)=",
            "axis(iii)=",
            "axis(iv)=",
            "axis(v)=",
            "axis(vi)=",
            "suite=",
            "freeze=",
            "verdict=SOUND",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
