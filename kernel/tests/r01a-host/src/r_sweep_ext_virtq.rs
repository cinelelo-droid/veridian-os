//! r_sweep_ext_virtq -- lane sweep/ext-virtq (sweep/ext-virtq):
//! the merge-sweep at `origin/wave1/integration` tip `0c969804f`
//! re-anchoring the pins the feat/ext-virtq-correctness union made
//! stale. Classification source:
//! `kernel/logs/ext-virtq-correctness/ad493-final-suite-diff.txt`
//! (+ `-diagnostics.log`): 41 newly-red at that merge head -- 11
//! executable old-expectation pins (legacy-IRQ-replay, legacy-
//! MSI-repost, legacy-empty-IRQ, legacy-reset-latch, notify-source
//! -needle, provenance-END) + 30 sibling-scope guards. On this
//! lane's head the 30 scope guards are already green -- the merge
//! itself moved every lane window below merge-base -- and 16 live
//! pins were red: the 11 classified executables plus 5 collateral
//! re-anchored here (the w25-xattr union's armed-limit moves and
//! the ambient END-decl / decl-census drift): r31_1 (x2), r31_2
//! (x2), r_w14_virtio_msix, r_w19_net_traffic, r_w22_virtio_console,
//! r_corr_w12_virtio_net, r_rev_w20_net_traffic, r_w24_post_exec_io,
//! r_corr_w25_seccomp, r_ext_virtq_correctness, r_w25_cap_prctl,
//! r_rev_w25_cap_prctl (x2), r_rev_w25_mount_api. Every re-aim
//! carries `/* Re-aim (sweep-ext-virtq): <cause> */`. Production
//! bytes touched: ZERO (kernel/src, shared/, init/, vmm_smoke,
//! tools all read-only). `defect_*` pins left expected-red by
//! design (corr lanes own them).
//!
//!   * `| sweep-ext-virtq |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/sweep-ext-virtq.cmd.txt` holds
//!     the verbatim gate tails.
//!   * Report: `docs/tracku/SWEEP_EXT_VIRTQ.md`.
//!
//! NB this file stays OUT of the terminator census -- the nested `t`
//! module keeps its test fns at eight-space indent so the file
//! carries no newline-plus-four-indent-fn byte pattern -- and OUT of
//! the central-table users census (no table-accessor strings).

#[cfg(test)]
mod tests {
    mod t {
        use crate::source_pins::{read_anchor, repo_root};
        use std::process::Command;

        const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
        const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
        const SIDECAR: &str = "kernel/logs/solo-integration/sweep-ext-virtq.cmd.txt";
        const DOC: &str = "docs/tracku/SWEEP_EXT_VIRTQ.md";
        const LOADER: &str = "init/src/loader.rs";
        const LEG: &str = "vmm_smoke/src/linux_leg.rs";
        const PCI: &str = "vmm_smoke/src/virtio/pci.rs";

        /// The re-anchored contract surfaces hold at this lane's
        /// head: the decoded `notify_qid` dispatch arms, the
        /// retired `w24_reirq` no-op stub, the device-owned
        /// NEEDS_RESET doorbell gate, and the w25-xattr union's
        /// armed stage_span literal are what the re-aimed pins now
        /// assert -- reproduced here, not assumed.
        #[test]
        fn reanchored_state_holds() {
            let leg = read_anchor(LEG);
            for needle in [
                "if notify_qid == crate::virtio::net::Q_TX {",
                "if notify_qid == crate::virtio::console::Q_TX {",
                "Keep the historical census slot, with no reposts.",
                "fn w24_reirq(",
            ] {
                assert!(leg.contains(needle), "linux_leg missing {needle}");
            }
            let pci = read_anchor(PCI);
            for needle in [
                "if self.needs_reset() {",
                "return Err(VirtioPciError::DeviceNeedsReset);",
                "e.note_irq_eval();",
            ] {
                assert!(pci.contains(needle), "pci.rs missing {needle}");
            }
            let loader = read_anchor(LOADER);
            for needle in ["limit: 4063", "w25-xattr union, FEATURED re-measure"] {
                assert!(loader.contains(needle), "loader missing {needle}");
            }
        }

        /// Lane bookkeeping: own mod at lib.rs END (ours-or-
        /// successor), sorted MODS admit + pair-adjacent ROWS admit
        /// (this lane sweeps ext-virtq-correctness, so its ROWS
        /// member rides directly after that lane's), ledger END
        /// row, sidecar + doc committed.
        #[test]
        fn lane_bookkeeping() {
            let lib = read_anchor(LIB);
            let last_mod = lib
                .lines()
                .rev()
                .find(|l| l.trim_start().starts_with("pub mod "))
                .expect("no pub mod in lib.rs");
            assert!(
                last_mod.trim() == "pub mod r_sweep_ext_virtq;"
                    || crate::successor_admits(last_mod.trim()),
                "r_sweep_ext_virtq must be the lib.rs END decl"
            );
            for needle in ["\"r_sweep_ext_virtq\"", "\"| sweep-ext-virtq |\""] {
                assert!(lib.contains(needle), "lib.rs missing {needle}");
            }
            // Pair-adjacent: this lane's ROWS member rides directly
            // after the union it sweeps.
            let pair = lib.find("\"| ext-virtq-correctness |\"").unwrap();
            let mine = lib.find("\"| sweep-ext-virtq |\"").unwrap();
            let next = lib.find("\"| ext-vmcs-state |\"").unwrap();
            assert!(
                pair < mine && mine < next,
                "sweep ROWS admit not pair-adjacent to ext-virtq-correctness"
            );
            let tr = read_anchor(TRACKER);
            let last = tr.trim_end().lines().last().expect("ledger empty");
            assert!(
                last.starts_with("| sweep-ext-virtq |") || crate::successor_admits(last),
                "sweep-ext-virtq must be the ledger END row"
            );
            let sc = read_anchor(SIDECAR);
            assert!(sc.contains("abi-freeze"), "sidecar missing abi-freeze gate");
            let doc = read_anchor(DOC);
            assert!(
                doc.contains("4063"),
                "sweep doc missing the live armed limit"
            );
        }

        /// `Re-aim (sweep-ext-virtq)` marker census inside lib.rs:
        /// MODS insert + ROWS insert + END-decl block.
        #[test]
        fn reaim_census_lib() {
            let lib = read_anchor(LIB);
            assert_eq!(
                lib.matches("Re-aim (sweep-ext-virtq)").count(),
                3,
                "lib.rs Re-aim (sweep-ext-virtq) marker census drifted"
            );
        }

        /// Zero production bytes: this lane's whole diff vs
        /// merge-base stays inside the declared sweep surfaces.
        #[test]
        fn scope_declared_surfaces() {
            let root = repo_root();
            let base = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["merge-base", "HEAD", "origin/wave1/integration"])
                .output()
                .expect("git merge-base")
                .stdout;
            let base = String::from_utf8(base).unwrap().trim().to_string();
            let names = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["diff", "--name-only", &base, "HEAD"])
                .output()
                .expect("git diff")
                .stdout;
            let names = String::from_utf8(names).unwrap();
            const DECLARED: &[&str] = &[
                "kernel/tests/r01a-host/src/",
                "docs/tracku/SWEEP_EXT_VIRTQ.md",
                "TRACK-U-NATIVE-USERLAND.md",
                ".gitignore",
                "kernel/logs/solo-integration/sweep-ext-virtq.cmd.txt",
                "kernel/logs/sweep-ext-virtq/",
            ];
            for n in names.lines() {
                assert!(
                    DECLARED.iter().any(|d| n.starts_with(d) || n == *d),
                    "sweep lane touched undeclared surface {n}"
                );
            }
            for dir in ["kernel/src", "shared", "init", "vmm_smoke", "tools"] {
                assert!(
                    !names.lines().any(|n| n.starts_with(dir)),
                    "sweep lane touched production surface {dir}"
                );
            }
        }
    }
}
