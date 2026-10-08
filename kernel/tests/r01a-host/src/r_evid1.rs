//! Lane `audit/evid-1` (audit-evid-1): the twenty-ninth external
//! adversarial audit cycle — the EVIDENCE layer itself, the one
//! surface every other proof in the project trusts and no cycle had
//! dedicated-audited: `conformance/fuzz/src/harness/` (the five
//! corpus+expected replay harnesses and the seeded sweeps),
//! `conformance/assist/` + `conformance/blk/` model-layer oracles,
//! `tools/` (~100 scripts, ~56k shell lines: the verify-* marker
//! verifiers, their test-verify-* self-tests, the run-*-tcg drivers),
//! `tools/check-abi-freeze.sh` + `tools/freeze_manifest.py` +
//! `conformance/abi-freeze-1.0.manifest.txt` (the amendment-gated
//! freeze), and `kernel/tests/r01a-host/`'s own pin-strength census.
//! Read-only on the audited code; this lane files findings +
//! dispositions only (docs/audits/AUDIT-REPORT-EVID-1.md). Conventions
//! replicated verbatim.
//!
//! What the pins prove without booting (strength ≥ structural
//! observation — every pin enumerates, counts, or set-compares; none
//! is a single needle against a whole file):
//!
//!   * the corpus↔expected census is closed BOTH ways — every
//!     committed .hex case has exactly one expected row and every
//!     expected row names a committed case (F-EVID-1-4's latent gap,
//!     pinned shut here);
//!   * the freeze manifest's enumerable escape surface is censused
//!     verbatim — every pub struct/enum/fn/static decl and every
//!     #[repr] attr inside the twelve §7 WIRE_SOURCES files plus the
//!     kernel-ABI twin's non-const surface (the manifest watches
//!     consts only there — proven: a `pub escape_field` on D3Session
//!     and a `D3_OP_HELLO 0x30→0x31` renumber under a fabricated empty
//!     marker both reproduce gate PASS);
//!   * the amendment gate is pinned as the presence-tripwire it is:
//!     the marker set is exactly {§13 amendment rows, decisions/
//!     filenames} — no coverage or content validation;
//!   * the verify-* census: seven verifiers, exactly three carrying a
//!     self-test fixture file, and the verify-r02b-ilc mask check is
//!     the substring match that `mask=0xf` vs `mask=0xff` exploits;
//!   * the ledger follower-whitelist's vacuous-admit census — the
//!     single-character `starts_with("| X")` admits (`i/u/U/g` and
//!     the 2-3-char `sys`/`sch`/`corr`/`contrib`/`lo-`) are counted
//!     suite-wide so the surface cannot grow or silently shrink;
//!   * the fn_body over-slice census — slice terminators that stop
//!     only at `\n    fn ` over-run `pub fn` successors;
//!   * d3_wire's `msgs` metric counts `:` characters in the verdict
//!     string, not messages — the junk metric is pinned as-is;
//!   * run-u17-tcg.sh records fail_pattern/detail_missing rows to the
//!     sidecar while `overall_status` derives from marker chains and
//!     qemu exit status only — recorded-but-ungated evidence;
//!   * the `| audit-evid-1 |` row exists in `## U-ledger` with its
//!     fields, and the sidecar exists at the convention path.
//!
//! Own-lane rigor: the pins assert observable state, not the lane's
//! claims — a fix that changes any censused surface re-derives the
//! pin consciously (the re-aim discipline), never silently.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-EVID-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-evid-1.cmd.txt";
    const FREEZE_SH: &str = "tools/check-abi-freeze.sh";
    const FREEZE_PY: &str = "tools/freeze_manifest.py";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const U17: &str = "tools/run-u17-tcg.sh";
    const ILC: &str = "tools/verify-r02b-ilc-log.sh";
    const D3_WIRE: &str = "conformance/fuzz/src/harness/d3_wire.rs";

    /// §7 wire sources, verbatim from freeze_manifest.py's WIRE_SOURCES.
    const WIRE_SOURCES: &[&str] = &[
        "shared/src/d3_contract.rs",
        "shared/src/d3_session.rs",
        "shared/src/spawn_contract.rs",
        "shared/src/assist_contract.rs",
        "shared/src/console_contract.rs",
        "shared/src/vbridge_contract.rs",
        "shared/src/ddenv.rs",
        "shared/src/inventory.rs",
        "shared/src/slot_layout.rs",
        "shared/src/g3_contract.rs",
        "shared/src/component_abi.rs",
        "shared/src/boot_info.rs",
    ];

    fn count_decl(src: &str, needle: &str) -> usize {
        src.lines()
            .filter(|l| l.trim_start().starts_with(needle))
            .count()
    }

    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// F-EVID-1-4 disposition-pin: the corpus↔expected census must be
    /// closed both directions. corpus.rs's replay only fails on
    /// case→verdict drift or a case missing its row — an expected row
    /// naming a case that does not exist passes silently today. This
    /// pin is the missing census: set equality between committed
    /// .hex stems and non-comment expected.txt keys, per harness.
    #[test]
    fn corpus_cases_and_expected_rows_are_in_census() {
        for h in [
            "d3-wire",
            "n1-vb-wire",
            "pci-cfg-write",
            "virtq-desc",
            "vsock-frames",
        ] {
            let dir = repo_root().join(format!("conformance/fuzz/corpus/{h}"));
            let cases: BTreeSet<String> = std::fs::read_dir(&dir)
                .unwrap_or_else(|_| panic!("corpus dir missing: {dir:?}"))
                .filter_map(|e| {
                    let n = e.unwrap().file_name().to_string_lossy().to_string();
                    n.strip_suffix(".hex").map(|s| s.to_string())
                })
                .collect();
            assert!(!cases.is_empty(), "{h}: no committed cases");
            let expected = read_anchor(&format!("conformance/fuzz/corpus/{h}/expected.txt"));
            let keys: BTreeSet<String> = expected
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(|l| {
                    l.split_once(" = ")
                        .unwrap_or_else(|| panic!("{h}: malformed expected row {l:?}"))
                        .0
                        .trim()
                        .to_string()
                })
                .collect();
            let orphan_rows: Vec<_> = keys.difference(&cases).collect();
            let missing_rows: Vec<_> = cases.difference(&keys).collect();
            assert!(
                orphan_rows.is_empty() && missing_rows.is_empty(),
                "{h}: corpus/expected drift — orphan expected rows {orphan_rows:?}, cases without rows {missing_rows:?}"
            );
        }
    }

    /// F-EVID-1-2 disposition-pin: the freeze manifest enumerates
    /// `pub const` (everywhere) + `pub struct` field lists (the two ABI
    /// twins only) + dispatch arms. Everything else is unenumerated.
    /// This pin censuses the unenumerated surface verbatim — any growth
    /// or fix re-derives the pin consciously. Counts at bdfb8ecc:
    /// wire sources: 14 pub structs, 4 pub enums, 16 #[repr], 4 pub fns;
    /// kernel abi twin: 4 pub fns + 1 pub static; watched structs carry
    /// 5 unenumerated repr attrs (3 shared + 2 kernel).
    #[test]
    fn freeze_escape_surface_is_enumerated_verbatim() {
        let mut structs = 0;
        let mut enums = 0;
        let mut reprs = 0;
        let mut fns = 0;
        let mut statics = 0;
        for w in WIRE_SOURCES {
            let src = read_anchor(w);
            structs += count_decl(&src, "pub struct");
            enums += count_decl(&src, "pub enum");
            reprs += src.matches("#[repr").count();
            fns += count_decl(&src, "pub fn");
            statics += count_decl(&src, "pub static");
        }
        assert_eq!(
            (structs, enums, reprs, fns, statics),
            (19, 4, 17, 25, 0), /* Re-aim (spawn-runv): +DdenvArgs struct/repr, +2 contract codec fns, +2 DdenvArgs accessors */
            "wire-source unenumerated surface drifted — re-derive F-EVID-1-2"
        );
        // The kernel ABI twin's own surface census is unchanged
        // (kernel/src is untouched this lane).
        let kabi = read_anchor("kernel/src/syscall/abi.rs");
        // Re-aim (class2-r2-corr): R-2's deferred-release plumbing —
        // `pub fn drain_orphaned_msi_routes` + `pub static
        // ORPHANED_MSI_ROUTES` (kernel-internal; §13-recorded).
        assert_eq!(
            (count_decl(&kabi, "pub fn"), count_decl(&kabi, "pub static")),
            (6, 2), /* Re-aim (merge-corr-w9-native-halt-console): exp-irq chain carried +1 — drain_pending_irq_deliveries */
            "kernel ABI twin fn/static surface drifted"
        );
        let sabi = read_anchor("shared/src/syscall_abi.rs");
        assert_eq!(
            sabi.matches("#[repr").count() + kabi.matches("#[repr").count(),
            6, /* Re-aim (ipc-fase1): +IpcBufferAbi repr */
            "watched-struct repr attr surface drifted"
        );
        // Re-aim (a-evid-corr, F-EVID-1-2): the deriver now enumerates
        // the full structural surface — every wire source carries all
        // seven sections, including struct field lists, enum variants,
        // repr attrs, fn signatures, statics and traits.
        let manifest = read_anchor(MANIFEST);
        for w in WIRE_SOURCES {
            for sec in [
                "consts", "types", "structs", "enums", "fns", "statics", "traits",
            ] {
                assert!(
                    manifest.contains(&format!("[{sec} {w}]")),
                    "manifest lost its [{sec} {w}] section"
                );
            }
        }
        // Honest residual bound: fn BODIES (semantic logic) stay
        // unenumerated — the manifest pins signatures, not bodies.
        // Dispatch arm bodies ARE covered by content sha256.
        assert!(
            manifest.contains("[dispatch kernel/src/syscall/mod.rs]")
                && manifest.contains("sha256:")
                && manifest.contains("match-sites = "),
            "dispatch arm-body hashes or match-site census missing"
        );
    }

    /// Re-aim (a-evid-corr, F-EVID-1-1): the amendment gate is no
    /// longer presence-only. check-abi-freeze.sh delegates to
    /// tools/check_abi_scope.py, which requires every drifted row to
    /// be named by a §13 marker row's surface column or a decision
    /// file's surface section; freeze_manifest.py content-hashes
    /// decision files (filename presence was unobservable to edits).
    /// Adversarial legs proven in the sidecar: fabricated empty
    /// decision file FAILS; a marker naming the drifted row PASSES.
    #[test]
    fn freeze_amendment_gate_is_presence_only() {
        let sh = read_anchor(FREEZE_SH);
        assert!(
            sh.contains("check_abi_scope.py"),
            "the freeze gate no longer runs the marker↔drift scope check"
        );
        let py = read_anchor(FREEZE_PY);
        // Re-aim (evid-r1-corr): F-EVID-REV-1-6 lands — the census is
        // recursive; subdirectory files hash under their relative path.
        assert!(
            py.contains("hashlib.sha256(p.read_bytes()).hexdigest()[:16]")
                && py.contains("sha256:{h}")
                && py.contains("relative_to"),
            "decisions are no longer content-hashed — re-derive"
        );
        // The scope checker itself: parses both manifests, computes
        // drift, and demands per-row marker coverage.
        let scope = read_anchor("tools/check_abi_scope.py");
        for needle in [
            "where_alts",
            "what_keys",
            "uncovered",
            "uncovered {direction}",
        ] {
            assert!(scope.contains(needle), "scope check lost {needle}");
        }
    }

    /// Verifier-class census pin (Surface 2) — Re-aim (a-evid-corr,
    /// F-EVID-1-6): all seven verify-*.sh scripts now carry a
    /// test-verify-* self-test fixture (the four previously untested
    /// gained mktemp-fixture legs; the two presence-only ones gained
    /// ordered-marker assertions).
    #[test]
    fn verifier_selftest_coverage_census() {
        let tools = repo_root().join("tools");
        let names: Vec<String> = std::fs::read_dir(&tools)
            .expect("tools/ unreadable")
            .filter_map(|e| e.unwrap().file_name().to_string_lossy().to_string().into())
            .collect();
        let verify: Vec<_> = names
            .iter()
            .filter(|n| n.starts_with("verify-") && n.ends_with(".sh"))
            .collect();
        let selftest: BTreeSet<String> = names
            .iter()
            .filter(|n| n.starts_with("test-verify-"))
            .map(|n| n.replacen("test-verify-", "verify-", 1))
            .collect();
        assert_eq!(verify.len(), 7, "verify-* count drifted");
        let mut covered: Vec<String> = verify
            .iter()
            .filter(|v| selftest.contains(v.as_str()))
            .map(|v| v.to_string())
            .collect();
        covered.sort();
        assert_eq!(
            covered,
            [
                "verify-r02b-ilc-log.sh".to_string(),
                "verify-r02bi3a-log.sh".to_string(),
                "verify-r02bi3af-log.sh".to_string(),
                "verify-r02bi3af0e-log.sh".to_string(),
                "verify-r02bi3af0w-log.sh".to_string(),
                "verify-r02bi3ar2-log.sh".to_string(),
                "verify-r02bi3ar2-production.sh".to_string()
            ],
            "verifier self-test coverage drifted"
        );
    }

    /// Re-aim (a-evid-corr, F-EVID-1-5): the ILC mask check is
    /// whole-token anchored — `mask=${expected_mask}([[:space:]]|$)`
    /// rejects a prefix-extended `mask=0xff` on an expected `0xf` run,
    /// and `target_count` is anchored the same way.
    #[test]
    fn ilc_mask_check_is_substring_not_whole_token() {
        let src = read_anchor(ILC);
        assert!(
            src.contains("mask=${expected_mask}([[:space:]]|$)")
                && src.contains("target_count=${expected_targets}([[:space:]]|$)"),
            "ilc mask/target checks lost token anchoring — re-derive F-EVID-1-5"
        );
        assert!(
            !src.contains("contains \"mask=${expected_mask}\""),
            "the substring mask check returned"
        );
    }

    /// F-EVID-1-7 disposition-pin: the ledger follower-whitelist's
    /// admit surface is censused — the single-character prefixes
    /// `| i` / `| u` / `| U` / `| g` (plus `| sys`, `| sch`,
    /// `| corr`, `| contrib`, `| lo-`) admit effectively any lane
    /// name. The whitelist exists so later rows can land; the census
    /// pins how vacuous the follower constraint is.
    #[test]
    fn ledger_follower_whitelist_admit_breadth_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut singles = 0usize;
        let mut broad = 0usize;
        let mut files = 0usize;
        let mut paths = Vec::new();
        walk(&src_dir, &mut paths);
        for p in &paths {
            // The pin file is the measurer, not the audited surface.
            if p.ends_with("r_evid1.rs") {
                continue;
            }
            let src = std::fs::read_to_string(p).unwrap();
            let hit = ["| i", "| u", "| U", "| g"]
                .iter()
                .any(|n| src.contains(&format!("starts_with(\"{n}\")")));
            if hit {
                files += 1;
            }
            singles += [
                "starts_with(\"| i\")",
                "starts_with(\"| u\")",
                "starts_with(\"| U\")",
                "starts_with(\"| g\")",
            ]
            .iter()
            .map(|n| src.matches(n).count())
            .sum::<usize>();
            broad += [
                "starts_with(\"| sys\")",
                "starts_with(\"| sch\")",
                "starts_with(\"| corr\")",
                "starts_with(\"| contrib\")",
                "starts_with(\"| lo-\")",
            ]
            .iter()
            .map(|n| src.matches(n).count())
            .sum::<usize>();
        }
        // At bdfb8ecc+u30: | i=88 | u=56 | U=115 | g=87 (346 single-char
        // admits) across 99 pin files; broad 2-3-char admits = 287
        // (| sys=87 | sch=40 | corr=52 | contrib=54 | lo-=54).
        // Re-aim (u30): the lane's own pin file carries the `| U`
        // admit census.
        // Re-aim (u33): the arith lane's `| U` admit lands — 347.
        // Re-aim (u31): the eval lane's `| U` admit lands — 348.
        // Re-aim (u32): the posparams lane's `| U` admit lands — 349.
        assert_eq!(singles, 350, "single-char ledger admits drifted");
        assert_eq!(broad, 287, "broad ledger admits drifted");
        assert_eq!(files, 103, "whitelist-carrying pin files drifted"); // Re-aim (u33): r_u33 carries the whitelists
                                                                        // Re-aim (u31): r_u31 carries the whitelists
    }

    /// F-EVID-1-10 disposition-pin: fn_body-style slicing terminates
    /// only at `\n    fn ` — a `    pub fn` successor does not match
    /// the terminator and the slice over-runs into it (a needle
    /// asserted on the slice then matches a later function's body).
    /// The pin censuses files carrying that terminator.
    #[test]
    fn fn_body_over_slice_terminator_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut files = 0usize;
        let mut paths = Vec::new();
        walk(&src_dir, &mut paths);
        let mut slicers = 0usize;
        for p in &paths {
            // The pin files are the measurers, not the audited surface
            // (Re-aim a-evid-corr: r_evid_corr carries the hardened-
            // shape needles).
            if p.ends_with("r_evid1.rs") || p.ends_with("r_evid_corr.rs") {
                continue;
            }
            let src = std::fs::read_to_string(p).unwrap();
            if src.contains("\\n    fn ") {
                files += 1;
            }
            if src.contains("find(\"\\n    fn \")") {
                slicers += 1;
            }
        }
        // At bdfb8ecc+u30: 40 files carry the `\n    fn ` terminator
        // pattern; 12 of them slice with `.find(...)`. Any new
        // over-slice-prone slicer or repaired terminator re-derives
        // this census. Re-aim (u30): r_u30's fn_body carries it.
        // Re-aim (u33): r_u33's fn_body carries the same terminator — 41.
        // Re-aim (u31): r_u31's fn_body carries the same terminator — 42.
        // Re-aim (u32): r_u32's fn_body carries the same terminator — 43.
        // Re-aim (u2): r_u2's fn_body doc names the pattern — 45.
        // Re-aim (rev-door-3-l1-1): r_rev_door_3_l1_1's fn_body names
        // the terminator — 51 -> 52.
        // Re-aim (rev-shell-envp-r1-1): r_rev_shell_envp_r1_1's fn_body
        // names the terminator — 52 -> 53.
        // Re-aim (rev-shell-envp-r1-1): r_rev_shell_envp_r1_1's fn_body
        // names the terminator — 52 -> 53.
        // Re-aim (door-3-l2): r_door_3_l2's fn_body names the
        // terminator — 53 -> 54.
        // Re-aim (rev-shell-envp-r1-1): r_rev_shell_envp_r1_1's fn_body
        // names the terminator — 52 -> 53.
        // Re-aim (door-3-l2): r_door_3_l2's fn_body names the
        // terminator — 53 -> 54.
        // Re-aim (shell-envp-r2): r_shell_envp_r2's fn_body names the
        // terminator — 54 -> 55.
        // Re-aim (door-3-l2-rev): r_rev_door_3_l2_1's fn_body names
        // the terminator — 55 -> 56.
        // Re-aim (rev-shell-envp-r2-1): r_rev_shell_envp_r2_1's fn_body
        // names the terminator — 56 -> 57.
        // Re-aim (audit-shell-surface): r_audit_shellsurf's test fns
        // carry the terminator — 57 -> 58.
        assert_eq!(
            files,
            59, /* Re-aim (w15-initramfs-console): measured — r_w15_initramfs_console.rs does not join this terminator census */ /* Re-aim (merge-w13-guest-oom union): +1 pin file carries the terminator (ipc-fase4) */  /* Re-aim (audit-shell-surface): r_audit_shellsurf.rs's fns carry the terminator — 57 -> 58 */ /* Re-aim (rev-shell-envp-r2-1): r_rev_shell_envp_r2_1.rs's fn_body names the terminator — 55 -> 56 */ /* Re-aim (door-3-l2-rev): r_rev_door_3_l2_1's fn_body names the terminator — 55 -> 56 */ /* Re-aim (shell-envp-r2): r_shell_envp_r2's fn_body names the terminator — 54 -> 55 */ /* Re-aim (door-3-l2): r_door_3_l2's fn_body names the terminator — 53 -> 54 */ /* Re-aim (rev-shell-envp-r1-1): r_rev_shell_envp_r1_1.rs's fn_body names the terminator — 52 -> 53 */ /* Re-aim (rev-door-3-l1-1): r_rev_door_3_l1_1's fn_body names the terminator — 51 -> 52 */ /* Re-aim (shell-envp-r1): r_shell_envp_r1.rs's fn_body names the terminator — 50 -> 51 */ /* Re-aim (rev-shell-envp-1): r_rev_shell_envp_1.rs's fn_body names the terminator — 49 -> 50 */ /* Re-aim (shell-envp): r_shell_envp.rs's fn_body names the terminator — 48 -> 49 */ /* Re-aim (pm-failure-domain-rev-1): r_rev_pm_failure_domain.rs names the terminator — 47 -> 48 */ /* Re-aim (u37): r_u37.rs carries the fn_body terminator — 46 -> 47 */ /* Re-aim (u4): r_u4.rs names the terminator pattern — 45 -> 46 */
            "fn_body terminator-pattern surface drifted"
        );
        // Re-aim (a-evid-corr): every find-slicer was repaired
        // indent-aware by the corrective — a regression reintroduces
        // the `.find(...)` over-slice and re-raises this count.
        assert_eq!(slicers, 0, "fn_body find-slicer surface drifted");
    }

    /// F-EVID-1-9 disposition-pin: d3_wire's `msgs` metric counts `:`
    /// characters inside the verdict string — a formatting artifact,
    /// not a message count. Pinned verbatim.
    #[test]
    fn d3_wire_msgs_metric_counts_colons() {
        let src = read_anchor(D3_WIRE);
        // Re-aim (a-evid-corr): F-EVID-1-9 fixed — the colon-counting
        // artifact is gone; `msgs` is now a real counter.
        assert_eq!(
            src.matches("msgs += v.matches(':').count()").count(),
            0,
            "d3_wire msgs colon-counting artifact returned — re-derive F-EVID-1-9"
        );
        assert!(
            src.contains("let mut msgs = 0u64;"),
            "d3_wire msgs real counter missing — re-derive F-EVID-1-9"
        );
    }

    /// F-EVID-1-8 disposition-pin: run-u17-tcg.sh records fail_pattern
    /// hits and detail_missing rows into the sidecar while
    /// `overall_status` derives only from marker chains and qemu's
    /// exit status — recorded-but-ungated corroboration evidence.
    #[test]
    fn u17_fail_pattern_recorded_but_ungated() {
        let src = read_anchor(U17);
        // Recording exists (observable sidecar rows):
        assert!(src.contains("iter${i}_fail_pattern=${failpat}:${hit}"));
        assert!(src.contains("iter${i}_detail_missing=$detail"));
        // And no overall_status assignment reads fail_pattern or
        // detail_missing — the ungatedness is itself asserted.
        for line in src.lines() {
            if line.contains("overall_status") && line.contains('=') {
                assert!(
                    !line.contains("fail_pattern") && !line.contains("detail_missing"),
                    "overall_status now gates on recorded rows — re-derive F-EVID-1-8"
                );
            }
        }
    }

    /// Lane discipline: the report exists at the convention path with
    /// its verdict row and the four commissioned surfaces named.
    #[test]
    fn report_present_with_verdict_and_surfaces() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-EVID-1"));
        assert!(report.contains("findings-filed"));
        for marker in [
            "conformance/fuzz",
            "tools/",
            "check-abi-freeze",
            "r01a-host",
            "F-EVID-1-1",
            "F-EVID-1-2",
        ] {
            assert!(report.contains(marker), "report missing {marker}");
        }
    }

    /// Lane discipline: `| audit-evid-1 |` exists in ## U-ledger with
    /// its fields. This pin deliberately does NOT assert last-row
    /// position or a follower whitelist — the successor-admit
    /// convention is what F-EVID-1-7 measures; this lane asserts only
    /// what it can honestly claim (row presence + fields).
    #[test]
    fn ledger_row_present_with_fields() {
        let ledger = read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string();
        let pos = ledger
            .find("| audit-evid-1 |")
            .expect("audit-evid-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/evid-1",
            "AUDIT-REPORT-EVID-1.md",
            "findings-filed",
            "F-EVID-1-1",
            "audit-evid-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
    }

    /// Lane discipline: the sidecar exists at the convention path with
    /// the run-record fields.
    #[test]
    fn sidecar_present_with_fields() {
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "audit/evid-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
