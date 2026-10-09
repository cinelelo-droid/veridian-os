//! r_audit_loader -- lane w25-audit-loader
//! (lane/w25-audit-loader): the exhaustive hostile audit of the
//! kernel-side loader / component-spawn surface pinned at
//! wave1/integration tip `a98ea2543d233031a58caedf7c68d1422f0129c7`
//! (the lane's merge base -- the audited SHA is the pinned base
//! itself; the window above it is records-only).
//!
//!   * Scope: `kernel/src/loader/*` (elf.rs, mod.rs, inventory.rs,
//!     inventory_fill.rs) + `kernel/src/component/*` (collection,
//!     consumer, ustar, validator, parse/*, types/*, validate/*,
//!     canonical/*, lifecycle/*, policy, update_assessment/*) --
//!     62 files, 18,981 lines: the untrusted-input-to-capability
//!     path (ELF parsing -> manifest parse/validate -> pinned-hash
//!     resolution -> spawn-time VSpace/CSpace/inventory staging).
//!   * Verdicts: 4 CONFIRMED (F-LD-1 initramfs map-leg usize wrap
//!     + unbounded expect-map over a BootInfo-declared size; F-LD-2
//!     initramfs + inventory R+X windows vs the tree's n-WAVE5-4 NX
//!     convention; F-LD-3 spawn_component initial RSP %16 == 0 vs the
//!     roottask path's -8 ABI fix; F-LD-4 page-granular entry check +
//!     p_flags=0 readable widening), 1 SUSPECT (F-LD-5 expect-panics
//!     inside load_elf on unauthenticated initrd bytes), the rest
//!     honest negatives (table rows in the doc).
//!   * Findings F-LD-1..5 in `docs/tracku/reviews/w25-loader.md`;
//!     self-audit re-checked 10 random verdicts -- 0 downgrades.
//!   * `| w25-audit-loader |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/w25-audit-loader.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-loader.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-audit-loader.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BASE: &str = "a98ea2543d233031a58caedf7c68d1422f0129c7";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "b53d4eee283feb04d9cf4d99e05c08cacdfcf1bf";

    /// The enumerated audit file set (62 files) -- the census recounts
    /// run over exactly this list, so the doc's totals are re-derivable
    /// and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/component/canonical/binary.rs",
        "kernel/src/component/canonical/binary_v2.rs",
        "kernel/src/component/canonical/binary_v3.rs",
        "kernel/src/component/canonical/fingerprint.rs",
        "kernel/src/component/canonical/fingerprint_v2.rs",
        "kernel/src/component/canonical/fingerprint_v3.rs",
        "kernel/src/component/canonical/mod.rs",
        "kernel/src/component/canonical/tests.rs",
        "kernel/src/component/canonical/v2.rs",
        "kernel/src/component/canonical/v2_writer.rs",
        "kernel/src/component/canonical/v3.rs",
        "kernel/src/component/canonical/v3_writer.rs",
        "kernel/src/component/collection.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/component/lifecycle/mod.rs",
        "kernel/src/component/lifecycle/revision_delta.rs",
        "kernel/src/component/mod.rs",
        "kernel/src/component/parse/error.rs",
        "kernel/src/component/parse/limits.rs",
        "kernel/src/component/parse/mod.rs",
        "kernel/src/component/parse/parser.rs",
        "kernel/src/component/policy/mod.rs",
        "kernel/src/component/types/architecture.rs",
        "kernel/src/component/types/backend.rs",
        "kernel/src/component/types/capability.rs",
        "kernel/src/component/types/capability_request.rs",
        "kernel/src/component/types/capability_request/tests.rs",
        "kernel/src/component/types/component_model.rs",
        "kernel/src/component/types/dependency.rs",
        "kernel/src/component/types/display_name.rs",
        "kernel/src/component/types/entrypoint.rs",
        "kernel/src/component/types/error.rs",
        "kernel/src/component/types/id.rs",
        "kernel/src/component/types/limits.rs",
        "kernel/src/component/types/mod.rs",
        "kernel/src/component/types/service_dependency.rs",
        "kernel/src/component/types/service_dependency/tests.rs",
        "kernel/src/component/types/source_manifest.rs",
        "kernel/src/component/types/source_manifest_v2.rs",
        "kernel/src/component/types/source_manifest_v2/tests.rs",
        "kernel/src/component/types/source_manifest_v3.rs",
        "kernel/src/component/types/source_manifest_v3/tests.rs",
        "kernel/src/component/types/version.rs",
        "kernel/src/component/update_assessment/assessment.rs",
        "kernel/src/component/update_assessment/binary_v1.rs",
        "kernel/src/component/update_assessment/fingerprint_v1.rs",
        "kernel/src/component/update_assessment/mod.rs",
        "kernel/src/component/update_assessment/writer_v1.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/validate/capability_request.rs",
        "kernel/src/component/validate/capability_request/tests.rs",
        "kernel/src/component/validate/manifest_v2.rs",
        "kernel/src/component/validate/manifest_v3.rs",
        "kernel/src/component/validate/manifest_v3/tests.rs",
        "kernel/src/component/validate/mod.rs",
        "kernel/src/component/validate/service_dependency.rs",
        "kernel/src/component/validate/service_dependency/tests.rs",
        "kernel/src/component/validator.rs",
        "kernel/src/loader/elf.rs",
        "kernel/src/loader/inventory.rs",
        "kernel/src/loader/inventory_fill.rs",
        "kernel/src/loader/mod.rs",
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
            "w25-loader",
            "a98ea2543d233031a58caedf7c68d1422f0129c7",
            "## Scope",
            "| set | files | lines |",
            "| **total** | **62** | **18981** |",
            "18981",
            "## Lexical totals",
        ] {
            assert!(r.contains(needle), "w25-loader.md missing {needle}");
        }
    }

    /// Re-aim (w25-stack-map-retention): the report names BASE's audited
    /// snapshot. Preserve every count assertion against those exact bytes;
    /// later production fixes must not rewrite a historical audit census.
    #[test]
    fn lexical_recount_matches_doc() {
        let root = repo_root();
        let mut text = String::new();
        let mut lines = 0usize;
        for f in SCOPE {
            let output = Command::new("git")
                .current_dir(&root)
                .args(["show", &format!("{BASE}:{f}")])
                .output()
                .expect("audited snapshot");
            assert!(output.status.success(), "missing {BASE}:{f}");
            let source = String::from_utf8(output.stdout).expect("audited UTF-8");
            lines += source.lines().count();
            text.push_str(&source);
            text.push('\n');
        }
        assert_eq!(lines, 18_981, "scope line total drifted");
        for (needle, n) in [
            ("unsafe {", 10usize),
            ("unwrap()", 281),
            (".expect(", 37),
            ("panic!", 40),
            ("unreachable!", 2),
            ("checked_add", 38),
            ("checked_sub", 2),
            ("checked_mul", 9),
            ("wrapping_", 2),
            ("saturating_", 53),
            (" as u64", 25),
            (" as u32", 50),
            (" as u16", 111),
            (" as usize", 247),
            (" as u8", 24),
            ("copy_nonoverlapping", 2),
            ("read_unaligned", 3),
            ("copy_from_slice", 30),
            ("map_page", 10),
            ("let _ =", 10),
            ("Sha256", 15),
            ("NO_EXECUTE", 8),
            ("verify_hash_match", 6),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "`unsafe {` 10",
            "`checked_add` 38",
            "`saturating_` 53",
            "` as usize`",
            "18981",
        ] {
            assert!(r.contains(needle), "w25-loader.md missing {needle}");
        }
    }

    /// Every finding row F-LD-1..5 is present with its severity.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-LD-1 | low (n, P3) |",
            "| F-LD-2 | low (n, P3) |",
            "| F-LD-3 | low (n, P4) |",
            "| F-LD-4 | low (n, P4) |",
            "| F-LD-5 | low (n, SUSPECT) |",
            "CONFIRMED (record-only",
            "SUSPECT (record-only)",
            "| id | severity | claim | evidence | verdict |",
        ] {
            assert!(r.contains(needle), "w25-loader.md missing {needle}");
        }
    }

    /// The self-audit section exists, samples 10 verdicts, and records
    /// zero downgrades; the honest-negatives table is present.
    #[test]
    fn self_audit_section() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Self-audit",
            "10 verdicts",
            "0 downgrades",
            "## Checked-and-clean surfaces (honest negatives",
        ] {
            assert!(r.contains(needle), "w25-loader.md missing {needle}");
        }
    }

    /// Defect-state pins: assert the audited (defective) state so a
    /// corrective leg's heal flips them and the integrator re-aims.
    ///
    /// F-LD-1: `spawn_user_process` computes initramfs page count via
    /// the wrapping `(size + PAGE_SIZE - 1) / PAGE_SIZE` form on the
    /// BootInfo-declared `initramfs_size` and then maps under
    /// `.expect("Failed to map initramfs page")` -- the pin asserts
    /// both the unchecked formula and the panic-on-error map leg.
    ///
    /// F-LD-2: `tar_flags = PageFlags::PRESENT | PageFlags::USER` and
    /// the inventory publish map `PageFlags::PRESENT | PageFlags::USER`
    /// both omit NO_EXECUTE (the telemetry map in the same function
    /// carries it) -- the pin asserts the two non-NX expressions.
    ///
    /// F-LD-3: `spawn_component` passes `STACK_TOP,` verbatim into
    /// `create_user_thread` while `spawn_user_process` passes
    /// `stack_top.0 - 8` -- the pin asserts the verbatim arm and the
    /// -8 roottask arm simultaneously.
    ///
    /// F-LD-4: `e_entry` is validated only as `e_entry >= p.vaddr_page
    /// && e_entry < p.vaddr_page + PAGE_SIZE` (page-granular, no exec
    /// flag check), and `segment_page_flags` maps `p_flags = 0` to a
    /// readable page -- the pin asserts both sites.
    ///
    /// F-LD-5: the three `.expect` panic sites inside `load_elf`
    /// (remap / frame alloc / map) -- the pin asserts all three
    /// strings.
    #[test]
    fn defect_state_pins() {
        let loader_mod =
            std::fs::read_to_string(repo_root().join("kernel/src/loader/mod.rs")).expect("mod.rs");
        assert!(
            loader_mod.contains(
                "let pages = (size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize;"
            ),
            "F-LD-1 healed: initramfs page count no longer uses the wrapping add -- re-aim this pin"
        );
        assert!(
            loader_mod.contains(".expect(\"Failed to map initramfs page\")"),
            "F-LD-1: initramfs map panic site drifted"
        );
        assert!(
            loader_mod.contains("let tar_flags = PageFlags::PRESENT | PageFlags::USER;"),
            "F-LD-2 healed: initramfs map gained NO_EXECUTE -- re-aim this pin"
        );
        let inventory = std::fs::read_to_string(repo_root().join("kernel/src/loader/inventory.rs"))
            .expect("inventory.rs");
        assert!(
            inventory.contains("PageFlags::PRESENT | PageFlags::USER,"),
            "F-LD-2 healed: inventory publish map gained NO_EXECUTE -- re-aim this pin"
        );
        let consumer =
            std::fs::read_to_string(repo_root().join("kernel/src/component/consumer.rs"))
                .expect("consumer.rs");
        let spawn = &consumer[consumer
            .find("fn spawn_component")
            .expect("spawn_component")..];
        let cut = spawn
            .find("crate::sched::scheduler::create_user_thread(")
            .expect("create_user_thread call");
        let call = &spawn[cut..cut + 400];
        assert!(
            call.contains("STACK_TOP,") && !call.contains("STACK_TOP - 8"),
            "F-LD-3 healed: spawn_component initial RSP now carries the -8 ABI fix -- re-aim this pin"
        );
        assert!(
            loader_mod.contains("stack_top.0 - 8"),
            "F-LD-3 reference arm drifted: roottask -8 ABI fix moved"
        );
        let elf =
            std::fs::read_to_string(repo_root().join("kernel/src/loader/elf.rs")).expect("elf.rs");
        assert!(
            elf.contains("header.e_entry >= p.vaddr_page")
                && elf.contains("header.e_entry < p.vaddr_page.saturating_add(PAGE_SIZE as u64)"),
            "F-LD-4 healed: entry check is no longer page-granular -- re-aim this pin"
        );
        let spf = &elf[elf
            .find("fn segment_page_flags")
            .expect("segment_page_flags")..];
        let spf_end = spf.find("fn merge_page_flags").expect("merge_page_flags");
        let spf = &spf[..spf_end];
        assert!(
            spf.contains("PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED"),
            "F-LD-4: p_flags=0 widening base drifted"
        );
        for site in [
            ".expect(\"Failed to remap ELF segment page\")",
            ".expect(\"Failed to allocate physical frame for ELF segment\")",
            ".expect(\"Failed to map ELF segment page\")",
        ] {
            assert!(
                elf.contains(site),
                "F-LD-5 healed: load_elf panic site `{site}` gone -- re-aim this pin"
            );
        }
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
            "docs/tracku/reviews/w25-loader.md",
            "TRACK-U-NATIVE-USERLAND.md",
            "kernel/tests/r01a-host/src/r_audit_loader.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/w25-audit-loader/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-loader |"),
            "TRACK-U missing | w25-audit-loader | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_loader\""),
            "lib.rs MODS missing r_audit_loader"
        );
        assert!(
            lib.contains("| w25-audit-loader |"),
            "lib.rs ROWS missing | w25-audit-loader |"
        );
        assert!(
            lib.contains("pub mod r_audit_loader;"),
            "lib.rs missing END decl pub mod r_audit_loader;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("w25-audit-loader"),
            "sidecar missing lane marker"
        );
    }
}
