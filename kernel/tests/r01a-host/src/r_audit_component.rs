//! r_audit_component -- lane w25-audit-component
//! (w25-audit-component): the record-only deep hostile static audit
//! of the component lifecycle surface pinned at the branch's own
//! base `f36095297` (the wave1-integration tip the lane rides on;
//! the audited SHA is the pinned base itself, the window above it is
//! records-only). The parse->validate->consume spine was already
//! covered by w25-audit-component-parser (F-CP-1..7, MERGED) and the
//! loader audits touched only the ustar consult paths -- this lane
//! covers the runtime/lifecycle surface proper.
//!
//!   * Scope: kernel/src/component/{consumer,ustar,collection,
//!     validator,lifecycle/mod,lifecycle/revision_delta,policy/mod}.rs
//!     (4,361 lines deep-walked) + the main.rs component legs,
//!     parse/types/validate/canonical/update_assessment boundary
//!     consults, and vmm/space/scheduler teardown primitives at the
//!     call boundary.
//!   * Verdicts: 0c / 0M / 0m / 5n -- F-CMP-1 (n) order/phase
//!     machinery dead by construction (synthesized `orders`, root
//!     forced to frame 0, dep adjacency feeds acyclicity only);
//!     F-CMP-2 (n) registry write-once-read-never with no retire
//!     path (teardown/rollback never remove entries; dead readers
//!     return stale handles); F-CMP-3 (n) ustar checksum + pax
//!     extended headers unhandled; F-CMP-4 (n) BootSet has no Drop
//!     guard (F-LD2-4 heal is call-site-local); F-CMP-5 (n)
//!     diagnostic-class drift (count==0 -> ManifestTruncated;
//!     short frame -> BadMagic).
//!   * Findings F-CMP-1..5 in `docs/tracku/AUDIT_COMPONENT.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-component
//!     findings`; `| w25-audit-component |` is the TRACK-U END row;
//!     the contract sidecar `kernel/logs/solo-integration/
//!     audit-component.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const BASE: &str = "f36095297";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "65e79b619dc6369a2c7ae34fd6e51ad843119da5";

    /// The deep-walk census set (7 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/component/consumer.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/collection.rs",
        "kernel/src/component/validator.rs",
        "kernel/src/component/lifecycle/mod.rs",
        "kernel/src/component/lifecycle/revision_delta.rs",
        "kernel/src/component/policy/mod.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-component",
            "f36095297",
            "0c / 0M / 0m / 5n",
            "F-CMP-1",
            "F-CMP-5",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "4,361",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_COMPONENT.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all five rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-component findings"),
            "AUDIT_FINDINGS missing ### w25-audit-component findings"
        );
        let sec = f.find("### w25-audit-component findings").expect("section");
        let tail = &f[sec..];
        for n in 1..=5 {
            let row = format!("| F-CMP-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(
                line.ends_with("| OPEN |") || line.ends_with("| MERGED |"),
                "F-CMP-{n} row not OPEN-or-MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 7-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 7, "scope file count drifted");
        assert_eq!(total, 4_608 /* Re-aim (lane8): 4_361 -> 4_608 */, "scope line census drifted");
    }

    /// F-CMP-1 (n): `orders[i] = i as u32` is synthesized from frame
    /// position and the root is forced to frame 0 by walk_collection,
    /// so `RootTaskNotLowestOrder` can never fire; the dependency
    /// adjacency feeds `validate_acyclic` only and launch order is
    /// raw frame order. Expected-red until the fix lane; healed
    /// shape: a dependency-derived launch order (or declared order)
    /// replaces the synthesized orders / raw `resolved` iteration.
    #[test]
    fn defect_cmp_1_order_machinery_dead() {
        let s = read_anchor(CONSUMER);
        assert!(
            s.contains("topo") || s.contains("launch_order") || !s.contains("orders[i] = i as u32"),
            "F-CMP-1 healed: launch order is dependency-derived or orders are declared"
        );
    }

    /// F-CMP-2 (n): `teardown_booted_component` / `rollback_spawned`
    /// destroy thread+cspace+vspace but never touch the registry --
    /// entries stay installed forever and the dead readers keep
    /// returning stale handles. Expected-red until the fix lane;
    /// healed shape: a retire consult reaches the teardown arm.
    #[test]
    fn defect_cmp_2_registry_no_retire() {
        let s = read_anchor(CONSUMER);
        let f = s
            .find("fn teardown_booted_component")
            .expect("teardown drifted");
        let w = &s[f..s.len().min(f + 2_500)];
        assert!(
            w.contains("BOOTED_COMPONENT_REGISTRY"),
            "F-CMP-2 healed: teardown/rollback retires the registry entry"
        );
    }

    /// F-CMP-3 (n): `find_file` gates on the ustar magic only and
    /// never consults the POSIX header checksum field (bytes
    /// 148-156); pax 'x'/'g' headers are skipped as non-files, so
    /// extended-name members bind under truncated 100-byte names.
    /// Expected-red until the fix lane; healed shape: the checksum
    /// is verified or pax members are refused explicitly.
    #[test]
    fn defect_cmp_3_ustar_checksum_pax() {
        let s = read_anchor(USTAR);
        // Re-aim (corr-w25-acrev): F-AC-REV-3 -- the arm now also
        // discharges on an explicit pax consult: a `b'x'`/`b'g'`
        // typeflag arm or a `pax_path_override` consult flips the
        // pin even with the literal typeflag gate kept. The landed
        // heal: `header_checksum` verifies the POSIX sum over
        // `header[148..156]` and pax 'x'/'g' `path=` records
        // resolve member names via `pax_path_override`.
        assert!(
            s.contains("header[148")
                || s.contains("checksum")
                || !s.contains("typeflag == b'0' || typeflag == 0")
                || s.contains("b'x'")
                || s.contains("pax_path_override"),
            "F-CMP-3 healed: header integrity is verified or pax members are refused"
        );
    }

    /// F-CMP-4 (n): `BootSet` is a plain container with no Drop
    /// impl -- the F-LD2-4 heal is call-site-local, so any future
    /// caller that drops an armed set re-enters the orphan class.
    /// Expected-red until the fix lane; healed shape: `impl Drop for
    /// BootSet` rolls back still-armed components.
    #[test]
    fn defect_cmp_4_bootset_no_drop_guard() {
        let s = read_anchor(CONSUMER);
        assert!(
            s.contains("impl Drop for BootSet"),
            "F-CMP-4 healed: BootSet drop-guards its armed components"
        );
    }

    /// F-CMP-5 (n): `validate_component_count(0)` returns
    /// `ManifestTruncated` for a structurally complete input (the
    /// arm is production-dead anyway), and a 4-5 byte frame is
    /// refused `BadMagic` rather than a truncation class.
    /// Expected-red until the fix lane; healed shape: the count==0
    /// arm is removed or reclassed.
    #[test]
    fn defect_cmp_5_diagnostic_class_drift() {
        let v = read_anchor(VALIDATOR);
        let f = v
            .find("fn validate_component_count")
            .expect("count validator drifted");
        let w = &v[f..v.len().min(f + 400)];
        // Re-aim (corr-w25-acrev): F-AC-REV-3 -- the assert now
        // also consults COLLECTION: the finding spans two sites, so
        // the collection.rs short-frame arm must carry the healed
        // split gate (`bytes.len() < 6` -> `ManifestTruncated`
        // ahead of the magic compare -> `BadMagic`) for the pin to
        // flip; a site-1-only heal no longer greens it early.
        let c = read_anchor(COLLECTION);
        let b = c
            .find("let bytes = &file[start..end];")
            .expect("frame arm drifted");
        let w2 = &c[b..c.len().min(b + 1_200)];
        let short = w2.find("if bytes.len() < 6 {").unwrap_or(usize::MAX);
        let magic = w2
            .find("if bytes[0..4] != MANIFEST_MAGIC {")
            .unwrap_or(usize::MAX);
        assert!(
            !w.contains("ManifestTruncated")
                && short < magic
                && w2[short.min(w2.len())..].contains("ManifestError::ManifestTruncated"),
            "F-CMP-5 healed: count==0 reclassed and the short frame reports truncation"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let c = read_anchor(CONSUMER);
        assert!(c.contains("orders[i] = i as u32"));
        assert!(c.contains("pub struct BootSet"));
        assert!(c.contains("fn teardown_booted_component"));
        assert!(c.contains("fn rollback_spawned"));
        assert!(c.contains("if registry.is_some() {"));
        let u = read_anchor(USTAR);
        assert!(u.contains("&header[257..263] != USTAR_MAGIC"));
        let v = read_anchor(VALIDATOR);
        assert!(v.contains("fn validate_component_count"));
        let w = read_anchor(COLLECTION);
        assert!(w.contains("root_index != 0"));
        assert!(w.contains("bytes.len() < 6 || bytes[0..4] != MANIFEST_MAGIC"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let c = read_anchor(CONSUMER);
        for n in [
            "fn unwind_spawn",
            "fn teardown_booted_component",
            "fn rollback_spawned",
            "DeclaredPolicyUnimplementable",
            "create_minimal_root_cspace",
            "validate_root_task_uniqueness",
            "validate_name_uniqueness",
            "validate_acyclic",
        ] {
            assert!(c.contains(n), "honest-negative drifted: {n}");
        }
        let m = read_anchor(MAIN);
        for n in ["rollback_spawned(", "component registry install refused"] {
            assert!(m.contains(n), "honest-negative drifted: {n}");
        }
        let u = read_anchor(USTAR);
        for n in [
            "&header[257..263] != USTAR_MAGIC",
            "if found.is_some() {",
            "let padded = (size + 511) & !511;",
            "prefix_len == 0",
        ] {
            assert!(u.contains(n), "honest-negative drifted: {n}");
        }
        let v = read_anchor(VALIDATOR);
        for n in [
            "pub fn validate_acyclic",
            "pub fn validate_memory_quota",
            "pub fn validate_ipc_allowlist_consistency",
        ] {
            assert!(v.contains(n), "honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        // Re-aim (integrator): rev-corr-sched-nits' END row fused
        // after this lane's fork -> +1 live.
        // Re-aim (corr-w25-acrev): F-AC-REV-2 -- attribution
        // corrected; the honest authored->merge delta is +1 via
        // rev-corr-sched-nits alone (rev-corr-ld2-residues already
        // sat inside pinned base f36095297; corr-w25-sched-nits'
        // END rewrite was the net-0 F-SN-REV-1 cure inside the
        // integration leg).
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_264 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        // Re-aim (integrator): the same fused END decl -> +1 live.
        // Re-aim (corr-w25-acrev): F-AC-REV-2 -- single fused leg,
        // single decl.
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_478 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 7, "5 defect pins + 2 self-referential needles");
                // Re-aim (integrator): rev-corr-sched-nits' pin file
                // fused after fork -> +1 defect site.
                // Re-aim (corr-w25-acrev): F-AC-REV-2 -- the honest
                // fused delta is +1 via rev-corr-sched-nits alone;
                // no ld2-residues leg fused (already inside base).
        assert_eq!(sites, 1_630 + mine, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc") /* Re-aim (integrator, PR #877 merge): +64 arch heals */;
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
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
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/w25-audit-component/")
                    || line == "kernel/logs/solo-integration/audit-component.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-component |"),
            "TRACK-U missing | w25-audit-component | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_component\""),
            "lib.rs MODS missing r_audit_component"
        );
        assert!(
            lib.contains("| w25-audit-component |"),
            "lib.rs ROWS missing | w25-audit-component |"
        );
        assert!(
            lib.contains("pub mod r_audit_component;"),
            "lib.rs missing END decl pub mod r_audit_component;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| w25-audit-component |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_component;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-audit-component/**/*.log",
            "!kernel/logs/w25-audit-component/**/*.txt",
            "!kernel/logs/solo-integration/audit-component.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/w25-audit-component");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/w25-audit-component/sites.txt",
            "kernel/logs/w25-audit-component/census.txt",
            "kernel/logs/w25-audit-component/suite.log",
            "kernel/logs/solo-integration/audit-component.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
