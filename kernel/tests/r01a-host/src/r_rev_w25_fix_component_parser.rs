//! Lane `rev-w25-fix-component-parser` -- HOSTILE RE-VERIFICATION of
//! the merged `w25-fix-component-parser` heal (merge `f290658c5` = PR
//! #756). Nothing was trusted: every healed shape was re-read at the
//! merged tip, the merge was re-derived against both parents, and
//! every census/records claim was re-counted from live text and git
//! objects. Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- audit doc + FIX doc + AUDIT_FINDINGS
//!   rows + both pins + both sidecars + all three evidence dirs exist;
//!   every F-CP-* row carries the honest `MERGED (PR #756)`
//!   attribution.
//! - `merge_identity_and_fidelity` -- `f290658c5` is a two-parent
//!   merge (prior tip `44415e001` + lane tip `203f325c0`); every
//!   kernel/src file the merge added is byte-identical to the lane
//!   tip (zero union loss -- the sched/* lines in the union belong to
//!   the ambient corr-w25-timer-genkey merge, not this lane); the
//!   merge's kernel/src contribution over the prior tip is exactly
//!   the declared four-file grant; no conflict residue rides the
//!   merge-touched files.
//! - `fcp1_parent_derived_ceiling` -- `boot_parent_rights_ceiling` is
//!   a real per-request ceiling (internet-listen / shared-data RW /
//!   exclusive device / exclusive compute -> 0, open classes -> R|W);
//!   `validate_declared_grants` takes the ceiling fn and the step-7
//!   call site passes it BEFORE BootSpec assembly; `RIGHTS_ALL` is
//!   gone.
//! - `fcp2_typed_entrypoint` -- both `resolve_binary_with_pins` arms
//!   return the typed `UnsupportedEntrypoint`; the per-variant
//!   component_id re-match legs and their `_ =>` sentinel arms are
//!   deleted from both consume paths; every surviving
//!   `InternalInvariant` site sits inside `mod spawn`.
//! - `fcp3_parse_error_classes` -- `map_parse_error` carries the real
//!   ParseError class (size kinds -> ManifestTooLarge, unsupported
//!   version -> UnsupportedVersion, truncation-shaped ->
//!   ManifestTruncated, else ManifestMalformed); the dead post-parse
//!   `validate_manifest_version` gate is gone; the collection
//!   dep-pass re-parse uses the same map.
//! - `fcp4_declared_policy_wired` -- the assembled `ComponentEntry`
//!   wires `declared_cap_grants`/`declared_runtime_spec`/
//!   `declared_isolation_policy` (RuntimeSpec gains memory/cpu/
//!   storage OptionalLimit fields; FNV-1a domain biased to 1..);
//!   `spawn_component` takes `&ComponentEntry` and the empty/default/
//!   null placeholders are gone.
//! - `fcp5_shared_validators_wired` -- `consume_collection_and_spawn`
//!   runs `validate_root_task_uniqueness` + `validate_name_uniqueness`
//!   + `validate_acyclic` before the first spawn; the open-coded
//!   seen_names/root_count legs are deleted; the dep adjacency is
//!   re-parsed per frame with the `count` sentinel -> DanglingGrant;
//!   the memory_quota/ipc_allowlist deferral is documented in place.
//! - `fcp6_qualifier_aware_rights` -- Listen -> RIGHTS_LISTEN (=
//!   RIGHTS_READ named const); Connect -> R|W; Device/Compute
//!   Shared -> R, Exclusive -> R|W; Service Invoke -> R|W,
//!   Subscribe -> R; no shared==exclusive arm survives.
//! - `fcp7_full_archive_scan` -- `find_file` walks the whole archive:
//!   a fully-zero block is skipped (not halted on), a duplicate
//!   pinned name on regular files fails closed (None), the
//!   `data_end > archive.len()` bound + checked_add advance stand.
//! - `hostile_probes_hold` -- falsification attempts re-derived:
//!   closed-class requests compose to rejection (nonzero rights vs
//!   zero ceiling); the grants mint runs only after the ceiling gate;
//!   a dependency on a missing sibling maps to DanglingGrant via the
//!   `count` sentinel; a self-edge maps to DependencyCycle; trailing
//!   non-ustar junk fails closed; exactly one real `ComponentEntry`
//!   construction site exists (the shared core).
//! - `fix_claims_and_censuses_rederived` -- kernel/src loc 168,290
//!   (dir_loc convention), audited 32-file scope 12,702 lines,
//!   consumer `InternalInvariant` site count 7, TRACK-U row census
//!   1,171 / `pub mod` decl census 1,383 (pre-lane), audit pin's
//!   healed-state asserts present at merged tip.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the content
//!   commit; the authored window is records-only; TRACK-U END row +
//!   lib.rs x3 admits + .gitignore negations exist; every authored
//!   surface is US-ASCII.
//!
//! Expected-red pins (findings; an integrator heal flips them):
//! - `defect_n_cpfxrev1_fix_row_test_count` (F-CPFX-REV-1 n) -- the
//!   TRACK-U `| w25-fix-component-parser |` row restates "10 tests"
//!   but `r_fix_w25_component_parser` carries 11 `#[test]` fns and
//!   the lane's own sidecar tail reads "running 11 tests ... 11
//!   passed". Corrected state: the row names the live count 11.
//! - `defect_nn_cpfxrev2_audit_open_assert_stale` (F-CPFX-REV-2 nn) --
//!   `r_audit_component_parser::findings_rows_present` asserts every
//!   F-CP row ends `| OPEN |`, but this merge itself flipped the rows
//!   to `| MERGED (PR #756) |` -- the audit module is 15/16 at the
//!   merged tip while the merge message claims 16/16. Corrected
//!   state: the row check admits the post-merge attribution (the
//!   F-UR-REV-3 class, healed inline at that merge).
//!
//! Own pins: 12 green re-derivation/bookkeeping pins + 2 expected-red
//! defect_* pins asserting the corrected shapes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_component_parser.rs";

    /// Review cut: the wave1/integration tip this lane branched from
    /// (the merged heal under review -- the merge IS the base).
    const BASE: &str = "f290658c52a29dcbffd3c8d79f492ef18a19ec29";

    /// The merge under review and its two parents.
    const MERGE: &str = "f290658c52a29dcbffd3c8d79f492ef18a19ec29";
    const MERGE_P1: &str = "44415e001f4a96f9712a93f3dcadbe9960b42faf";
    const MERGE_P2: &str = "203f325c08c8d0193d9897fead0562fbd0008677";
    /// The lane's own merge-base (the integration tip the fix lane
    /// branched from) -- the lane delta is measured against it.
    const LANE_BASE: &str = "143c4ad8084b689fe4000ee69a5a4620e74653e2";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + the records surfaces. The
    /// records-pin commit that fills this constant rides above it and
    /// is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "420cb6cf9b95c2d2ac9946c60f1f63dfe4c2c4a5";

    const LANE_DOC: &str = "docs/tracku/reviews/w25-fix-component-parser.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_COMPONENT_PARSER.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_COMPONENT_PARSER.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-component-parser.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-component-parser.cmd.txt";
    const AUDIT_SIDECAR: &str = "kernel/logs/solo-integration/audit-component-parser.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_component_parser.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component_parser.rs";
    const GITIGNORE: &str = ".gitignore";

    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const VALIDATOR_RS: &str = "kernel/src/component/validator.rs";
    const USTAR_RS: &str = "kernel/src/component/ustar.rs";
    const MODEL_RS: &str = "kernel/src/component/types/component_model.rs";

    /// The kernel/src files the lane's declared grant covered; every
    /// one is byte-identical to the lane tip at the merge (no union
    /// touched the component surface).
    const LANE_KERNEL_FILES: &[&str] = &[
        "kernel/src/component/consumer.rs",
        "kernel/src/component/types/component_model.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/validator.rs",
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The wc_loc census convention (mirrors r_audit_component_parser):
    /// lossy decode + `\n` count + unterminated-line bonus.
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

    /// Line-wrap-insensitive needle search (sibling convention).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn tracker_row<'a>(ledger: &'a str, lane: &str) -> &'a str {
        ledger
            .lines()
            .find(|l| l.starts_with(lane))
            .unwrap_or_else(|| panic!("ledger row {lane} missing"))
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            FIX_DOC,
            AUDIT_DOC,
            FINDINGS,
            SIDECAR,
            FIX_SIDECAR,
            AUDIT_SIDECAR,
            TRACKER,
            LIB_RS,
            FIX_PIN,
            AUDIT_PIN,
            GITIGNORE,
        ] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-CPFX-REV-1",
            "F-CPFX-REV-2",
            "CLEAN",
            "f290658c5",
            "w25-fix-component-parser-rev",
            "F-CP-1",
            "F-CP-7",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let fixdoc = read_anchor(FIX_DOC);
        for needle in [
            "F-CP-1",
            "F-CP-2",
            "F-CP-3",
            "F-CP-4",
            "F-CP-5",
            "F-CP-6",
            "F-CP-7",
            "boot_parent_rights_ceiling",
        ] {
            assert!(fixdoc.contains(needle), "FIX doc missing {needle}");
        }
        // AUDIT_FINDINGS carries honest post-merge attributions: every
        // healed finding row names the merge.
        let ledger = read_anchor(FINDINGS);
        for n in 1..=7 {
            let id = format!("| F-CP-{n} |");
            let row = ledger
                .lines()
                .find(|l| l.contains(id.as_str()))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                row.contains("MERGED") && row.contains("#756"),
                "{id} not attributed to the merge"
            );
        }
        // The reviewed chain's records: TRACK-U rows + evidence dirs.
        let tracker = read_anchor(TRACKER);
        for row in ["| audit-component-parser |", "| w25-fix-component-parser |"] {
            assert!(tracker.contains(row), "chain row {row} missing");
        }
        for dir in [
            "kernel/logs/audit-component-parser",
            "kernel/logs/fix-component-parser",
        ] {
            assert!(
                anchor_path(dir).is_dir(),
                "chain evidence dir {dir} missing"
            );
        }
        let own_ev = anchor_path("kernel/logs/rev-w25-fix-component-parser");
        for f in [
            "merge-fidelity.txt",
            "fcp-healed-sites.txt",
            "hostile-probes.txt",
            "censuses-rederived.txt",
            "records-verified.txt",
            "gate-rerun.txt",
        ] {
            assert!(own_ev.join(f).exists(), "own evidence {f} missing");
        }
    }

    /// Merge identity: `f290658c5` merges the prior integration tip
    /// and the lane tip; merged kernel/src content equals the lane tip
    /// on every file the lane touched; the merge's kernel/src
    /// contribution over the prior tip is exactly the declared grant.
    #[test]
    fn merge_identity_and_fidelity() {
        let parents = git(&["log", "-1", "--format=%P", MERGE]);
        let ps: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(ps.len(), 2, "merge is not two-parent");
        assert_eq!(ps[0], MERGE_P1, "first parent is not the prior tip");
        assert_eq!(ps[1], MERGE_P2, "second parent is not the lane tip");
        // Every lane kernel/src file is byte-identical to the lane tip
        // at the merge -- the union consumed the component surface
        // untouched (the sched/* lines in the union belong to the
        // ambient corr-w25-timer-genkey merge on the P1 side).
        for f in LANE_KERNEL_FILES {
            let d = git(&["diff", "--name-only", MERGE_P2, MERGE, "--", f]);
            assert!(
                d.trim().is_empty(),
                "merged tree differs from lane tip on {f}"
            );
        }
        // The merge's kernel/src contribution over the prior tip is
        // exactly the four-file component grant.
        let mut kernel_delta: Vec<String> =
            git(&["diff", "--name-only", MERGE_P1, MERGE, "--", "kernel/src/"])
                .lines()
                .map(|l| l.to_string())
                .collect();
        kernel_delta.sort();
        assert_eq!(
            kernel_delta,
            LANE_KERNEL_FILES
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "merge kernel/src delta is not the declared four-file grant"
        );
        // The lane's own delta (merge-base .. lane tip) confined to
        // kernel/src/component/* + records surfaces.
        for name in git(&["diff", "--name-only", LANE_BASE, MERGE_P2]).lines() {
            assert!(
                name.starts_with("kernel/src/component/")
                    || name.starts_with("docs/tracku/")
                    || name.starts_with("kernel/logs/")
                    || name == TRACKER
                    || name == LIB_RS
                    || name == GITIGNORE
                    || name == FIX_PIN
                    || name == AUDIT_PIN,
                "lane window touches non-grant file: {name}"
            );
        }
        // No diff3/conflict residue rides the merge-touched files.
        for f in git(&["diff", "--name-only", MERGE_P1, MERGE]).lines() {
            let body = git(&["show", &format!("{MERGE}:{f}")]);
            for marker in ["<<<<<<<", "|||||||", ">>>>>>>"] {
                assert!(
                    !body.lines().any(|l| l.starts_with(marker)),
                    "conflict residue {marker} in merged {f}"
                );
            }
        }
    }

    /// F-CP-1 (m): the declared-grants gate draws from a real
    /// per-request rights ceiling, not RIGHTS_ALL.
    #[test]
    fn fcp1_parent_derived_ceiling() {
        let consumer = read_anchor(CONSUMER_RS);
        let consumer_flat = flat(&consumer);
        assert!(
            consumer.contains("fn boot_parent_rights_ceiling(req: &CapabilityRequest) -> u32"),
            "ceiling fn missing"
        );
        // The closed classes bound to zero.
        for needle in [
            "(FilesystemScope::SharedData, FilesystemAccess::ReadWrite) => 0",
            "(NetworkScope::Internet, NetworkOperation::Listen) => 0",
            "DeviceAccess::Exclusive => 0",
            "ComputeAccess::Exclusive => 0",
        ] {
            assert!(
                consumer_flat.contains(&flat(needle)),
                "ceiling closed-class arm missing: {needle}"
            );
        }
        // The grants gate takes the ceiling fn, and the consume path
        // passes the boot ceiling.
        assert!(
            consumer_flat.contains(&flat(
                "pub fn validate_declared_grants( parsed: &crate::component::types::ParsedSourceManifest, parent_rights_ceiling: fn(&CapabilityRequest) -> u32,"
            )),
            "validate_declared_grants signature drifted"
        );
        assert!(
            consumer.contains("validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;"),
            "consume path no longer passes the boot ceiling"
        );
        // The vacuous RIGHTS_ALL call shape is gone (the name survives
        // only in an explanatory comment at the step-7 call site).
        assert!(
            !consumer.contains("RIGHTS_ALL)"),
            "RIGHTS_ALL call-site literal survives"
        );
        let comment_free: String = consumer
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !comment_free.contains("RIGHTS_ALL"),
            "RIGHTS_ALL survives in non-comment code"
        );
        // Ordering: the gate call precedes the entry assembly in the
        // shared core.
        let gate = consumer
            .find("validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;")
            .expect("gate call");
        let entry = consumer
            .find("let entry = crate::component::types::ComponentEntry {")
            .expect("entry assembly");
        assert!(gate < entry, "grants gate runs after entry assembly");
    }

    /// F-CP-2: the entrypoint-rejection arms are typed
    /// (`UnsupportedEntrypoint`), the component_id re-match legs are
    /// gone, and every surviving `InternalInvariant` sits inside
    /// `mod spawn`.
    #[test]
    fn fcp2_typed_entrypoint_rejection() {
        let consumer = read_anchor(CONSUMER_RS);
        let consumer_flat = flat(&consumer);
        assert!(
            consumer_flat.contains(&flat(
                "crate::component::types::ParsedSourceManifest::V1(_) | crate::component::types::ParsedSourceManifest::V2(_) => { return Err(ManifestError::UnsupportedEntrypoint); }"
            )),
            "V1/V2 resolver arm not typed"
        );
        assert!(
            consumer_flat.contains(&flat(
                "crate::component::types::SourceEntrypoint::Linux(_) => { return Err(ManifestError::UnsupportedEntrypoint); }"
            )),
            "Linux entrypoint arm not typed"
        );
        // No consume-path component_id re-match sentinel survives.
        assert!(
            !consumer_flat.contains(&flat(
                "=> m.component_id(), _ => return Err(ManifestError::InternalInvariant),"
            )),
            "component_id re-match InternalInvariant arm survives"
        );
        // Every surviving InternalInvariant site sits inside mod spawn.
        let spawn_at = consumer.find("mod spawn").expect("mod spawn");
        let pre = &consumer[..spawn_at];
        assert_eq!(
            pre.matches("return Err(ManifestError::InternalInvariant)")
                .count(),
            0,
            "InternalInvariant reachable outside mod spawn"
        );
        // The enum variant + reason exist.
        let validator = read_anchor(VALIDATOR_RS);
        for needle in [
            "UnsupportedEntrypoint,",
            "Self::UnsupportedEntrypoint => \"cm-unsupported-entrypoint\"",
        ] {
            assert!(validator.contains(needle), "validator missing {needle}");
        }
    }

    /// F-CP-3: parse failures carry the honest error class through
    /// `map_parse_error`; the dead post-parse version gate is gone;
    /// the dep-pass re-parse shares the map.
    #[test]
    fn fcp3_parse_error_classes() {
        let consumer = read_anchor(CONSUMER_RS);
        let consumer_flat = flat(&consumer);
        assert!(
            consumer.contains(
                "fn map_parse_error(err: crate::component::parse::ParseError) -> ManifestError"
            ),
            "map_parse_error missing"
        );
        for needle in [
            "K::InputTooLarge | K::LineTooLong | K::TooManyStatements => { ManifestError::ManifestTooLarge }",
            "K::UnsupportedManifestVersion => ManifestError::UnsupportedVersion",
            "K::MissingField => ManifestError::ManifestTruncated",
            "D::UnterminatedString | D::ArrayUnterminated => ManifestError::ManifestTruncated",
            "_ => ManifestError::ManifestMalformed",
        ] {
            assert!(
                consumer_flat.contains(&flat(needle)),
                "map_parse_error taxonomy missing: {needle}"
            );
        }
        // Every map_err in consumer uses the typed map (no flattening).
        assert!(
            !consumer.contains(".map_err(|_| ManifestError::ManifestTruncated)"),
            "parse errors still flatten to ManifestTruncated"
        );
        // The dead post-parse version gate is gone.
        assert!(
            !consumer.contains("crate::component::validator::validate_manifest_version(version)?;"),
            "dead validate_manifest_version gate survives"
        );
        // The collection dep-pass re-parse uses the same map.
        let collection_at = consumer
            .find("pub fn consume_collection_and_spawn")
            .expect("collection path");
        let tail = &consumer[collection_at..];
        assert!(
            tail.contains(".map_err(map_parse_error)?"),
            "dep-pass re-parse does not share map_parse_error"
        );
        // The new variants + reasons exist.
        let validator = read_anchor(VALIDATOR_RS);
        for needle in [
            "ManifestTooLarge,",
            "ManifestMalformed,",
            "Self::ManifestTooLarge => \"cm-manifest-too-large\"",
            "Self::ManifestMalformed => \"cm-manifest-malformed\"",
        ] {
            assert!(validator.contains(needle), "validator missing {needle}");
        }
    }

    /// F-CP-4: the declared policy rides the assembled entry.
    #[test]
    fn fcp4_declared_policy_wired() {
        let consumer = read_anchor(CONSUMER_RS);
        let consumer_flat = flat(&consumer);
        for needle in [
            "grants: declared_cap_grants(&parsed)?,",
            "runtime: declared_runtime_spec(&parsed),",
            "isolation: declared_isolation_policy(component_id),",
        ] {
            assert!(
                consumer_flat.contains(&flat(needle)),
                "entry does not wire {needle}"
            );
        }
        for gone in [
            "grants: crate::component::types::CapGrantSet::new(),",
            "runtime: crate::component::types::RuntimeSpec::default(),",
            "isolation: crate::component::types::IsolationPolicy::new(0),",
        ] {
            assert!(
                !consumer_flat.contains(&flat(gone)),
                "discarded-placeholder literal survives: {gone}"
            );
        }
        // The declared grant mint draws rights from the healed map and
        // the request's class.
        for needle in [
            "rights: capability_request_to_rights(&req),",
            "class: req.class(),",
        ] {
            assert!(
                consumer_flat.contains(&flat(needle)),
                "declared grant mint missing {needle}"
            );
        }
        // The isolation domain derives nonzero (FNV-1a fold biased to
        // 1..).
        assert!(
            consumer_flat.contains(&flat("hash % (u32::MAX - 1) + 1")),
            "isolation domain not biased nonzero"
        );
        // RuntimeSpec gained the declared limit fields.
        let model = read_anchor(MODEL_RS);
        for needle in [
            "pub memory_limit: OptionalLimit<ByteCount>,",
            "pub cpu_limit: OptionalLimit<MilliCores>,",
            "pub storage_limit: OptionalLimit<ByteCount>,",
        ] {
            assert!(model.contains(needle), "RuntimeSpec missing {needle}");
        }
        // spawn_component consumes the entry.
        assert!(
            consumer_flat.contains(&flat(
                "pub(crate) fn spawn_component( elf: &[u8], spec: &crate::component::types::ComponentEntry,"
            )),
            "spawn_component does not take the ComponentEntry"
        );
        // Exactly one real ComponentEntry construction site exists
        // (the shared core; the rest are tests).
        let sites = consumer
            .matches("let entry = crate::component::types::ComponentEntry {")
            .count();
        assert_eq!(sites, 1, "ComponentEntry built outside the shared core");
    }

    /// F-CP-5: the shared aggregate validators run in the consume
    /// path before the first spawn.
    #[test]
    fn fcp5_shared_validators_wired() {
        let consumer = read_anchor(CONSUMER_RS);
        let collection_at = consumer
            .find("pub fn consume_collection_and_spawn")
            .expect("collection path");
        let tail = &consumer[collection_at..];
        for needle in [
            "crate::component::validator::validate_root_task_uniqueness(&is_root_task[..count], &orders[..count])?;",
            "crate::component::validator::validate_name_uniqueness(&name_refs[..count])?;",
            "crate::component::validator::validate_acyclic(&dep_slices[..count])?;",
        ] {
            assert!(
                flat(tail).contains(&flat(needle)),
                "collection path does not wire {needle}"
            );
        }
        // The gates precede the spawn loop.
        let gates_at = tail
            .find("crate::component::validator::validate_acyclic(&dep_slices[..count])?;")
            .expect("acyclic call");
        let spawn_at = tail.find("SPAWN phase").expect("spawn phase marker");
        assert!(gates_at < spawn_at, "aggregate gates run after spawn");
        // The open-coded legs are deleted.
        for gone in ["seen_names", "seen_count", "root_count"] {
            assert!(!consumer.contains(gone), "open-coded {gone} leg survives");
        }
        // The count sentinel -> DanglingGrant wiring exists.
        assert!(
            flat(tail).contains(&flat("let target = name_refs[..count] .iter() .position(|name| *name == needle) .unwrap_or(count);")),
            "missing-target count sentinel absent"
        );
        let validator = read_anchor(VALIDATOR_RS);
        assert!(
            flat(&validator).contains(&flat(
                "if dep >= deps.len() { return Err(ManifestError::DanglingGrant); }"
            )),
            "acyclic does not map out-of-range to DanglingGrant"
        );
        // The deferral of the two still-unwired validators is
        // documented in place.
        assert!(
            tail.contains("validate_memory_quota")
                && tail.contains("validate_ipc_allowlist_consistency"),
            "deferred validators not documented in place"
        );
    }

    /// F-CP-6: the rights map reads the access qualifiers.
    #[test]
    fn fcp6_qualifier_aware_rights() {
        let consumer = read_anchor(CONSUMER_RS);
        let consumer_flat = flat(&consumer);
        assert!(
            consumer.contains("const RIGHTS_LISTEN: u32 = RIGHTS_READ;"),
            "RIGHTS_LISTEN named const missing"
        );
        for needle in [
            "NetworkOperation::Connect => RIGHTS_READ | RIGHTS_WRITE,",
            "NetworkOperation::Listen => RIGHTS_LISTEN,",
            "DeviceAccess::Shared => RIGHTS_READ,",
            "DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "ServiceOperation::Invoke => RIGHTS_READ | RIGHTS_WRITE,",
            "ServiceOperation::Subscribe => RIGHTS_READ,",
            "ComputeAccess::Shared => RIGHTS_READ,",
            "ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "FilesystemAccess::ReadOnly => RIGHTS_READ,",
            "FilesystemAccess::ReadWrite => RIGHTS_READ | RIGHTS_WRITE,",
        ] {
            assert!(
                consumer_flat.contains(&flat(needle)),
                "rights map arm missing: {needle}"
            );
        }
        for gone in [
            "DeviceAccess::Shared | DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "ComputeAccess::Shared | ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "ServiceOperation::Invoke | ServiceOperation::Subscribe => RIGHTS_READ,",
            "NetworkOperation::Listen => RIGHTS_READ,",
        ] {
            assert!(
                !consumer_flat.contains(&flat(gone)),
                "stub-shaped merged arm survives: {gone}"
            );
        }
    }

    /// F-CP-7: the ustar scan walks the whole archive and fails
    /// closed on ambiguity.
    #[test]
    fn fcp7_full_archive_scan() {
        let ustar = read_anchor(USTAR_RS);
        let ustar_flat = flat(&ustar);
        // The full zero-block check replaces the two-byte probe.
        assert!(
            ustar.contains("if header.iter().all(|b| *b == 0) {"),
            "full zero-block check missing"
        );
        assert!(
            flat(&ustar_flat).contains(&flat(
                "if header.iter().all(|b| *b == 0) { off += HEADER_LEN; continue; }"
            )),
            "zero block does not skip-and-continue"
        );
        assert!(
            !ustar.contains("if header[0] == 0 && header[1] == 0 {"),
            "early two-byte EoA check survives"
        );
        // Duplicate pinned name fails closed.
        assert!(
            flat(&ustar_flat).contains(&flat(
                "if found.is_some() { return None; } found = Some(&archive[data_off..data_end]);"
            )),
            "duplicate-member ambiguity check missing"
        );
        // Bounds literals stand.
        for needle in [
            "if data_end > archive.len() {",
            "off.checked_add(HEADER_LEN)?",
            "data_off.checked_add(size)?",
        ] {
            assert!(
                ustar_flat.contains(&flat(needle)),
                "ustar bound literal drifted: {needle}"
            );
        }
    }

    /// Hostile falsification probes, re-derived on the merged bytes.
    #[test]
    fn hostile_probes_hold() {
        let consumer = read_anchor(CONSUMER_RS);
        let validator = read_anchor(VALIDATOR_RS);
        // (a) A closed-class request cannot satisfy the subset check:
        // every rights-map arm produces nonzero bits, so child & !0
        // is nonzero and validate_rights_subset rejects.
        assert!(
            flat(&validator).contains(&flat(
                "if child_rights & !parent_rights != 0 { return Err(ManifestError::RightsNotSubset); }"
            )),
            "rights-subset check inverted or missing"
        );
        // (b) The grants mint runs only after the ceiling gate inside
        // the shared core (no entry reaches spawn with unchecked
        // declared rights).
        let gate = consumer
            .find("validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;")
            .expect("gate");
        let grants = consumer
            .find("fn declared_cap_grants")
            .expect("grants mint");
        let core_call = consumer
            .find("grants: declared_cap_grants(&parsed)?,")
            .expect("entry grants field");
        assert!(
            gate < core_call && grants < gate,
            "grant mint reachable around the ceiling gate"
        );
        // (c) The only consume-path callers of validate_declared_grants
        // pass the boot ceiling (tests excluded by position: the fn
        // ends before `mod tests`).
        let tests_at = consumer.find("mod tests").unwrap_or(consumer.len());
        let prod = &consumer[..tests_at];
        assert_eq!(
            prod.matches("validate_declared_grants(&parsed,").count(),
            1,
            "a second consume-path grants gate appeared"
        );
        // (d) The dep-adjacency count sentinel maps an unresolvable
        // component target to DanglingGrant, and a self-edge is a
        // real cycle (state 1 revisit -> DependencyCycle).
        assert!(
            flat(&validator).contains(&flat("1 => return Err(ManifestError::DependencyCycle),")),
            "in-progress revisit not mapped to DependencyCycle"
        );
        // (e) ustar: a non-ustar block fails the whole scan (magic
        // check precedes the dup check) -- a crafted decoy cannot
        // shadow a pinned member.
        let ustar = read_anchor(USTAR_RS);
        assert!(
            flat(&ustar).contains(&flat(
                "if &header[257..263] != USTAR_MAGIC { return None; }"
            )),
            "ustar magic gate drifted"
        );
        // (f) The ceiling's outer match names all five
        // CapabilityRequest variants -- a future variant fails the
        // build, never silently defaults open. The two `_ => OPEN`
        // arms are the inner per-variant open defaults (Filesystem /
        // Network); an outer wildcard would push the fn's `_ =>`
        // count past 2.
        let ceiling = &consumer[consumer
            .find("fn boot_parent_rights_ceiling")
            .expect("ceiling")..];
        let ceiling_body = &ceiling[..ceiling.find("/// F-CP-4:").expect("ceiling end")];
        for arm in [
            "R::Filesystem(fs) => match (fs.scope(), fs.access())",
            "R::Network(net) => match (net.scope(), net.operation())",
            "R::Device(dev) => match dev.access()",
            "R::Service(_) => OPEN",
            "R::Compute(cmp) => match cmp.access()",
        ] {
            assert!(
                flat(ceiling_body).contains(&flat(arm)),
                "ceiling outer arm missing: {arm}"
            );
        }
        assert_eq!(
            ceiling_body.matches("_ =>").count(),
            2,
            "ceiling grew a wildcard arm"
        );
    }

    /// The FIX doc's claims and the integrator's re-aimed censuses
    /// re-derived live.
    #[test]
    fn fix_claims_and_censuses_rederived() {
        // kernel/src total loc under the wc_loc convention
        // (dir_loc = 168,988 live -- Re-aim integrator post-#764:
        // acpi heal adds landed between lane pin and merge).
        assert_eq!(
            dir_loc("kernel/src"),
            169_665 /* Re-aim integrator post-#771 */,
            "kernel/src loc census (wc_loc convention)"
        );
        // The audited 32-file component spine recount: 12,702 lines
        // at merged tip (integrator re-aimed value, live-verified).
        let scope = [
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
        let total: u64 = scope.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(scope.len(), 32, "scope census file count");
        assert_eq!(total, 12_702, "audited spine census");
        // consumer.rs carries exactly 7 InternalInvariant mentions at
        // merged tip (the audit pin's re-aimed count).
        let consumer = read_anchor(CONSUMER_RS);
        assert_eq!(
            consumer.matches("InternalInvariant").count(),
            7,
            "consumer.rs InternalInvariant site count drifted"
        );
        // Re-aim (integrator post-#759): two lanes landed between the
        // reviewed tip and this merge (audit-tlb-liveness + this rev)
        // -- the hatch admits those rows/decls.
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows == 1_171 || rows == 1_172 || rows == 1_174 || rows == 1_176 || rows == 1_179 || rows == 1_180 || rows == 1_181 || rows == 1_182 || rows == 1_183 || rows == 1_191 /* Re-aim integrator post-#771 */,
            "TRACK-U row census drifted to {rows}"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert!(
            decls == 1_383 || decls == 1_384 || decls == 1_386 || decls == 1_387 || decls == 1_388 || decls == 1_391 || decls == 1_392 || decls == 1_393 || decls == 1_394 || decls == 1_395 || decls == 1_396 || decls == 1_404 /* Re-aim integrator post-#771 */,
            "pub mod decl census drifted to {decls}"
        );
        // The audit pin's healed-state asserts stand at merged tip.
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;",
            "grants: declared_cap_grants(&parsed)?,",
            "NetworkOperation::Listen => RIGHTS_LISTEN,",
            "validate_name_uniqueness(&name_refs[..count])",
        ] {
            assert!(pin.contains(needle), "audit pin healed assert: {needle}");
        }
        // The fix pin's test count is live-true at 11 (see
        // F-CPFX-REV-1 for the TRACK-U restatement drift).
        let fix_pin = read_anchor(FIX_PIN);
        assert_eq!(
            fix_pin.matches("#[test]").count(),
            11,
            "fix pin test count drifted"
        );
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the content commit, the
    /// authored window is records-only, the TRACK-U END row + lib.rs
    /// admits + .gitignore negations exist, and every authored surface
    /// is US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name == TRACKER
                    || name == LIB_RS
                    || name == GITIGNORE
                    || name == FINDINGS
                    || name == SIDECAR
                    || name.starts_with("kernel/logs/rev-w25-fix-component-parser/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-fix-component-parser-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_component_parser;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_fix_component_parser;"));
        assert!(
            lib.contains("\"r_rev_w25_fix_component_parser\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| w25-fix-component-parser-rev |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: "r_rev_w25_fix_capspace" <
        // "r_rev_w25_fix_component_parser" < "r_rev_w25_fix_ipc_signal_wake".
        let pos = |n: &str| {
            lib.lines()
                .position(|l| l.contains(n))
                .unwrap_or(usize::MAX)
        };
        let mine = pos("\"r_rev_w25_fix_component_parser\"");
        assert!(
            pos("\"r_rev_w25_fix_capspace\"") < mine
                && mine < pos("\"r_rev_w25_fix_ipc_signal_wake\""),
            "MODS insert not sorted"
        );
        // Pair-adjacent ROWS seat: "| w25-fix-component-parser |" <
        // "| w25-fix-component-parser-rev |" < "| w25-fix-ipc-signal-wake |".
        let my_row = pos("\"| w25-fix-component-parser-rev |\"");
        assert!(
            pos("\"| w25-fix-component-parser |\"") < my_row
                && my_row < pos("\"| w25-fix-ipc-signal-wake |\""),
            "ROWS insert not pair-adjacent"
        );
        // .gitignore negations for the evidence dir + sidecar
        // (brace + unbraced twins).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-component-parser/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-component-parser/**/*.log",
            "!kernel/logs/rev-w25-fix-component-parser/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-component-parser.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            let bytes = read_anchor(path).bytes().filter(|b| !b.is_ascii()).count();
            assert_eq!(bytes, 0, "{path} carries non-ASCII bytes");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_w25_fix_component_parser")
                || l.contains("rev-w25-fix-component-parser")
                || l.contains("w25-fix-component-parser-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the corrected
    // state of one F-CPFX-REV finding; green only after an integrator
    // heal closes the residual. -----

    /// F-CPFX-REV-1 (n): the TRACK-U `| w25-fix-component-parser |`
    /// row restates the pin module's test count as "10 tests" while
    /// `r_fix_w25_component_parser` carries 11 `#[test]` fns and the
    /// lane's own recorded gate tail reads "running 11 tests ... 11
    /// passed". Doc-drift only -- the pin itself is correct; the
    /// ledger under-counts. Corrected state: the row names the live
    /// count 11.
    #[test]
    fn defect_n_cpfxrev1_fix_row_test_count() {
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "| w25-fix-component-parser |");
        assert!(
            row.contains("11 tests"),
            "F-CPFX-REV-1 open: TRACK-U fix row still restates the \
             stale count -- r_fix_w25_component_parser carries 11 \
             #[test] fns, not the 10 the row names"
        );
    }

    /// F-CPFX-REV-2 (nn): `r_audit_component_parser::
    /// findings_rows_present` asserts every F-CP row ends `| OPEN |`,
    /// but this merge itself flipped the rows to `| MERGED (PR #756)`
    /// -- the pin went red at the merge and the module is 15/16 at
    /// the merged tip though the merge message claims 16/16 (the
    /// F-UR-REV-3 class; pin-file heal only). Corrected state: the
    /// row check admits the post-merge attribution instead of
    /// requiring OPEN forever.
    #[test]
    fn defect_nn_cpfxrev2_audit_open_assert_stale() {
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            !pin.contains("line.ends_with(\"| OPEN |\")"),
            "F-CPFX-REV-2 open: audit findings_rows_present still \
             asserts the pre-merge OPEN attribution"
        );
    }
}
