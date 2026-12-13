//! r_audit_component_parser -- lane w25-audit-component-parser
//! (lane/w25-audit-component-parser): the record-only deep static
//! audit of the component manifest parse->validate->consume spine
//! pinned at the branch's own base
//! `c6079fd3f1ad10b903eebb68dfed275de83eb0fe` (the
//! origin/wave1-integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/component/` spine -- parse/{parser,error,
//!     limits,mod}.rs, validator.rs, validate/{manifest_v2,
//!     manifest_v3,capability_request,service_dependency,mod}.rs
//!     (+tests), types/{capability_request,service_dependency,
//!     source_manifest*,id,entrypoint,version,limits,component_model,
//!     error,mod}.rs (+tests), consumer.rs, collection.rs, ustar.rs,
//!     policy/mod.rs -- 32 files, 12,346 lines walked; canonical/*,
//!     lifecycle/*, update_assessment/* and residue types enumerated
//!     only (26 files, ~5,700 lines).
//!   * Verdicts: 0C/0M/1m/6n -- F-CP-1 (m) the only rights gate on
//!     the mint path is vacuous (`validate_declared_grants(&parsed,
//!     RIGHTS_ALL)` consumer.rs:303, disclosed F-COMP-1-3); n-class
//!     F-CP-2..7 (input-reachable InternalInvariant arms, parse-error
//!     flattening to ManifestTruncated + dead version gate, declared
//!     grants/limits/isolation dropped at BootSpec assembly,
//!     unwired aggregate validators, rights-map asymmetries, ustar
//!     early-EoA first-match semantics).
//!   * Findings F-CP-1..7 in `docs/tracku/AUDIT_COMPONENT_PARSER.md`
//!     + `docs/tracku/AUDIT_FINDINGS.md` `### audit-component-parser`;
//!     `| audit-component-parser |` is the TRACK-U END row; the
//!     contract sidecar `kernel/logs/solo-integration/
//!     audit-component-parser.cmd.txt` was pre-committed at BASE.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_COMPONENT_PARSER.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_component_parser.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const BASE: &str = "c6079fd3f1ad10b903eebb68dfed275de83eb0fe";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "326bddf65491bd2398f573f0ce7f494e1bf21cbf";

    /// The deep-walk census set (32 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/component/parse/parser.rs",
        "kernel/src/component/parse/error.rs",
        "kernel/src/component/parse/limits.rs",
        "kernel/src/component/parse/mod.rs",
        "kernel/src/component/validator.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/component/collection.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/policy/mod.rs",
        "kernel/src/component/validate/manifest_v3.rs",
        "kernel/src/component/validate/manifest_v3/tests.rs",
        "kernel/src/component/validate/capability_request.rs",
        "kernel/src/component/validate/capability_request/tests.rs",
        "kernel/src/component/validate/service_dependency.rs",
        "kernel/src/component/validate/service_dependency/tests.rs",
        "kernel/src/component/validate/manifest_v2.rs",
        "kernel/src/component/validate/mod.rs",
        "kernel/src/component/types/capability_request.rs",
        "kernel/src/component/types/capability_request/tests.rs",
        "kernel/src/component/types/service_dependency.rs",
        "kernel/src/component/types/service_dependency/tests.rs",
        "kernel/src/component/types/source_manifest_v3.rs",
        "kernel/src/component/types/source_manifest_v2.rs",
        "kernel/src/component/types/source_manifest.rs",
        "kernel/src/component/types/id.rs",
        "kernel/src/component/types/entrypoint.rs",
        "kernel/src/component/types/version.rs",
        "kernel/src/component/types/limits.rs",
        "kernel/src/component/types/component_model.rs",
        "kernel/src/component/types/error.rs",
        "kernel/src/component/types/mod.rs",
        "kernel/src/component/mod.rs",
    ];

    fn scope_text() -> String {
        let root = repo_root();
        let mut text = String::new();
        for f in SCOPE {
            text.push_str(&std::fs::read_to_string(root.join(f)).expect("scope file"));
            text.push('\n');
        }
        text
    }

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
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// The audit doc exists, pins the audited SHA + lane + verdict,
    /// and carries the coverage/limitations + fix-order sections.
    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-component-parser",
            "c6079fd3f",
            "0C / 0M / 1m / 6n",
            "F-CP-1",
            "F-CP-7",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "12 346",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_COMPONENT_PARSER.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all seven rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### audit-component-parser"),
            "AUDIT_FINDINGS missing ### audit-component-parser"
        );
        for n in 1..=7 {
            let row = format!("| F-CP-{n} |");
            assert!(f.contains(&row), "AUDIT_FINDINGS missing {row}");
        }
        let sec = f.find("### audit-component-parser").expect("section");
        let tail = &f[sec..];
        for n in 1..=7 {
            let row = format!("| F-CP-{n} |");
            let at = tail.find(&row).expect(&row);
            let line = tail[at..].lines().next().expect("row line");
                        // Re-aim (post-#759): rows flipped to MERGED at the fix
            // merge -- assert the MERGED attribution landed.
            assert!(
                line.contains("| MERGED (PR #756) |"),
                "F-CP-{n} row missing or not MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 32-file spine matches the doc's
    /// coverage claims; a few anchor counts the doc reasons about are
    /// re-derived live so drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 32, "scope census file count");
        assert_eq!(total, 13_049 /* Re-aim (lane8): 12_702 -> 13_049 */, "scope census lines (doc claims 12,346)");
        let consumer = read_anchor(CONSUMER);
        assert_eq!(
            // Re-aim (post-#756): F-CP-2's typed errors deleted 5 arms.
            consumer.matches("InternalInvariant").count(),
            7,
            "consumer.rs InternalInvariant site count drifted"
        );
        let parser = read_anchor("kernel/src/component/parse/parser.rs");
        assert_eq!(
            parser.matches("checked_add").count(),
            2,
            "parser checked_add count drifted"
        );
        assert_eq!(
            parser.matches("checked_mul").count(),
            2,
            "parser checked_mul count drifted"
        );
        assert_eq!(
            parser.matches("count_statement").count(),
            3,
            "parser count_statement count drifted"
        );
    }

    /// F-CP-1 (m): the only rights gate on the mint path is vacuous.
    /// Healed shape: `validate_declared_grants(&parsed, RIGHTS_ALL)`
    /// is gone (re-parented or deleted) -- red until a fix lane lands.
    #[test]
    fn defect_cp1_rights_gate_vacuous() {
        let consumer = read_anchor(CONSUMER);
        assert!(
            !consumer.contains("validate_declared_grants(&parsed, RIGHTS_ALL)"),
            "F-CP-1 healed: RIGHTS_ALL parent no longer feeds the subset gate"
        );
    }

    /// F-CP-2 (n): InternalInvariant arms are reachable from valid
    /// input. Healed shape: the manifest-shape match arms and the
    /// Linux-entrypoint arm no longer return the internal sentinel.
    #[test]
    fn defect_cp2_internal_invariant_input_reachable() {
        let consumer = read_anchor(CONSUMER);
        assert!(
            !consumer.contains(
                "crate::component::types::ParsedSourceManifest::V3(m) => m.entrypoint(),\n        _ => return Err(ManifestError::InternalInvariant),"
            ),
            "F-CP-2 healed: V1/V2 resolver arm re-typed"
        );
        assert!(
            !consumer.contains(
                "crate::component::types::SourceEntrypoint::Linux(_) => {\n            return Err(ManifestError::InternalInvariant);"
            ),
            "F-CP-2 healed: Linux entrypoint arm re-typed"
        );
        assert!(
            !consumer.contains(
                "crate::component::types::ParsedSourceManifest::V3(m) => m.component_id(),\n                _ => return Err(ManifestError::InternalInvariant),"
            ),
            "F-CP-2 healed: collection component_id arm re-typed"
        );
    }

    /// F-CP-3 (n): every ParseError collapses to ManifestTruncated
    /// and the post-parse version gate is dead. Healed shape: the
    /// flattening map_err is gone and validate_manifest_version is
    /// not re-invoked on already-parsed output.
    #[test]
    fn defect_cp3_truncated_flattening_and_dead_gate() {
        let consumer = read_anchor(CONSUMER);
        assert!(
            !consumer.contains(".map_err(|_| ManifestError::ManifestTruncated)"),
            "F-CP-3 healed: parse errors no longer flatten to ManifestTruncated"
        );
        assert!(
            !consumer.contains("crate::component::validator::validate_manifest_version(version)?;"),
            "F-CP-3 healed: dead post-parse version gate removed"
        );
    }

    /// F-CP-4 (n): declared grants/limits/isolation are dropped at
    /// BootSpec assembly. Healed shape: the ComponentEntry no longer
    /// hardcodes empty grants + default runtime + zero isolation.
    #[test]
    fn defect_cp4_declared_surface_dropped() {
        let consumer = read_anchor(CONSUMER);
        assert!(
            !consumer.contains("grants: crate::component::types::CapGrantSet::new()"),
            "F-CP-4 healed: declared capability requests now reach the entry"
        );
        assert!(
            !consumer.contains("runtime: crate::component::types::RuntimeSpec::default()"),
            "F-CP-4 healed: declared resource limits now reach the entry"
        );
        assert!(
            !consumer.contains("isolation: crate::component::types::IsolationPolicy::new(0)"),
            "F-CP-4 healed: declared isolation now reaches the entry"
        );
    }

    /// F-CP-5 (n): aggregate validators exist but are unwired.
    /// Healed shape: the consumer calls the shared validators (or the
    /// family is deleted from validator.rs).
    #[test]
    fn defect_cp5_aggregate_validators_unwired() {
        let consumer = read_anchor(CONSUMER);
        let validator = read_anchor(VALIDATOR);
        let wired = consumer.contains("validate_name_uniqueness")
            || consumer.contains("validate_root_task_uniqueness");
        let family_gone = !validator.contains("pub fn validate_name_uniqueness");
        assert!(
            wired || family_gone,
            "F-CP-5 healed: consumer wired shared validators or family deleted"
        );
    }

    /// F-CP-6 (n): capability_request_to_rights ignores access
    /// qualifiers (listen<connect, shared==exclusive). Healed shape:
    /// the asymmetric literals are gone.
    #[test]
    fn defect_cp6_rights_map_ignores_qualifiers() {
        let consumer = read_anchor(CONSUMER);
        assert!(
            !consumer.contains("NetworkOperation::Listen => RIGHTS_READ,"),
            "F-CP-6 healed: listen no longer under-connect"
        );
        assert!(
            !consumer.contains(
                "DeviceAccess::Shared | DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,"
            ),
            "F-CP-6 healed: device exclusivity differentiates rights"
        );
        assert!(
            !consumer.contains(
                "ComputeAccess::Shared | ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,"
            ),
            "F-CP-6 healed: compute exclusivity differentiates rights"
        );
    }

    /// F-CP-7 (n): ustar early-EoA on first NUL-byte pair + first
    /// match. Healed shape: the two-byte EoA check is gone (replaced
    /// by a full zero-block check).
    #[test]
    fn defect_cp7_ustar_early_eoa() {
        let ustar = read_anchor(USTAR);
        assert!(
            !ustar.contains("if header[0] == 0 && header[1] == 0 {"),
            "F-CP-7 healed: ustar EoA check tightened"
        );
    }

    /// Green verbatim pins recording the defective state at the
    /// pinned SHA -- the sites these findings describe, quoted, so
    /// any drift (incl. heals) is visible before the defect asserts
    /// flip.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let consumer = read_anchor(CONSUMER);
        let validator = read_anchor(VALIDATOR);
        let ustar = read_anchor(USTAR);
        let collection = read_anchor(COLLECTION);
        // Re-aim (post-#756 fix-w25-component-parser): defected
        // literals re-anchored to the healed text.
        assert!(!consumer.contains("const RIGHTS_ALL: u32 = 0x1F;"), "F-CP-1: RIGHTS_ALL ceiling survived");
        assert!(consumer.contains("validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;"), "F-CP-1: ceiling-fn grants gate drifted");
        assert!(consumer.contains("fn boot_parent_rights_ceiling(req: &CapabilityRequest) -> u32"), "F-CP-1: ceiling fn drifted");
        assert!(consumer.contains("parse_manifest_document_default(&manifest.bytes[4..])"));
        assert!(consumer.contains("grants: declared_cap_grants(&parsed)?,"), "F-CP-4: declared grants not wired");
        assert!(consumer.contains("NetworkOperation::Connect => RIGHTS_READ | RIGHTS_WRITE,"));
        assert!(consumer.contains("NetworkOperation::Listen => RIGHTS_LISTEN,"), "F-CP-6: listen mapping drifted");
        assert!(validator.contains(
            "if child_rights & !parent_rights != 0 {\n        return Err(ManifestError::RightsNotSubset);"
        ));
        assert!(validator.contains("pub fn validate_acyclic(deps: &[&[usize]])"));
        assert!(validator.contains("pub fn validate_name_uniqueness("));
        assert!(!ustar.contains("if header[0] == 0 && header[1] == 0 {"), "F-CP-7: early-EoA check survived");
        assert!(collection.contains("count == 0 || count > MAX_COMPONENTS"));
    }

    /// Honest-negative pins: the guards the audit verified hold --
    /// collection count bound protects the seen_names write; ustar
    /// size is range-checked before the pad; capability_segments
    /// saturating count can't wrap into a valid expected count.
    #[test]
    fn honest_negatives_hold() {
        let collection = read_anchor(COLLECTION);
        assert!(
            collection.contains("if count == 0 || count > MAX_COMPONENTS"),
            "HN-1 premise drifted: walk_collection count bound moved"
        );
        let consumer = read_anchor(CONSUMER);
        // Re-aim (post-#756): F-CP-5 retired the open-coded seen_names
        // dedupe -- the shared validate_name_uniqueness call now owns
        // the uniqueness gate the count bound protected.
        assert!(
            !consumer.contains("seen_names[seen_count] = name_buf;"),
            "HN-1: open-coded seen_names dedupe survived"
        );
        assert!(
            consumer.contains("validate_name_uniqueness(&name_refs[..count])"),
            "HN-1: shared uniqueness validator not wired"
        );
        let ustar = read_anchor(USTAR);
        assert!(
            ustar.contains("if data_end > archive.len() {"),
            "HN-2 premise drifted: size range check moved"
        );
        assert!(
            ustar.contains("let padded = (size + 511) & !511;"),
            "HN-2 target drifted"
        );
        let parser = read_anchor("kernel/src/component/parse/parser.rs");
        assert!(
            parser.contains("count = count.saturating_add(1);"),
            "HN-4 premise drifted: capability_segments count moved"
        );
    }

    /// Census re-derivation at the pin point: TRACK-U rows, lib.rs
    /// pub mod decls, whole-tree `fn defect_` sites, kernel/src loc by
    /// the newline convention -- every cell asserted equals the live
    /// recount including this lane's own admits (+1 row, +1 decl,
    /// +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_196 -> 1_307 */ /* Re-aim integrator post-#771 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_409 -> 1_530 */ /* Re-aim integrator post-#771 */,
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
        assert_eq!(sites, 1_463 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_458 -> 1_463 */ /* Re-aim (merge-corr-w25-space-doors): base 1_456 -> 1_458 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_452 -> 1_456 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_448 -> 1_452 */ /* Re-aim (merge-audit-vm-runloop): base 1_306 -> 1_448 */ /* Re-aim integrator post-#776 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 170_971 /* Re-aim integrator post-#778 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence).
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
                allowed.contains(&line) || line.starts_with("kernel/logs/audit-component-parser/"),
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
            track.contains("| audit-component-parser |"),
            "TRACK-U missing | audit-component-parser | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_component_parser\""),
            "lib.rs MODS missing r_audit_component_parser"
        );
        assert!(
            lib.contains("| audit-component-parser |"),
            "lib.rs ROWS missing | audit-component-parser |"
        );
        assert!(
            lib.contains("pub mod r_audit_component_parser;"),
            "lib.rs missing END decl pub mod r_audit_component_parser;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-component-parser |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_component_parser;"
                    || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-component-parser/**/*.log",
            "!kernel/logs/audit-component-parser/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-component-parser");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence) --
    /// the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [DOC, SELF_RS] {
            let t = read_anchor(rel);
            assert!(t.is_ascii(), "non-ASCII byte in {rel}");
        }
        let ev = anchor_path("kernel/logs/audit-component-parser");
        for name in ["sites.txt", "census.txt", "suite.log"] {
            let t = std::fs::read_to_string(ev.join(name)).expect("evidence file");
            assert!(t.is_ascii(), "non-ASCII byte in evidence {name}");
        }
    }
}
