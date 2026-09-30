//! Phase 40.4 (p40/4-ciguard): the amendment-gated CI guard pins
//! (row 40.4, H) — structural `read_anchor` assertions that the
//! guard exists and is armed: the derived manifest exists with the
//! frozen-set membership counts, the diff gate exists executable and
//! CI-wired, and the freeze doc carries its amendment-record section.
//! The pins assert the guard's *shape* — never the manifest's full
//! content (a ratified amendment legitimately rewrites it; the §13
//! record is what makes the rewrite pass the gate).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const EXTRACTOR: &str = "tools/freeze_manifest.py";
    const CHECK_SH: &str = "tools/check-abi-freeze.sh";
    const WORKFLOW: &str = ".github/workflows/abi-freeze.yml";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";

    #[test]
    fn manifest_exists_and_member_count_matches_frozen_set() {
        let manifest = read_anchor(MANIFEST);
        // Re-aim (a-shared-corr): F-SHARED-1-2 armed 72/78/79 —
        // the frozen membership is 80 members over 76 arms (74 +
        // the 67–69 alternation + the 78|79 alternation).
        // Re-aim (exit-status-1): ADR-0013 adjoined row 80 — 81
        // members over 77 arms (74 implemented + SYS_TCB_EXIT_STATUS
        // + the 2 reserved alternations). Re-aim
        // (merge-w2-vcpu-sregs-72): A-30-1 row 72 armed — 75
        // implemented over 78 arms.
        assert!(
            manifest.contains("members = 86") /* Re-aim (w7-sf-dma-unbind): +1 arm member *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER member */, /* Re-aim (w6-sf-dma-program): members 84 -> 85 */
            "manifest must carry the frozen dispatch membership (85 members; Re-aim (w2-sharedframe-d1): +3; Re-aim (w3-sharedframe-dma-bind): net 0 — A-D1-3 armed 79, RESERVED_79 left the alternation)"
        );
        assert!(
            manifest.contains("arms = 84") /* Re-aim (w7-sf-dma-unbind): +1 dispatch arm *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER arm */, /* Re-aim (w6-sf-dma-program): arms 82 -> 83 */
            "manifest must carry the frozen arm count (83 arms: 78 + 3 A-D1-1 sharedframe doors + 1 A-D1-3 dma-bind door + 1 A-D1-8 dma-program door; Re-aim (w6-sf-dma-program))"
        );
        let rows = manifest.lines().filter(|l| l.starts_with("row ")).count();
        assert_eq!(rows, 75, "manifest must enumerate the 75 implemented rows"); // Re-aim (w2-sharedframe-d1): rows 81–83 carry their §3 fields in the A-D1-1 record, not the §3 table (same disposition as row 80 → ADR-0013; Re-aim (w3-sharedframe-dma-bind): row 79 same — A-D1-3)
        let reserved = manifest
            .lines()
            .filter(|l| l.starts_with("reserved "))
            .count();
        assert_eq!(reserved, 3 /* Re-aim (merge-w3-sharedframe-protect): rows 78+79 implemented */, "manifest must enumerate the 4 reserved rows");
        assert!(
            manifest.contains("[amendments") && manifest.contains("[decisions"),
            "manifest must carry the amendment-marker sections"
        );
    }

    #[test]
    fn extractor_exists_and_names_frozen_sources() {
        let extractor = read_anchor(EXTRACTOR);
        for src in [
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/abi.rs",
            "kernel/src/syscall/mod.rs",
            "docs/ring0/ABI-FREEZE-1.0.md",
        ] {
            assert!(
                extractor.contains(src),
                "freeze_manifest.py must derive from {src}"
            );
        }
        let manifest = read_anchor(MANIFEST);
        for src in [
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/abi.rs",
            "kernel/src/syscall/mod.rs",
        ] {
            assert!(
                manifest.contains(src),
                "committed manifest must name {src} as a source"
            );
        }
    }

    #[test]
    fn check_script_exists_executable_and_ci_wired() {
        let script = read_anchor(CHECK_SH);
        assert!(
            script.contains("freeze_manifest.py")
                && script.contains("conformance/abi-freeze-1.0.manifest.txt")
                && script.contains("amendment"),
            "check-abi-freeze.sh must re-derive the manifest and gate on the amendment marker"
        );
        let meta = std::fs::metadata(anchor_path(CHECK_SH)).expect("check script must exist");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(
                meta.permissions().mode() & 0o111 != 0,
                "check-abi-freeze.sh must be executable"
            );
        }
        let workflow = read_anchor(WORKFLOW);
        assert!(
            workflow.contains("tools/check-abi-freeze.sh")
                && workflow.contains("actions/checkout"),
            ".github/workflows/abi-freeze.yml must run the guard in CI"
        );
    }

    #[test]
    fn amendment_record_section_present() {
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("## 13. Amendment record"),
            "freeze doc must carry the §13 amendment-record section (the gate's marker)"
        );
    }
}
