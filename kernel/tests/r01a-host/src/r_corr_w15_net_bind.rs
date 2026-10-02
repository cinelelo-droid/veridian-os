//! CORRECTIVE leg -- lane `corr-w15-net-bind` closing all four
//! findings of the hostile review `rev-w15-net-bind` (verdict
//! REVISE -- 0c/0M/2m/2n, `docs/reviews/REVIEW_W15_NET_BIND.md`).
//! Branched off the review head `45ce35383` and fast-forwarded to
//! the `wave1/integration` tip `f252f4e15` (the rev head was
//! already merged at the tip).
//!
//!   * F-W15NB-REV-1 (m): the committed transcript prints DECIMAL
//!     offsets (`print_u64` is base-10): `off=10` is cfg byte 0x0A
//!     (the class-code word, v=0x200 = net/eth) and `off=14` is
//!     0x0E (the header-type byte) -- an ID-only probe that
//!     stopped before BAR space. The ADR now quotes the decimal
//!     offsets verbatim and names the real registers; the lane
//!     doc's `(BAR0 u16)` annotation and the hex-rewritten
//!     `off=0x10`/`off=0x14` forms are gone from the ADR, lane
//!     doc, impl sidecar, impl pins, and the impl TRACK-U row.
//!   * F-W15NB-REV-2 (m): bound (i) re-scoped to what the
//!     committed log proves -- `PCI: Using host bridge windows
//!     from ACPI` records windows CONSUMED, then the guest
//!     dead-parked mid-initcall at `Serial: 8250` before ANY cfg
//!     write on ANY function; `cfc_wr=0` is explained by the
//!     pre-write-phase park and host-bridge window usability is
//!     untested. The unusable-window mechanism is gone from the
//!     ADR, lane doc, and impl sidecar.
//!   * F-W15NB-REV-3 (n): the test count re-derived -- the impl
//!     pin file carries ten `#[test]` fns; "Nine tests"/"9 tests"
//!     corrected to ten on the lane doc, impl sidecar, and impl
//!     TRACK-U row.
//!   * F-W15NB-REV-4 (n): the sidecar's EXPECTED-RED LOC figure
//!     re-derived -- `git diff --numstat` on linux_leg.rs vs
//!     branch base gives +422/-28, now quoted; "+~330" gone.
//!
//! `defect_*_w15nb_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W15_NET_BIND_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w15-net-bind.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const KLOG: &str = "kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const ADR: &str = "docs/adr/W15_NET_BIND.md";
    const LANE_DOC: &str = "docs/tracku/W15_NET_BIND.md";
    const CORR_DOC: &str = "docs/tracku/W15_NET_BIND_CORR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-net-bind.cmd.txt";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_net_bind.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_net_bind.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_NET_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-net-bind.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_net_bind.rs";

    /// The impl lane's TRACK-U row, sliced out so sweeps hit only
    /// this row (sibling rows legitimately carry their own counts).
    fn impl_tracku_row() -> String {
        let ledger = read_anchor(TRACKER);
        let start = ledger.find("| w15-net-bind |").expect("impl row");
        let tail = &ledger[start..];
        let end = tail.find("\n| ").unwrap_or(tail.len());
        tail[..end].to_string()
    }

    // === F-W15NB-REV-1 (m): decimal offsets + real registers ===

    /// The printer is base-10, so the transcript's offsets are
    /// decimal cfg bytes: `print_u64`'s `n /= 10` loop in
    /// vmm_smoke/src/main.rs proves `off=10` = 0x0A (class-code)
    /// and `off=14` = 0x0E (header-type). The committed log carries
    /// the decimal lines verbatim. Every mislabel is gone and the
    /// docs name the real registers + the ID-only probe shape.
    #[test]
    fn corr_rev1_cfg_offsets_verbatim() {
        let main = read_anchor(MAIN_RS);
        let f = main.find("fn print_u64").expect("decimal printer");
        let body = &main[f..f + 400.min(main.len() - f)];
        assert!(
            body.contains("n /= 10") && body.contains("n % 10"),
            "print_u64 is base-10 -- transcript offsets are decimal"
        );
        let log = read_anchor(KLOG);
        for needle in [
            "[vmm_smoke] w15 cfg rd off=10 n=2 v=0x200",
            "[vmm_smoke] w15 cfg rd off=14 n=1 v=0x0",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        for (path, s) in [
            (ADR, read_anchor(ADR)),
            (LANE_DOC, read_anchor(LANE_DOC)),
            (SIDECAR_IMPL, read_anchor(SIDECAR_IMPL)),
            (IMPL_PINS, read_anchor(IMPL_PINS)),
        ] {
            for bad in ["off=0x10", "off=0x14", "BAR0 u16"] {
                assert!(
                    !s.contains(bad),
                    "{path} still carries the misidentified offset {bad}"
                );
            }
        }
        let row = impl_tracku_row();
        assert!(
            !row.contains("off=0x10") && !row.contains("off=0x14"),
            "impl TRACK-U row carries the hex-rewritten offsets"
        );
        // The corrected surfaces name the real registers.
        for (path, s) in [(ADR, read_anchor(ADR)), (LANE_DOC, read_anchor(LANE_DOC))] {
            for good in ["off=10 n=2 v=0x200", "off=14 n=1 v=0x0", "0x0A", "0x0E"] {
                assert!(s.contains(good), "{path} missing {good}");
            }
        }
        let adr = read_anchor(ADR);
        for good in ["class-code", "header-type", "ID-only"] {
            assert!(adr.contains(good), "ADR missing {good}");
        }
    }

    // === F-W15NB-REV-2 (m): the bound re-scoped to the park ===

    /// The committed log itself re-derives the scoping: windows
    /// were consumed (`PCI: Using host bridge windows from ACPI` +
    /// the E820 fallback), then the guest's last line is the
    /// mid-initcall `Serial: 8250` park with zero cfg writes on ANY
    /// function (the ledger closes `cfc_wr=0`, zero `w15 cfg wr`
    /// prints). The unusable-window mechanism is absent; the docs
    /// state the park explains cfc_wr=0 and window usability is
    /// untested.
    #[test]
    fn corr_rev2_acpi_window_scoped() {
        let log = read_anchor(KLOG);
        let acpi = log
            .find("PCI: Using host bridge windows from ACPI")
            .expect("windows consumed line");
        assert!(
            log.contains("PCI: Using E820 reservations for host bridge windows"),
            "E820 fallback line"
        );
        let park = log
            .find("Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled")
            .expect("mid-initcall park");
        let done = log.find("cfc_wr=0").expect("cfg ledger");
        assert!(
            acpi < park && park < done,
            "windows consumed, then park, then the zero-write ledger"
        );
        assert_eq!(
            log.matches("[vmm_smoke] w15 cfg wr ").count(),
            0,
            "zero cfg writes on the net slot"
        );
        for (path, s) in [
            (ADR, read_anchor(ADR)),
            (LANE_DOC, read_anchor(LANE_DOC)),
            (SIDECAR_IMPL, read_anchor(SIDECAR_IMPL)),
        ] {
            for bad in [
                "no usable MMIO window",
                "publishes no usable",
                "no usable ACPI host-bridge",
            ] {
                assert!(
                    !s.contains(bad),
                    "{path} still asserts the unusable-window mechanism"
                );
            }
            assert!(
                s.contains("windows consumed"),
                "{path} does not record windows consumed"
            );
            assert!(
                s.contains("untested"),
                "{path} does not scope window usability as untested"
            );
        }
    }

    // === F-W15NB-REV-3 (n): the test count re-derived ===

    /// The impl pin file really carries ten `#[test]` fns; the
    /// stale nine-count is gone from the lane doc, impl sidecar,
    /// and impl TRACK-U row, and ten is quoted on all three.
    #[test]
    fn corr_rev3_test_count_rederived() {
        let pins = read_anchor(IMPL_PINS);
        assert_eq!(
            pins.matches("#[test]").count(),
            10,
            "the impl pin file carries ten tests"
        );
        let lane = read_anchor(LANE_DOC);
        let sidecar = read_anchor(SIDECAR_IMPL);
        let row = impl_tracku_row();
        for (name, s) in [
            ("lane doc", &lane),
            ("impl sidecar", &sidecar),
            ("impl TRACK-U row", &row),
        ] {
            for bad in ["Nine tests", "9 tests"] {
                assert!(
                    !s.contains(bad),
                    "{name} still says `{bad}` -- the pin file has ten"
                );
            }
        }
        assert!(lane.contains("Ten tests"), "lane doc missing Ten tests");
        assert!(sidecar.contains("10 tests"), "sidecar missing 10 tests");
        assert!(row.contains("10 tests"), "impl row missing 10 tests");
    }

    // === F-W15NB-REV-4 (n): the LOC figure re-derived ===

    /// The impl sidecar's EXPECTED-RED note quotes the live
    /// `git diff --numstat` figure for linux_leg.rs vs branch base
    /// (+422/-28), not the stale "+~330".
    #[test]
    fn corr_rev4_loc_figure_rederived() {
        let sidecar = read_anchor(SIDECAR_IMPL);
        assert!(
            !sidecar.contains("+~330"),
            "stale LOC figure `+~330` still present"
        );
        let root = repo_root();
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--numstat",
                "892c9e006..904c2ec15",
                "--",
                "vmm_smoke/src/linux_leg.rs",
            ])
            .output()
            .expect("git numstat runs");
        assert!(out.status.success(), "numstat resolves");
        let line = String::from_utf8_lossy(&out.stdout);
        let mut fields = line.split_whitespace();
        let ins = fields.next().expect("insertions");
        let del = fields.next().expect("deletions");
        assert!(
            sidecar.contains(&format!("+{ins}")) && sidecar.contains(&format!("-{del}")),
            "sidecar must quote the live +{ins}/-{del} figure"
        );
    }

    // === defect pins verbatim ===

    /// The review file's four defect pins assert the correct state
    /// and flip green only through this lane's fixes -- the pin
    /// names exist verbatim, zero edits; the review doc's findings
    /// stay byte-stable and the corrective addendum marks each
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w15nb_rev1_cfg_offsets_verbatim",
            "defect_m_w15nb_rev2_acpi_window_scoped",
            "defect_n_w15nb_rev3_test_count_rederived",
            "defect_n_w15nb_rev4_loc_figure_rederived",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W15NB-REV-{n}")),
                "missing finding F-W15NB-REV-{n}"
            );
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review doc.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-net-bind |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-net-bind |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_net_bind;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_net_bind;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w15_net_bind\""), "MODS admit");
        assert!(lib.contains("\"| corr-w15-net-bind |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W15NB-REV-{n}")),
                "corr doc missing F-W15NB-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
