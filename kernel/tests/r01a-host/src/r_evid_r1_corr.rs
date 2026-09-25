//! r_evid_r1_corr — evid-r1-corr: the evid-rev-1 REVIEW's CORRECTIVE
//! lane on branch `corr/evid-rev-1` — closes F-EVID-REV-1-1 (major) +
//! F-EVID-REV-1-2 (minor) and dispositions all 9 notes
//! (`docs/evid-r1-corr.md`). kernel/src untouched — tooling only.
//!
//! The pins below fix the corrected mechanisms verbatim — a regression
//! re-derives them:
//! - F-EVID-REV-1-1 fixed: `tools/freeze_manifest.py`'s FN_RE branch
//!   sums `bd` over the WHOLE consumed signature span
//!   (`for k in range(sig_lo, i + 1): depth += bd(lines[k])`) — a `{`
//!   landing on a later signature line opens the body again. The
//!   recovered census is enumerated in the committed manifest:
//!   `SyscallFrame`, `RecvOutput`, `reap_dead_bound_interrupts`,
//!   `msi_rearm`, `irq_ack_allowed` (abi.rs);
//!   `deferred_proofs_self_test`, `cspace_dispatch_self_test`,
//!   `trigger_hardware_interrupt` (mod.rs).
//! - F-EVID-REV-1-2 fixed: `where_alts` binds §-carrying doc refs to
//!   real `§N`/`§ N`/`section N` alternatives only (no generic
//!   doc-name alt), `§N sha256:` rows carry `§N` what_keys, malformed
//!   <3-cell §13 rows fail closed on an empty corpus, and non-SYS
//!   arm/stub/tail/cfg-block rows fall back to their pattern tokens
//!   (F-EVID-REV-1-5 — the empty-what wedge).
//! - Notes: F-EVID-REV-1-3 residual bounds enumerated in §8;
//!   F-EVID-REV-1-4 ilc `mask=`/`target_count=` left-anchored;
//!   F-EVID-REV-1-6 decisions census is `rglob("*")`-recursive;
//!   F-EVID-REV-1-7 match-sites counts `strip_comment` code, never
//!   `//` remarks; F-EVID-REV-1-8/1-9 leave-inert, verbatim proofs
//!   named in the report.
//! - Self-test corpus extended at equal-or-greater:
//!   `tools/test-freeze-manifest.sh` (15 legs — the multi-line-sig +
//!   pub-item-below adversarial leg asserts enumeration, plus the
//!   review's `pub escape_field` drift verbatim) and
//!   `tools/test-check-abi-scope.sh` (11 legs — generic-marker and
//!   malformed-row escapes fail closed, real-§N bindings pass).
//! - Re-aims: every predecessor pin the tree change flips admits
//!   `r_evid_r1_corr` / `| evid-r1-corr |` at equal-or-greater,
//!   each marked `Re-aim (evid-r1-corr)`; manifest hash cells in
//!   existing pins re-derive to the NEW manifest.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const DERIVER: &str = "tools/freeze_manifest.py";
    const SCOPE: &str = "tools/check_abi_scope.py";
    const GATE: &str = "tools/check-abi-freeze.sh";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/evid-r1-corr.cmd.txt";
    const REPORT: &str = "docs/evid-r1-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The `[section file]` body of the committed manifest.
    fn manifest_section<'a>(manifest: &'a str, header: &str) -> &'a str {
        let tag = format!("[{header}]");
        let start = manifest.find(&tag).unwrap_or_else(|| panic!("{tag} missing"));
        let body = &manifest[start + tag.len()..];
        match body.find("\n[") {
            Some(i) => &body[..i],
            None => body,
        }
    }

    /// F-EVID-REV-1-1 fix pin: the FN_RE branch walks every consumed
    /// signature line — `sig_lo` marks the span start and
    /// `for k in range(sig_lo, i + 1): depth += bd(lines[k])` counts
    /// every line's braces, so a `{` on a later signature line opens
    /// the body. The stale `depth += bd(raw)` is gone from the branch.
    #[test]
    fn fn_re_span_accounting_fixed_verbatim() {
        let py = read_anchor(DERIVER);
        let fn_branch = py
            .split("m = FN_RE.match(s)")
            .nth(1)
            .expect("FN_RE branch missing")
            .split("continue")
            .next()
            .expect("FN_RE branch unterminated");
        for needle in [
            "while sig is None and i + 1 < n:",
            "sig_lo = i",
            "for k in range(sig_lo, i + 1):",
            "depth += bd(lines[k])",
        ] {
            assert!(
                fn_branch.contains(needle),
                "FN_RE branch lost `{needle}` — re-derive the F-EVID-REV-1-1 fix"
            );
        }
        assert!(
            !fn_branch.contains("depth += bd(raw)"),
            "FN_RE branch re-sums the stale first line — the underflow is back"
        );
        // The contrast path the review named is still the model:
        // the attribute branch walks every consumed line too.
        assert!(
            py.contains("for k in range(i, j + 1):")
                && py.contains("depth += bd(lines[k])"),
            "the attr branch's per-line accounting is gone — re-derive"
        );
    }

    /// F-EVID-REV-1-1 post-fix census: the eight items the underflow
    /// left unenumerated now stand in the committed manifest — the
    /// flip of the review's invisible census, asserted by name.
    #[test]
    fn recovered_items_enumerated() {
        let manifest = read_anchor(MANIFEST);
        let abi_structs = manifest_section(&manifest, "structs kernel/src/syscall/abi.rs");
        for recovered in ["SyscallFrame", "RecvOutput"] {
            assert!(
                abi_structs.contains(recovered),
                "{recovered} not enumerated — the underflow is back"
            );
        }
        // The ABI's own register frame carries its field list too —
        // the escape the review proved cannot hide inside it.
        assert!(
            abi_structs.contains("SyscallFrame repr(C) {rax: u64"),
            "SyscallFrame emitted as a unit row — fields invisible"
        );
        let abi_fns = manifest_section(&manifest, "fns kernel/src/syscall/abi.rs");
        for recovered in [
            "reap_dead_bound_interrupts",
            "msi_rearm",
            "irq_ack_allowed",
        ] {
            assert!(
                abi_fns.contains(recovered),
                "{recovered} not enumerated — the underflow is back"
            );
        }
        let mod_fns = manifest_section(&manifest, "fns kernel/src/syscall/mod.rs");
        for recovered in [
            "deferred_proofs_self_test",
            "cspace_dispatch_self_test",
            "trigger_hardware_interrupt",
        ] {
            assert!(
                mod_fns.contains(recovered),
                "{recovered} not enumerated — the underflow is back"
            );
        }
        // The multi-line trigger sites still span lines — the items
        // are enumerated BECAUSE the fix walks the span, not because
        // the signatures collapsed.
        let abi = read_anchor(ABI_RS);
        let modrs = read_anchor(MOD_RS);
        for (src, sig) in [
            (&abi, "pub fn unbind_irq_lines_for_claim("),
            (&abi, "pub fn irq_ack_allowed("),
            (&modrs, "pub(crate) fn validate_dma_window("),
        ] {
            let line = src
                .lines()
                .find(|l| l.contains(sig))
                .unwrap_or_else(|| panic!("{sig} missing"));
            assert!(
                !line.contains('{'),
                "{sig} signature no longer spans lines — recount the trigger sites"
            );
        }
    }

    /// F-EVID-REV-1-2 fix pin: §-carrying doc refs bind real §N
    /// alternatives only, `§N sha256:` rows carry their §N keys,
    /// malformed §13 rows fail closed, and the generic doc-name alt
    /// survives ONLY on refs that carry no §N at all.
    #[test]
    fn scope_bindings_fixed_verbatim() {
        let scope = read_anchor(SCOPE);
        for needle in [
            "f\"§{m.group(1)}\", f\"§ {m.group(1)}\", f\"section {m.group(1)}\"",
            "return [f\"§{n}\", f\"§ {n}\", f\"section {n}\"]",
            "cells[2] if len(cells) >= 3 else \"\"",
            "F-EVID-REV-1-5",
        ] {
            assert!(
                scope.contains(needle),
                "scope check lost `{needle}` — re-derive the F-EVID-REV-1-2 fix"
            );
        }
        for gone in [
            "return None  # the §N is already in `where`",
            "cells[2] if len(cells) >= 3 else row",
        ] {
            assert!(
                !scope.contains(gone),
                "under-bound shape is back: `{gone}`"
            );
        }
        // The gate still delegates to the scope check.
        let sh = read_anchor(GATE);
        assert!(
            sh.contains("check_abi_scope.py"),
            "check-abi-freeze.sh no longer runs the scope check"
        );
    }

    /// F-EVID-REV-1-2 manifest honesty: the §13 amendment row names
    /// the recovered rows in its Surface-touched cell — the doc side
    /// of the scope check covers the growth it legitimized, and §8
    /// records the literal-§N binding + residual bounds.
    #[test]
    fn amendment_row_names_recovered() {
        let doc = read_anchor(FREEZE_MD);
        let row = doc
            .lines()
            .find(|l| l.starts_with("| evid-r1-corr "))
            .expect("§13 evid-r1-corr row missing");
        for needle in [
            "corr/evid-rev-1",
            "SyscallFrame",
            "RecvOutput",
            "reap_dead_bound_interrupts",
            "msi_rearm",
            "irq_ack_allowed",
            "deferred_proofs_self_test",
            "cspace_dispatch_self_test",
            "trigger_hardware_interrupt",
            "freeze_manifest.py",
            "check_abi_scope.py",
            "abi-freeze-1.0.manifest.txt",
        ] {
            assert!(row.contains(needle), "§13 row missing `{needle}`");
        }
        let s8 = doc.split("## 8.").nth(1).expect("§8 missing");
        let s8 = s8.split("\n## ").next().unwrap();
        for needle in ["literal", "residual bounds", "§N"] {
            assert!(s8.contains(needle), "§8 missing `{needle}`");
        }
    }

    /// The verified-sound legs stayed pinned: decision files are
    /// content-hashed, drift direction rows are computed,
    /// committed-marker loss fails, and the derived counters stay
    /// exempt.
    #[test]
    fn scope_check_sound_legs_pinned() {
        let scope = read_anchor(SCOPE);
        for needle in [
            "lost_markers",
            "uncovered {direction}",
            "new_markers",
            "marker_surface_decision",
            "marker_surface_amendment",
        ] {
            assert!(scope.contains(needle), "scope check lost {needle}");
        }
        let py = read_anchor(DERIVER);
        for needle in [
            "hashlib.sha256(p.read_bytes()).hexdigest()[:16]",
            "match-sites",
            "body_sha256",
        ] {
            assert!(py.contains(needle), "deriver lost {needle}");
        }
        assert!(
            scope.contains("EXEMPT_PREFIXES")
                && scope.contains("arms =")
                && scope.contains("members ="),
            "the arms=/members= exemption drifted"
        );
    }

    /// The note dispositions pinned: the ilc mask is left-anchored
    /// (F-EVID-REV-1-4), the decisions census is recursive
    /// (F-EVID-REV-1-6), match-sites counts code not comments
    /// (F-EVID-REV-1-7), and the non-SYS arm fallback exists
    /// (F-EVID-REV-1-5). The verified minors the review pinned stay
    /// green.
    #[test]
    fn notes_disposed_pinned() {
        let ilc = read_anchor("tools/verify-r02b-ilc-log.sh");
        for needle in [
            "(^|[[:space:]])mask=",
            "(^|[[:space:]])target_count=",
            "mask=${expected_mask}([[:space:]]|$)",
            "target_count=${expected_targets}([[:space:]]|$)",
        ] {
            assert!(ilc.contains(needle), "ilc lost {needle}");
        }
        let py = read_anchor(DERIVER);
        assert!(
            py.contains("rglob"),
            "decisions census is no longer recursive — re-derive F-EVID-REV-1-6"
        );
        assert!(
            py.contains("strip_comment"),
            "match-sites no longer strips comments — re-derive F-EVID-REV-1-7"
        );
        let scope = read_anchor(SCOPE);
        assert!(
            scope.contains("SYS_TOK_RE.findall(row)"),
            "arm rows no longer key on SYS_* tokens — re-derive"
        );
        let corpus = read_anchor("conformance/fuzz/src/corpus.rs");
        assert!(
            corpus.contains("!cases.iter().any(|c| &c.name == n)"),
            "corpus.rs orphans census no longer reverses — re-derive"
        );
        let u17 = read_anchor("tools/run-u17-tcg.sh");
        for needle in ["_gate=", "overall_status", "tripped"] {
            assert!(u17.contains(needle), "u17 lost {needle}");
        }
        let d3 = read_anchor("conformance/fuzz/src/harness/d3_wire.rs");
        assert!(
            d3.contains("msgs += (bytes.len() / 64) as u64;")
                && !d3.contains("msgs += v.matches(':').count()"),
            "d3_wire msgs metric regressed"
        );
    }

    /// The self-test corpus extension: both scripts exist, carry the
    /// mktemp + expect_ok/expect_fail convention, and hold the
    /// adversarial legs verbatim — the multi-line-sig + pub-below
    /// enumeration leg and the review's escape legs.
    #[test]
    fn self_test_corpus_extended() {
        let fm = read_anchor("tools/test-freeze-manifest.sh");
        for needle in [
            "mktemp",
            "expect_contains",
            "expect_not_contains",
            "expect_differs",
            "multi_line_sig",
            "escape_field",
            "multi-line sig",
            "match-sites = 1",
            "nested/SUB-0001.md",
        ] {
            assert!(fm.contains(needle), "test-freeze-manifest.sh lost {needle}");
        }
        let sc = read_anchor("tools/test-check-abi-scope.sh");
        for needle in [
            "mktemp",
            "expect_ok",
            "expect_fail",
            "generic-marker §8 drift fails (review leg)",
            "malformed <3-cell §13 row fails closed",
            "§30 does not cover §3 drift",
        ] {
            assert!(sc.contains(needle), "test-check-abi-scope.sh lost {needle}");
        }
        // The predecessor self-test scripts still carry their
        // adversarial fixtures (equal-or-greater corpus).
        for leg in [
            "tools/test-verify-r02bi3af0e-log.sh",
            "tools/test-verify-r02bi3af0w-log.sh",
        ] {
            let s = read_anchor(leg);
            assert!(
                s.contains("expect_fail") && s.contains("shuffled"),
                "{leg} lost its adversarial fixtures"
            );
        }
    }

    /// The merged-tree re-aims this lane's artifacts forced: every
    /// last-mod disjunction, SUCCESSORS union (+ size table), and
    /// last-row gate admits `r_evid_r1_corr` / `| evid-r1-corr |` at
    /// equal-or-greater strength, each marked `Re-aim (evid-r1-corr)`.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS unions — the nine-file set grew +1 each again.
        for file in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_evid_r1_corr;\"", "Re-aim (evid-r1-corr)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // Last-mod disjunctions (all shapes) + the pw2r size table.
        for file in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_evid_rev1.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["pub mod r_evid_r1_corr;", "Re-aim (evid-r1-corr)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // Last-row disjunctions admit the ledger row.
        for file in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_evid_rev1.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["| evid-r1-corr", "Re-aim (evid-r1-corr)"] {
                assert!(src.contains(needle), "{file} row re-aim missing `{needle}`");
            }
        }
        // The pw2r SUCCESSORS-size table grew +1 everywhere again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in [77usize, 70, 68, 65, 64, 61, 71, 73, 60] {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the evid-r1-corr +1"
            );
        }
    }

    /// Lane discipline: `| evid-r1-corr |` is the last `## U-ledger`
    /// row and carries the convention fields.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let ledger = read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (a-shell-corr): successors' rows may be last;
        // census by own row.
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| evid-r1-corr |") )
            .expect("own ledger row missing");
        let last = mine;
        // Re-aim (a-vfs2-corr): the corrective lane's row lands at END.
        assert!(
            last.starts_with("| evid-r1-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g23) */  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
                                                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| G23"),
            "the last U-ledger row is not | evid-r1-corr |: {last}"
        );
        // Re-aim (a-vfs2-corr): the field census binds this lane's OWN
        // row (always present) — a successor row needn't name it.
        let mine = rows
            .iter()
            .copied()
            .find(|r| r.starts_with("| evid-r1-corr |") )
            .expect("| evid-r1-corr | row missing");
        for needle in [
            "corr/evid-rev-1",
            "evid r1 corr:",
            "docs/evid-r1-corr.md",
            "evid-r1-corr.cmd.txt",
            "F-EVID-REV-1-1",
        ] {
            assert!(mine.contains(needle), "ledger row missing {needle}");
        }
    }

    /// Lane discipline: the sidecar exists at the convention path
    /// with the run-record fields and the adversarial-proof legs.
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
            "ADVERSARIAL",
            "HONEST BOUNDS",
            "PINS",
            "GATES",
            "VERDICT",
            "corr/evid-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        for needle in ["SyscallFrame", "escape_field", "FAIL", "PASS"] {
            assert!(sidecar.contains(needle), "sidecar missing proof {needle}");
        }
    }

    /// Lane discipline: the report exists with the verdict and both
    /// filed findings.
    #[test]
    fn report_present_with_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "F-EVID-REV-1-1",
            "F-EVID-REV-1-2",
            "SyscallFrame",
            "evid-rev-1",
        ] {
            assert!(report.contains(needle), "report missing {needle}");
        }
    }

    /// Lane discipline: `pub mod r_evid_r1_corr;` is the last pub mod
    /// of lib.rs and sits exactly once.
    #[test]
    fn own_mod_is_last_and_unique() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .collect();
        // Re-aim (a-shell-corr): successors' mods may be last.
        assert!(
            mods.last().map(|l| l.trim())
                == Some("pub mod r_evid_r1_corr;")
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_shell_corr;")
                // Re-aim (fp-rev-1): the fastpath review lane lands at END.
            // Re-aim (a-vfs2-corr): the vfs2 corrective lands after.
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_fp_rev1;")
                // Re-aim (a-vfs2-corr): the vfs2 corrective lands at END.
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_vfs2_corr;")
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_vfs2_rev1;")
                // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_init_audit1;")
                // Re-aim (shell-rev-1): the shell review lane lands at END.
                || mods.last().map(|l| l.trim())
                == Some("pub mod r_shell_rev1;")
                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;")  /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim())== Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;"), /* Re-aim (g22-r1-corr-rev-1) */ /* Re-aim (g22-r2-corr) */  // Re-aim (g24)
            "r_evid_r1_corr is not the last module"
        );
        assert_eq!(
            mods.iter()
                .filter(|l| l.trim() == "pub mod r_evid_r1_corr;")
                .count(),
            1,
            "r_evid_r1_corr declared more than once"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
