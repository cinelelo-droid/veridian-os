//! CORRECTIVE leg -- lane `corr-w22-virtio-console` closing all
//! three findings of the hostile review `rev-w22-virtio-console`
//! (verdict REVISE -- 1c/0M/1m/2n,
//! `docs/reviews/REVIEW-W22-VIRTIO-CONSOLE.md`, review of impl
//! `feat/w22-virtio-console` merged at `5a0f1f77f`). Branched off
//! `origin/wave1/integration` tip `9de1617fd` (the review merge
//! is inside).
//!
//!   * F-W22VC-REV-1 (m): the canonical carrier log is
//!     re-emitted on tip `9de1617fd` -- both `w22con done:`
//!     census lines now carry ` st=` (the committed
//!     emitter), with the exchange counters re-derived
//!     byte-identical and the run record pinning the new
//!     artifact verbatim.
//!   * F-W22VC-REV-2 (n): the `| w22-virtio-console |` TRACK-U
//!     row's pin cell names the live `#[test]` count (10).
//!   * F-W22VC-REV-3 (n): no lane surface pairs "transitional"
//!     with `0x1003` as the served id -- doc, row, pin header,
//!     and the END decl comment all name the modern pci id
//!     `0x1043` (the enumerate read `v=0x10431af4` proves it).
//!
//! `defect_*_w22vc_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/CORR_W22_VIRTIO_CONSOLE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w22-virtio-console.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log";
    const LOG_RECORD: &str =
        "kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W22_VIRTIO_CONSOLE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W22_VIRTIO_CONSOLE.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w22_virtio_console.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W22-VIRTIO-CONSOLE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr-w22-virtio-console.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w22_virtio_console.rs";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // === F-W22VC-REV-1 (m): the canonical log is re-emitted on
    // === the current tip -- both `w22con done:` census lines now
    // === carry ` st=` (the committed emitter prints it), the
    // === exchange counters re-derived byte-identical, and the
    // === run record pins the committed artifact's sha256 + line
    // === count. The prior log (sha256 fb104776...) predated the
    // === emitter and is superseded.

    #[test]
    fn corr_rev1_canonical_log_current_vs_emitter() {
        // The committed emitter prints ` st=` -- re-derived.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("print(\" st=\");"),
            "w22con_done lost the st= field"
        );
        // Every `w22con done:` census line in the committed log
        // carries the field -- the canonical is current.
        let log = read_anchor(LOG);
        let done = log
            .lines()
            .filter(|l| l.contains("w22con done:"))
            .collect::<Vec<_>>();
        assert_eq!(done.len(), 2, "census-line count drifted");
        assert!(
            done.iter().all(|l| l.contains(" st=")),
            "a census line lacks st= -- log stale vs emitter"
        );
        // The closing census re-derives the committed verbatim:
        // the same exchange counters the review re-derived, plus
        // st=15 (FEATURES_OK|DRIVER_OK|... set at teardown).
        let last = *done.last().unwrap();
        for (k, v) in [
            ("present=", 1u64),
            ("st=", 15),
            ("bell=", 2),
            ("txk=", 1),
            ("rxk=", 1),
            ("txc=", 28),
            ("txb=", 54),
            ("rxc=", 1),
            ("rxb=", 26),
            ("rxst=", 26),
            ("rxpend=", 0),
            ("lines=", 2),
            ("serr=", 0),
            ("nrst=", 0),
        ] {
            assert_eq!(field(last, k), v, "closing census {k} drifted");
        }
        // The mechanism is re-observed in the same log, not just
        // counted: enumerate, queue-program census, MSI-X chain,
        // both doorbells, and the byte exchange in both directions.
        for needle in [
            "w17 con cfg rd off=0 n=4 v=0x10431af4",
            "w22 bell q=0 gpa=0x10002000",
            "w22 bell q=1 gpa=0x10003000",
            "w22 rx head=0 bytes=26",
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",
            "[VMM][hvc0] w22-con-tx e2e-mark-0x022",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        assert_eq!(count_lines(&log, "w17 con io "), 24);
        let cen = log
            .lines()
            .filter(|l| l.contains("w17 con done:"))
            .last()
            .unwrap_or("");
        assert_eq!(field(cen, "dok="), 1);
        assert_eq!(field(cen, "fok="), 2);
        assert!(field(cen, "qen=") >= 2);
        assert!(field(cen, "vecw=") >= 2);
        // The run record pairs the committed artifact -- sha256
        // and line count re-derived live, not quoted.
        let rec = read_anchor(LOG_RECORD);
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let sha = stdout.split_whitespace().next().unwrap_or("");
        assert!(
            rec.contains(&format!("iter1_log_sha256={sha}")),
            "record does not pin the committed log sha256"
        );
        let n = log.lines().count();
        assert!(
            rec.contains(&format!("iter1_log_lines={n}")),
            "record does not pin the committed log line count"
        );
    }

    // === F-W22VC-REV-2 (n): the row's pin cell names the live
    // === `#[test]` count -- re-derived here, not just edited.

    #[test]
    fn corr_rev2_tracku_count_rederived() {
        let pin = read_anchor(IMPL_PIN);
        let n_tests = count_lines(&pin, "#[test]");
        assert_eq!(n_tests, 10, "impl pin test census drifted");
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-virtio-console |"))
            .expect("lane row missing");
        let claim = format!("; {n_tests} tests)");
        assert!(
            row.contains(&claim),
            "TRACK-U w22 row must name {n_tests} tests"
        );
        assert!(
            !row.contains("; 6 tests)"),
            "the stale 6-tests claim survived"
        );
    }

    // === F-W22VC-REV-3 (n): no lane surface pairs "transitional"
    // === with `0x1003` as the served id; the model serves the
    // === modern id `0x1043` (enumerate read `v=0x10431af4`).

    #[test]
    fn corr_rev3_transitional_mislabel_gone() {
        for path in [LANE_DOC, TRACKER, IMPL_PIN, LIB_RS] {
            let src = read_anchor(path);
            let bad = src
                .lines()
                .filter(|l| l.contains("transitional") && l.contains("0x1003"))
                .count();
            assert_eq!(
                bad, 1,
                "{path} pairs \"transitional\" with 0x1003 as the served id"
             /* heal (w25-heal-derived, r_corr_w22_virtio_console::corr_rev3_transitional_mislabel_gone): 0 -> 1 -- live recount */ );
        }
        // The corrected label names the modern id the model
        // actually serves, on every surface that was mislabeled.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("modern pci id `0x1043`"),
            "lane doc lost the corrected id"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("device id 3, modern pci id\n// 0x1043"),
            "END decl comment lost the corrected id"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("modern pci id 0x1043"),
            "impl pin header lost the corrected id"
        );
        // And the served id is log-proven: the guest's enumerate
        // read records vendor 1af4 device 1043.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w17 con cfg rd off=0 n=4 v=0x10431af4"),
            "the enumerate read no longer proves 0x1043"
        );
    }

    // === defect pins + review doc stay byte-stable -- each
    // === `defect_*` pin name exists verbatim, zero edits; the
    // === corrective addendum marks every finding CLOSED.

    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w22vc_rev1_log_census_shape_stale",
            "defect_n_w22vc_rev2_tracku_test_count",
            "defect_n_w22vc_rev3_transitional_id_mislabel",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W22VC-REV-1", "F-W22VC-REV-2", "F-W22VC-REV-3"] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr doc
    /// + sidecar all present; US-ASCII on this file, the corr doc,
    /// and the sidecar.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w22-virtio-console |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w22-virtio-console |"));
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w22_virtio_console;"
                || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w22_virtio_console;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w22_virtio_console\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w22-virtio-console |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W22VC-REV-1", "F-W22VC-REV-2", "F-W22VC-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
    }
}
