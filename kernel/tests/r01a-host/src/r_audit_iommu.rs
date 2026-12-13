//! r_audit_iommu -- lane w25-audit-iommu (branch
//! w25-audit-iommu): the record-only deep static audit of
//! kernel/src/iommu/ pinned at the branch's own base
//! `18501d4b9bb220d09c57e853e5c64eb28348812a` (the
//! origin/wave1-integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: VT-d DMA translation -- domain setup (DmaDomain
//!     lifecycle, create_authorized_domain, blocked domain), table
//!     walks (SLPT map/unmap/verify + the AMD-Vi twins), attach/detach
//!     (attach_and_program_device, detach_and_deprogram, held-binding
//!     release/drain, IRTE programming + GateIrteLease provenance),
//!     invalidation ordering (flush_domain/flush_global, IEC,
//!     qi_submit_sync, InvalidatePlan scopes, the AMD command-buffer
//!     flush), DMA-domain cap wiring (map_domain_iova bdf
//!     re-validation, map_fl/unmap_fl ledgers, msi_bind_route /
//!     release_msi_route / quiesce_msi_route) and the fault drain --
//!     14 files, 9,326 lines deep-walked; cap/space.rs door callers
//!     consulted for provenance.
//!   * Verdicts: 0c / 0M / 3m / 2n -- F-IO-1 (m) enable_unit_ir
//!     commits GCMD.SIRTP/IRE before the ECAP.QI guard (IR-but-no-QI
//!     unit arms hardware remapping with an orphaned all-zero IRTE
//!     table while unit.ir stays absent); F-IO-2 (m)
//!     release_msi_route discards unprogram_msi_irte's result -- the
//!     owner verdict carries no hardware-revert verdict (failed IEC
//!     frees band slot + vector beside a possibly-stale cached
//!     route); F-IO-4 (m) the AMD-Vi map path keeps no F-DMA-5 mint
//!     journal (no parent_slot stamping, no minted-table rewind --
//!     aborted maps strand empty table pages); n-class F-IO-3 +
//!     F-IO-5 (attach-side IRTE teardown discards the unprogram
//!     result where the sibling logs residue;
//!     revoke_domain_mappings mislabels "nothing to revoke" as
//!     DomainNotFound).
//!   * Findings F-IO-1..5 in `docs/tracku/AUDIT_IOMMU.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-iommu`;
//!     `| audit-iommu |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-iommu.cmd.txt`
//!     rides the lane window. The five expected-red defect_io*
//!     test fns pin each finding's healed shape; the defect-site
//!     needle appears only inside them plus the census counter
//!     below.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_IOMMU.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_iommu.rs";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const IOMMU_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const IOMMU_AMD: &str = "kernel/src/iommu/amd_vi.rs";
    const IOMMU_INVSCOPE: &str = "kernel/src/iommu/intel_invscope.rs";
    const BASE: &str = "18501d4b9bb220d09c57e853e5c64eb28348812a";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "a3fd91caeabcf13b9cbad0c49bb7e00556529e61";

    /// The deep-walk census set (14 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/iommu/amd_encoding.rs",
        "kernel/src/iommu/amd_vi.rs",
        "kernel/src/iommu/bounds.rs",
        "kernel/src/iommu/domain.rs",
        "kernel/src/iommu/fault.rs",
        "kernel/src/iommu/intel_caps.rs",
        "kernel/src/iommu/intel_encoding.rs",
        "kernel/src/iommu/intel_invscope.rs",
        "kernel/src/iommu/intel_ir.rs",
        "kernel/src/iommu/intel_vtd.rs",
        "kernel/src/iommu/mod.rs",
        "kernel/src/iommu/scope.rs",
        "kernel/src/iommu/selftest.rs",
        "kernel/src/iommu/tables.rs",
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
            "w25-audit-iommu",
            "18501d4b9",
            "0c / 0M / 3m / 2n",
            "F-IO-1",
            "F-IO-5",
            "Honest negatives",
            "9,326",
            "Recommended fix order",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_IOMMU.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all five rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-iommu"),
            "AUDIT_FINDINGS missing ### w25-audit-iommu"
        );
        let sec = f.find("### w25-audit-iommu").expect("section");
        let tail = &f[sec..];
        for n in 1..=5 {
            let row = format!("| F-IO-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            let want = "| OPEN |";
            assert!(
                line.ends_with(want) || line.ends_with("| MERGED |"),
                "F-IO-{n} row not {want}/MERGED: {line}"
            ); /* Re-aim (merge-corr-w25-io-irte): integrator flips healed rows | MERGED | */
        }
    }

    /// Lexical recount over the 14-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 14, "scope file count drifted");
        assert_eq!(total, 9_581 /* Re-aim (lane8): 9_384 -> 9_581 */, "scope line census drifted"); /* Re-aim (merge-corr-w25-io-irte): 9_326 -> 9_384 */
    }

    /// F-IO-1 (m): `enable_unit_ir` runs `IrEnable::run(regs)` --
    /// which writes IRTA and commits GCMD.SIRTP/IRE -- BEFORE the
    /// `ecap_qi` guard, so a refused unit keeps hardware IRE latched
    /// at an orphaned all-zero IRTE table while `unit.ir` stays
    /// absent. Healed shape: the `ecap_qi` check precedes
    /// `machine.run` (refusal before any register commit).
    #[test]
    fn defect_io1_qi_gate_after_ire_commit() {
        let s = read_anchor(IOMMU_VTD);
        let f = s.find("fn enable_unit_ir").expect("fn drifted");
        let w = &s[f..s.len().min(f + 8_000)];
        let run = w.find("machine.run(regs)").expect("run drifted");
        let qi = w.find("if !ecap_qi(caps.ecap)").expect("qi drifted");
        assert!(
            qi < run,
            "F-IO-1 healed: the ECAP.QI guard precedes the SIRTP/IRE commit"
        );
    }

    /// F-IO-2 (m): `release_msi_route` discards `unprogram_msi_irte`'s
    /// result with `let _ =` -- the returned bool is the owner verdict
    /// only; a failed IEC frees the band slot (and the caller the
    /// vector) beside a possibly-stale cached route. Healed shape:
    /// the revert result folds into the verdict (or is residue-logged
    /// like the sibling arms).
    #[test]
    fn defect_io2_release_discards_revert() {
        let s = read_anchor(IOMMU_MOD);
        let f = s.find("pub fn release_msi_route").expect("fn drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        assert!(
            !w.contains("let _ = intel_vtd::unprogram_msi_irte"),
            "F-IO-2 healed: release_msi_route propagates or logs the revert result"
        );
    }

    /// F-IO-3 (n): the attach-side IRTE teardown arms discard
    /// `unprogram_device_irte` results -- `attach_gate_program_irte`'s
    /// verdict-refused arm and `unprogram_irte_for_attach` both use
    /// `let _ =` where the sibling `unprogram_irte_under_lease`
    /// serial-logs the same residue class. Healed shape: results are
    /// classified/logged.
    #[test]
    fn defect_io3_attach_teardown_discards() {
        let s = read_anchor(IOMMU_MOD);
        assert_eq!(
            s.matches("let _ = intel_vtd::unprogram_device_irte")
                .count(),
            0,
            "F-IO-3 healed: attach teardown arms classify the unprogram result"
        );
    }

    /// F-IO-4 (m): the AMD-Vi map path keeps no mint journal --
    /// `page_table_leaf` never stamps `parent_slot` into the minted
    /// record and `map_domain_range`'s failure arm never rewinds the
    /// attempt's minted intermediates (the intel_vtd.rs:856-931
    /// journal shape). Healed shape: stamped mints + a reverse
    /// all-zero free loop.
    #[test]
    fn defect_io4_amd_map_unwind_no_journal() {
        let s = read_anchor(IOMMU_AMD);
        let f = s.find("unsafe fn page_table_leaf").expect("leaf drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        assert!(
            w.contains("parent_slot"),
            "F-IO-4 healed: page_table_leaf stamps the mint's parent slot"
        );
        let m = s.find("pub fn map_domain_range").expect("map drifted");
        let w2 = &s[m..s.len().min(m + 6_000)];
        assert!(
            w2.contains("journal_start"),
            "F-IO-4 healed: map_domain_range rewinds minted tables"
        );
    }

    /// F-IO-5 (n): `revoke_domain_mappings` reports an empty-mappings
    /// domain as `DomainNotFound` -- the `self.domain(domain)?` one
    /// statement above proved presence, so the variant lies about
    /// which conjunction failed. Healed shape: `Ok(0)` or a distinct
    /// variant.
    #[test]
    fn defect_io5_revoke_empty_reports_absent() {
        let s = read_anchor(IOMMU_MOD);
        let f = s.find("fn revoke_domain_mappings").expect("fn drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        let snap = w.find("if snapshot.is_empty()").expect("snap drifted");
        let arm = &w[snap..w.len().min(snap + 300)];
        assert!(
            !arm.contains("DomainNotFound"),
            "F-IO-5 healed: the empty-mappings arm no longer reports DomainNotFound"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let v = read_anchor(IOMMU_VTD);
        let f = v.find("fn enable_unit_ir").expect("fn drifted");
        let w = &v[f..f + 8_000];
        let run = w.find("machine.run(regs)").expect("run drifted");
        let qi = w.find("if !ecap_qi(caps.ecap)").expect("qi drifted");
        assert!(qi < run, "healed shape: the QI guard precedes run"); /* Re-aim (merge-corr-w25-io-irte): F-IO-1 healed -- pin-time order was run < qi; now qi < run */
        assert!(v.contains("IrEnable::begin(true, irta, GCMD_SRTP, POLL_LIMIT)"));
        assert!(v.contains("iec_invalidate_irte(manager, unit_index, index as u16)?"));
        let m = read_anchor(IOMMU_MOD);
        assert!(m.contains(
            "intel_vtd::unprogram_msi_irte(self, route.unit_index, route.irte_index)" /* Re-aim (merge-corr-w25-io-irte): discard healed to ifletErr(err) residue-logged */
        ));
        assert_eq!(
            m.matches("let _ = intel_vtd::unprogram_device_irte")
                .count(),
            0,
            "healed: zero unprogram_device_irte discards" /* Re-aim (merge-corr-w25-io-irte): F-IO-2/3 discards healed to residue-logged */
        );
        let a = read_anchor(IOMMU_AMD);
        assert!(a.contains("manager.allocate_table_page(IommuTableKind::AmdPageTableRoot)?"));
        assert!(
            !a.contains("parent_slot"),
            "pin-time defect: no stamped mint"
        );
        assert!(
            !a.contains("journal_start"),
            "pin-time defect: no mint journal"
        );
        assert!(m.contains("return Err(IommuError::DomainNotFound);"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let m = read_anchor(IOMMU_MOD);
        for n in [
            "fn unwind_installed_range",
            "assignment_domain(bdf) != Some(domain)",
            "GateIrteLease::capture",
            "unprogram_irte_under_lease",
            "has_mappings",
            "fn attach_gate_program_irte",
            "Keyed on `(gpa, len)`",
            "fl_mappings.clear()",
        ] {
            assert!(m.contains(n), "honest-negative drifted: {n}");
        }
        let v = read_anchor(IOMMU_VTD);
        for n in [
            "encode_irte_fixed(sid, IRTE_ATTACH_VECTOR, IRTE_ATTACH_DEST)",
            "let head = qi_iqh_index(regs.read32(VT_D_IQH_REG))",
            "core::ptr::write_volatile(status, 0);",
            "InvalidatePlan::for_domain",
            "fn unprogram_device_context",
            "record.parent_slot = entry_ptr as usize;",
        ] {
            assert!(v.contains(n), "honest-negative drifted: {n}");
        }
        let a = read_anchor(IOMMU_AMD);
        for n in [
            "encode_blocked_dte",
            "AMD_DEVICE_TABLE_ENTRIES",
            "(tail + 2 * 16) % PAGE_SIZE",
        ] {
            assert!(a.contains(n), "honest-negative drifted: {n}");
        }
        let i = read_anchor(IOMMU_INVSCOPE);
        for n in ["covering_am", "PsiDegrade::NotCoverable"] {
            assert!(i.contains(n), "honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, /* Re-aim (merge-corr-w25-io-irte): +1 row */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */ /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */ /* Re-aim (w25-audit-iommu): 1_243 pre-lane +1 this row */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */ /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */ /* Re-aim (w25-audit-iommu): 1_457 pre-lane +1 this decl */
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
        assert_eq!(
            sites,
            1_562 + mine, /* Re-aim (merge-w25-audit-sched): base 1_548 -> 1_562 (+14) */
            /* Re-aim (merge-rev-corr-u31-rev1): base 1_539 -> 1_548 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_532 -> 1_539 (+7 sibling pin occurrences) */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_000,
            /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
            "kernel/src total loc"
        );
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
                    || line.starts_with("kernel/logs/audit-iommu/")
                    || line == "kernel/logs/solo-integration/audit-iommu.cmd.txt",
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
            track.contains("| audit-iommu |"),
            "TRACK-U missing | audit-iommu | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_iommu\""),
            "lib.rs MODS missing r_audit_iommu"
        );
        assert!(
            lib.contains("pub mod r_audit_iommu;"),
            "lib.rs missing END decl pub mod r_audit_iommu;"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .map(|l| l.trim() == "pub mod r_audit_iommu;" || crate::successor_admits(l));
        assert_eq!(
            last_decl,
            Some(true),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/audit-iommu/**/*.{log,txt}",
            "!kernel/logs/audit-iommu/**/*.log",
            "!kernel/logs/audit-iommu/**/*.txt",
            "!kernel/logs/solo-integration/audit-iommu.cmd.txt",
        ] {
            assert!(gi.contains(n), ".gitignore missing {n}");
        }
        let ev = anchor_path("kernel/logs/audit-iommu");
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("suite.log").exists());
        assert!(
            anchor_path("kernel/logs/solo-integration/audit-iommu.cmd.txt").exists(),
            "sidecar missing"
        );
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-iommu/census.txt",
            "kernel/logs/audit-iommu/sites.txt",
            "kernel/logs/audit-iommu/suite.log",
            "kernel/logs/solo-integration/audit-iommu.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
