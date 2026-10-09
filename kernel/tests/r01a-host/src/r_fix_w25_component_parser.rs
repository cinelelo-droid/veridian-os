//! KERNEL-FIX LANE -- `w25-fix-component-parser` (branched off
//! `origin/wave1/integration` tip `aa399115d`, the merge of the
//! w25-audit-component-parser record PR #752): heals F-CP-1..7 from
//! `docs/tracku/AUDIT_COMPONENT_PARSER.md` (findings rows under
//! `### audit-component-parser` in `docs/tracku/AUDIT_FINDINGS.md`).
//! All findings were latent (Phase-6 mint unwired); the defects are
//! real for the future call site.
//!
//! F-CP-1 (m) -- `validate_declared_grants` takes a per-request
//! rights-ceiling function instead of a flat `u32`; the consume path
//! passes `boot_parent_rights_ceiling`, which bounds the
//! broker-reserved closed classes (internet listen, shared-data RW,
//! exclusive device/compute) to zero at declaration time.
//! F-CP-2 -- `InternalInvariant` is no longer reachable from valid
//! V1/V2/linux manifests: `resolve_binary_with_pins` returns the new
//! typed `ManifestError::UnsupportedEntrypoint`, and the spawn paths
//! take the component name from `entry.identity` (built for every
//! schema variant in the shared core), so the `_ =>` sentinel arms
//! are gone.
//! F-CP-3 -- parse failures carry the real class via
//! `map_parse_error` (size kinds -> `ManifestTooLarge`, unsupported
//! version -> `UnsupportedVersion`, truncation-shaped syntax ->
//! `ManifestTruncated`, everything else -> `ManifestMalformed`); the
//! dead post-parse `validate_manifest_version` gate is deleted.
//! F-CP-4 -- BootSpec assembly wires the declared values:
//! `declared_cap_grants` mints the `CapGrantSet` from
//! capability_requests (rights x class), `declared_runtime_spec`
//! carries memory/cpu/storage limits, `declared_isolation_policy`
//! derives a stable nonzero domain; the spawn leg receives the entry
//! (`spawn_component(elf, spec)` names it from `spec.identity`).
//! F-CP-5 -- `consume_collection_and_spawn` calls the shared
//! `validate_root_task_uniqueness`, `validate_name_uniqueness`, and
//! `validate_acyclic` (component-kind adjacency re-parsed per frame);
//! the open-coded dedupe/root-count legs are deleted.
//! F-CP-6 -- `capability_request_to_rights` splits the qualifiers:
//! Listen -> RIGHTS_LISTEN (receive-only, named constant), device and
//! compute Shared -> R / Exclusive -> R|W, service Invoke -> R|W /
//! Subscribe -> R.
//! F-CP-7 -- `ustar::find_file` skips fully-zero EoA blocks instead of
//! halting, walks the whole archive, and refuses ambiguous duplicate
//! member names (fail-closed `None`).
//!
//! Evidence: `kernel/logs/fix-component-parser/` (own-pins log +
//! gate receipts). Lane doc `docs/tracku/FIX_W25_COMPONENT_PARSER.md`;
//! sidecar `kernel/logs/solo-integration/fix-component-parser.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_component_parser.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "e16aae4ba";
    const BASE: &str = "aa399115d";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const VALIDATOR_RS: &str = "kernel/src/component/validator.rs";
    const USTAR_RS: &str = "kernel/src/component/ustar.rs";
    const MODEL_RS: &str = "kernel/src/component/types/component_model.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_COMPONENT_PARSER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-component-parser.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan must
    /// not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Byte offset of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-CP-1: the declared-grants gate draws a real ceiling.

    /// `validate_declared_grants` takes a per-request ceiling fn; the
    /// call site passes `boot_parent_rights_ceiling` (not RIGHTS_ALL);
    /// the closed classes are bounded to zero.
    #[test]
    fn fix_cp1_parent_derived_ceiling() {
        let consumer = read_anchor(CONSUMER_RS);
        let code = flat(&code_only(&consumer));
        assert!(
            consumer.contains("validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;"),
            "the consume call site does not pass the parent-derived ceiling"
        );
        assert!(
            !code.contains("validate_declared_grants(&parsed,RIGHTS_ALL)"),
            "the vacuous RIGHTS_ALL call site survives"
        );
        assert!(
            !code.contains("constRIGHTS_ALL:u32=0x1F;"),
            "the RIGHTS_ALL constant survives"
        );
        assert!(
            consumer.contains("fn boot_parent_rights_ceiling(req: &CapabilityRequest) -> u32"),
            "boot_parent_rights_ceiling missing"
        );
        assert!(
            consumer.contains(
                "fn validate_declared_grants(\n    parsed: &crate::component::types::ParsedSourceManifest,\n    parent_rights_ceiling: fn(&CapabilityRequest) -> u32,"
            ),
            "validate_declared_grants still takes a flat u32"
        );
        // Closed classes bound to zero at declaration time.
        let ceiling = window_text(
            &consumer,
            "fn boot_parent_rights_ceiling(",
            "/// F-CP-4: build the declared grant set",
        );
        let ccode = flat(&code_only(&ceiling));
        assert!(
            ccode.contains("(FilesystemScope::SharedData,FilesystemAccess::ReadWrite)=>0,"),
            "shared-data read-write is not zero-ceilinged"
        );
        assert!(
            ccode.contains("(NetworkScope::Internet,NetworkOperation::Listen)=>0,"),
            "internet listen is not zero-ceilinged"
        );
        assert!(
            ccode.contains("DeviceAccess::Exclusive=>0,"),
            "exclusive device is not zero-ceilinged"
        );
        assert!(
            ccode.contains("ComputeAccess::Exclusive=>0,"),
            "exclusive compute is not zero-ceilinged"
        );
    }

    // === F-CP-2: InternalInvariant is unreachable from valid input.

    /// `resolve_binary_with_pins` returns `UnsupportedEntrypoint` for
    /// V1/V2 and linux entrypoints; the name extraction sentinel arms
    /// are gone from both consume paths (the name rides
    /// `spec.identity`).
    #[test]
    fn fix_cp2_typed_entrypoint_rejection() {
        let consumer = read_anchor(CONSUMER_RS);
        let resolve = window_text(
            &consumer,
            "pub fn resolve_binary_with_pins<'a>(",
            "/// F-LO-1-3: the component stack band",
        );
        assert!(
            !resolve.contains("InternalInvariant"),
            "resolve_binary_with_pins still returns the sentinel"
        );
        assert_eq!(
            resolve.matches("UnsupportedEntrypoint").count(),
            2,
            "the V1/V2 and linux arms do not both return UnsupportedEntrypoint"
        );
        let validator = read_anchor(VALIDATOR_RS);
        assert!(
            validator.contains("UnsupportedEntrypoint,"),
            "ManifestError lacks UnsupportedEntrypoint"
        );
        assert!(
            validator.contains("\"cm-unsupported-entrypoint\""),
            "UnsupportedEntrypoint lacks a reason string"
        );
        // The unreachable-sentinel `_ =>` arms are gone: the only
        // legitimate InternalInvariant uses left are the kernel-internal
        // spawn legs (ok_or/match arms inside `mod spawn`), never a
        // `_ => return` catch on parsed state.
        let code = code_only(&consumer);
        assert!(
            !code.contains("_ => return Err(ManifestError::InternalInvariant),"),
            "a `_ => InternalInvariant` sentinel arm survives"
        );
        assert!(
            consumer.contains("let name = core::str::from_utf8(spec.identity.name_bytes())"),
            "spawn does not name the component from the entry identity"
        );
    }

    // === F-CP-3: parse failures carry the real class.

    /// `map_parse_error` classifies the bounded-parser rejection; the
    /// call sites use it; the dead `validate_manifest_version` gate is
    /// gone from the consume path.
    #[test]
    fn fix_cp3_parse_error_classes() {
        let consumer = read_anchor(CONSUMER_RS);
        let code = flat(&code_only(&consumer));
        assert!(
            consumer.contains(
                "fn map_parse_error(err: crate::component::parse::ParseError) -> ManifestError"
            ),
            "map_parse_error missing"
        );
        assert!(
            code.matches("map_err(map_parse_error)?").count() >= 2,
            "the consume paths do not carry the real parse class"
        );
        assert!(
            !code.contains("map_err(|_|ManifestError::ManifestTruncated)"),
            "the ManifestTruncated flattening survives"
        );
        assert!(
            !code.contains("validate_manifest_version"),
            "the dead post-parse version gate survives in consumer"
        );
        let map = window_text(
            &consumer,
            "fn map_parse_error(",
            "/// F-CP-1: the boot-parent's rights ceiling",
        );
        let mcode = flat(&code_only(&map));
        assert!(
            mcode.contains("K::InputTooLarge|K::LineTooLong|K::TooManyStatements=>{ManifestError::ManifestTooLarge}"),
            "size-class parse failures are not ManifestTooLarge"
        );
        assert!(
            mcode.contains("K::UnsupportedManifestVersion=>ManifestError::UnsupportedVersion"),
            "unsupported version is not carried through"
        );
        assert!(
            mcode.contains("=>ManifestError::ManifestMalformed"),
            "the malformed default arm is missing"
        );
        let validator = read_anchor(VALIDATOR_RS);
        for variant in ["ManifestTooLarge,", "ManifestMalformed,"] {
            assert!(validator.contains(variant), "ManifestError lacks {variant}");
        }
        assert!(validator.contains("\"cm-manifest-too-large\""));
        assert!(validator.contains("\"cm-manifest-malformed\""));
    }

    // === F-CP-4: declared policy rides the spawned ComponentEntry.

    /// BootSpec assembly wires `declared_cap_grants`,
    /// `declared_runtime_spec`, `declared_isolation_policy`; RuntimeSpec
    /// carries the three declared limits; the spawn leg takes the
    /// entry.
    #[test]
    fn fix_cp4_declared_policy_wired() {
        let consumer = read_anchor(CONSUMER_RS);
        let entry = window_text(
            &consumer,
            "let entry = crate::component::types::ComponentEntry {",
            "        .push(entry)",
        );
        let ecode = flat(&code_only(&entry));
        assert!(
            ecode.contains("grants:declared_cap_grants(&parsed)?,"),
            "grants do not come from the declared requests"
        );
        assert!(
            ecode.contains("runtime:declared_runtime_spec(&parsed),"),
            "runtime does not carry the declared limits"
        );
        assert!(
            ecode.contains("isolation:declared_isolation_policy(component_id),"),
            "isolation does not derive a component domain"
        );
        assert!(
            !ecode.contains("CapGrantSet::new(),")
                && !ecode.contains("RuntimeSpec::default(),")
                && !ecode.contains("IsolationPolicy::new(0),"),
            "the empty/default/null placeholders survive at assembly"
        );
        let grants = window_text(
            &consumer,
            "fn declared_cap_grants(",
            "/// F-CP-4: declared memory/cpu/storage limits",
        );
        let gcode = flat(&code_only(&grants));
        assert!(
            gcode.contains("rights:capability_request_to_rights(&req),class:req.class(),"),
            "the grant set does not mint rights x class per request"
        );
        let runtime = window_text(
            &consumer,
            "fn declared_runtime_spec(",
            "/// F-CP-4: declared isolation policy",
        );
        assert!(
            flat(&code_only(&runtime))
                .matches("(m.memory_limit(),m.cpu_limit(),m.storage_limit())")
                .count()
                == 3,
            "all three schema variants must carry the declared limits"
        );
        let model = read_anchor(MODEL_RS);
        let mcode = flat(&code_only(&model));
        for field in [
            "pubmemory_limit:OptionalLimit<ByteCount>",
            "pubcpu_limit:OptionalLimit<MilliCores>",
            "pubstorage_limit:OptionalLimit<ByteCount>",
        ] {
            assert!(mcode.contains(field), "RuntimeSpec lacks {field}");
        }
        // The spawn leg receives the entry on both paths.
        let code = flat(&code_only(&consumer));
        assert!(
            code.contains(
                "fndeclared_isolation_policy(component_id:crate::component::types::ComponentId,)"
            ),
            "declared_isolation_policy missing"
        );
        assert!(
            code.contains("pub(crate)fnspawn_component(elf:&[u8],spec:&crate::component::types::ComponentEntry,)"),
            "spawn_component does not take the ComponentEntry"
        );
        assert!(
            code.contains("letbooted=spawn::spawn_component(elf,entry)?;"),
            "consume_and_spawn does not pass the entry"
        );
        assert!(
            code.contains("matchspawn::spawn_component(elf,&entry)"),
            "the collection spawn loop does not pass the entry"
        );
    }

    // === F-CP-5: the shared aggregate validators are wired.

    /// `validate_component_count` (was already wired),
    /// `validate_root_task_uniqueness`, `validate_name_uniqueness`, and
    /// `validate_acyclic` all run in `consume_collection_and_spawn`;
    /// the open-coded `seen_names`/`root_count` legs are deleted.
    #[test]
    fn fix_cp5_shared_validators_wired() {
        let consumer = read_anchor(CONSUMER_RS);
        let collect = window_text(
            &consumer,
            "pub fn consume_collection_and_spawn(",
            "/// Format the rejection reason",
        );
        let ccode = flat(&code_only(&collect));
        for call in [
            "crate::component::validator::validate_component_count(count)?;",
            "crate::component::validator::validate_root_task_uniqueness(&is_root_task[..count],&orders[..count])?;",
            "crate::component::validator::validate_name_uniqueness(&name_refs[..count])?;",
            "crate::component::validator::validate_acyclic(&dep_slices[..count])?;",
        ] {
            assert!(ccode.contains(call), "unwired shared validator: {call}");
        }
        assert!(
            !ccode.contains("seen_names"),
            "the open-coded name dedupe survives"
        );
        assert!(
            !ccode.contains("root_count"),
            "the open-coded root count survives"
        );
        // The acyclic adjacency resolves component-kind deps against
        // the resolved sibling names; an unresolved target is the
        // DanglingGrant sentinel `count`.
        assert!(
            ccode.contains(".position(|name|*name==needle).unwrap_or(count)"),
            "dep resolution does not encode the dangling sentinel"
        );
    }

    // === F-CP-6: access qualifiers split the rights map.

    /// Listen is receive-only (RIGHTS_LISTEN); device/compute split
    /// Shared -> R / Exclusive -> R|W; service splits Invoke -> R|W /
    /// Subscribe -> R.
    #[test]
    fn fix_cp6_qualifier_aware_rights() {
        let consumer = read_anchor(CONSUMER_RS);
        let map = window_text(
            &consumer,
            "fn capability_request_to_rights(",
            "/// F-CP-3: translate a bounded-parser rejection",
        );
        let mcode = flat(&code_only(&map));
        assert!(
            consumer.contains("const RIGHTS_LISTEN: u32 = RIGHTS_READ;"),
            "RIGHTS_LISTEN constant missing"
        );
        assert!(
            mcode.contains("NetworkOperation::Listen=>RIGHTS_LISTEN,"),
            "Listen is not receive-only"
        );
        assert!(
            mcode.contains("DeviceAccess::Shared=>RIGHTS_READ,DeviceAccess::Exclusive=>RIGHTS_READ|RIGHTS_WRITE,"),
            "device Shared/Exclusive do not split"
        );
        assert!(
            mcode.contains("ServiceOperation::Invoke=>RIGHTS_READ|RIGHTS_WRITE,ServiceOperation::Subscribe=>RIGHTS_READ,"),
            "service Invoke/Subscribe do not split"
        );
        assert!(
            mcode.contains("ComputeAccess::Shared=>RIGHTS_READ,ComputeAccess::Exclusive=>RIGHTS_READ|RIGHTS_WRITE,"),
            "compute Shared/Exclusive do not split"
        );
        let code = code_only(&consumer);
        for stub in [
            "NetworkOperation::Listen => RIGHTS_READ,",
            "DeviceAccess::Shared | DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "ComputeAccess::Shared | ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,",
            "ServiceOperation::Invoke | ServiceOperation::Subscribe => RIGHTS_READ,",
        ] {
            assert!(!code.contains(stub), "qualifier-blind arm survives: {stub}");
        }
    }

    // === F-CP-7: the ustar scan walks the whole archive.

    /// `find_file` skips fully-zero EoA blocks, keeps scanning, and
    /// refuses a duplicate pinned name (fail-closed).
    #[test]
    fn fix_cp7_full_archive_scan() {
        let ustar = read_anchor(USTAR_RS);
        let find = window_text(&ustar, "pub fn find_file<'a>(", "#[cfg(test)]");
        let fcode = flat(&code_only(&find));
        assert!(
            fcode.contains("header.iter().all(|b|*b==0){off+=HEADER_LEN;continue;}"),
            "the early-EoA halt survives"
        );
        assert!(
            !fcode.contains("ifheader[0]==0&&header[1]==0{"),
            "the two-byte EoA check survives"
        );
        assert!(
            fcode.contains(
                "iffound.is_some(){returnNone;}found=Some(&archive[data_off..data_end]);"
            ),
            "duplicates do not fail closed"
        );
        assert!(
            !fcode.contains("returnSome(&archive[data_off..data_end]);"),
            "the first-match early return survives"
        );
        assert!(
            fcode.trim_end().ends_with("found}"),
            "find_file does not end on the accumulated match"
        );
        // The bounds literals that honest-negative pins anchor on are
        // kept verbatim.
        assert!(
            ustar.contains("if data_end > archive.len() {"),
            "the data_end bound drifted"
        );
        assert!(
            ustar.contains("let padded = (size + 511) & !511;"),
            "the padded-advance literal drifted"
        );
    }

    // === defect-premise flips: the audit's defect needles now read
    //     healed state (expected-red upstream on the audit module).

    /// Every defect literal the audit module pinned is gone from the
    /// healed sources.
    #[test]
    fn fix_defect_needles_gone() {
        let consumer = read_anchor(CONSUMER_RS);
        let code = code_only(&consumer);
        for needle in [
            "validate_declared_grants(&parsed, RIGHTS_ALL)",
            "crate::component::validator::validate_manifest_version(version)?;",
            "_ => return Err(ManifestError::InternalInvariant),",
            "grants: crate::component::types::CapGrantSet::new(),",
            "runtime: crate::component::types::RuntimeSpec::default(),",
            "isolation: crate::component::types::IsolationPolicy::new(0),",
        ] {
            assert!(!code.contains(needle), "defect needle survives: {needle}");
        }
        let ustar = read_anchor(USTAR_RS);
        let ucode = code_only(&ustar);
        assert!(
            !ucode.contains("if header[0] == 0 && header[1] == 0 {"),
            "F-CP-7: the early-EoA check survives"
        );
    }

    // === scope + records.

    /// The lane's kernel/src diff is confined to the declared heal
    /// set; records files land inside the window too.
    #[test]
    fn fix_scope_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen"
        );
        let kernel = diff_names(&["kernel/src/"]);
        let allowed = [
            "kernel/src/component/consumer.rs",
            "kernel/src/component/validator.rs",
            "kernel/src/component/ustar.rs",
            "kernel/src/component/types/component_model.rs",
        ];
        for f in &kernel {
            assert!(
                allowed.contains(&f.as_str()),
                "kernel/src file outside the declared heal set: {f}"
            );
        }
        let audit_delta = diff_names(&[AUDIT]);
        assert!(
            audit_delta.is_empty(),
            "AUDIT_FINDINGS.md touched (integrator-owned ledger)"
        );
    }

    /// The declared records exist at HEAD: the pin file, the FIX
    /// doc, the sidecar, and the .gitignore negations.
    #[test]
    fn fix_declared_files() {
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert!(
                repo_root().join(path).exists(),
                "declared lane artifact missing: {path}"
            );
        }
        let gitignore = read_anchor(".gitignore");
        assert!(
            gitignore.contains("!kernel/logs/fix-component-parser/**/*.{log,txt}")
                || gitignore.contains("!kernel/logs/fix-component-parser/**/*.log"),
            ".gitignore lacks the fix-component-parser evidence negation"
        );
        assert!(
            gitignore.contains("!kernel/logs/solo-integration/fix-component-parser.cmd.txt"),
            ".gitignore lacks the sidecar negation"
        );
    }

    /// Bookkeeping admits: sorted MODS + sorted ROWS seat +
    /// `pub mod` at lib.rs END + TRACK-U row + ASCII.
    #[test]
    fn fix_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_fix_w25_component_parser;"),
            "MODS does not admit r_fix_w25_component_parser"
        );
        assert!(
            successor_admits("| w25-fix-component-parser |"),
            "ROWS does not admit the lane's ledger row"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_component_parser;"),
            "the END decl is missing"
        );
        // The END decl rides after the audit lane's decl.
        assert!(
            pos(&lib, "pub mod r_audit_component_parser;")
                < pos(&lib, "pub mod r_fix_w25_component_parser;"),
            "the fix decl must follow the audit decl at END"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fix-component-parser |"),
            "TRACK-U row missing"
        );
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
    }
}
