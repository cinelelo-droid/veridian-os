//! CORRECTIVE leg -- lane `corr-w25-io-irte` healing three of the
//! five OPEN findings minted by the record-only deep static audit
//! `w25-audit-iommu` (verdict `0c / 0M / 3m / 2n`, report
//! `docs/tracku/AUDIT_IOMMU.md`, merge `ac73c9c31` = PR #831). The
//! lane rides on the `wave1/integration` tip `c5fe9808c` (the audit
//! merge tip resumed by the integrator after rev-corr-u31-rev1 +
//! w25-audit-sched landed records-only). The armed defect asserts
//! `defect_io1`/`defect_io2`/`defect_io3` in
//! `kernel/tests/r01a-host/src/r_audit_iommu.rs` name the healed
//! states and flip green via the real literals -- this module
//! re-derives them host-side. F-IO-4 (AMD-Vi mint journal) and
//! F-IO-5 (`revoke_domain_mappings` empty-mappings mislabel) are out
//! of this lane's scope -- their defect pins stay armed red for the
//! next corrective lane. Zero edits to the audit pin, every frozen
//! sibling pin, the audit doc's frozen content (append-only
//! addendum), and every other surface inside the lane window; the
//! three healed ledger rows are updated in place (assignee cell
//! only -- status stays `| OPEN |` for the integrator flip).
//!
//! Findings + closures:
//!
//!  F-IO-1 (m) -- `enable_unit_ir` ran `IrEnable::run(regs)` --
//!     the IRTA store + GCMD.SIRTP/IRE commit -- BEFORE the
//!     `ecap_qi` capability gate, so an IR-but-no-QI unit armed
//!     hardware interrupt remapping at an orphaned all-zero IRTE
//!     table while `unit.ir` stayed absent. CLOSED: the
//!     `if !ecap_qi(caps.ecap)` refusal now runs directly after the
//!     `interrupt_remap` early-`Ok(None)` and before the table
//!     allocation, `IrEnable::begin` and `machine.run` -- a no-QI
//!     unit never allocates, never arms, never mints the table's
//!     pages.
//!  F-IO-2 (m) -- `release_msi_route` discarded
//!     `unprogram_msi_irte`'s result with `let _ =`: the owner
//!     verdict carried no hardware-revert verdict, so a failed
//!     index-selective IEC freed the band slot (and the door the
//!     vector) beside a possibly-stale cached route. CLOSED: the
//!     revert result folds into the verdict -- `Err` serial-logs
//!     the residue and the release returns `false` (the caller
//!     then refuses the vector free, the fail-closed direction);
//!     the band slot still frees so a re-mint re-writes and
//!     re-invalidates the slot, self-healing the cached line.
//!  F-IO-3 (n) -- the attach-side IRTE teardown arms
//!     (`attach_gate_program_irte`'s verdict-refused arm and
//!     `unprogram_irte_for_attach`'s tail) discarded
//!     `unprogram_device_irte` results where the sibling
//!     `unprogram_irte_under_lease` serial-logs the same residue
//!     class. CLOSED: both arms classify the result -- `if let
//!     Err(err)` serial-logs `gate refusal residue` / `attach
//!     unwind residue`; zero `let _ =` discards of
//!     `unprogram_device_irte` remain in mod.rs.
//!
//! SWEEP (same miss class): every `let _ =` in the three iommu
//!     scope files (mod.rs, intel_vtd.rs, amd_vi.rs) was
//!     enumerated -- none discards an unprogram/invalidation
//!     verdict (the survivors are domain probes, bounded pushes,
//!     silenced params and the advisory smoke-leg flush; honest
//!     negatives, verbatim in the corr doc).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_io_irte.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `merge_base(LANE_FORK, LANE_HEAD)..LANE_HEAD`,
    /// never a moving HEAD. Frozen to this lane's records-commit
    /// sha at the freeze commit.
    const LANE_HEAD: &str = "39513fc900c7b5446bb61d81275d321f2be7c9e4";
    /// The integration tip the lane was resumed on --
    /// `wave1/integration` = `c5fe9808c` (already carrying the
    /// w25-audit-iommu merge, plus rev-corr-u31-rev1 and
    /// w25-audit-sched, both records-only for kernel/src).
    const LANE_FORK: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";
    /// The healed production files -- the only kernel/src bytes
    /// this lane's window may touch.
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const IOMMU_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    /// Third iommu file the discard sweep covers (untouched).
    const IOMMU_AMD: &str = "kernel/src/iommu/amd_vi.rs";
    /// Frozen pin surfaces: the audit pin carrying the armed defect
    /// asserts + the sibling pin whose flattened `let _ =` teardown
    /// literals assert the defected shape.
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_iommu.rs";
    const R34_6_PIN: &str = "kernel/tests/r01a-host/src/r34_6.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IOMMU.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IO_IRTE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-io-irte";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-io-irte";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-io-irte";
    /// The finding ids this lane closes.
    const FINDINGS: &[&str] = &["F-IO-1", "F-IO-2", "F-IO-3"];
    /// The armed defect-pin names (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_IO1: &str = "defect_io1_qi_gate_after_ire_commit";
    const PIN_IO2: &str = "defect_io2_release_discards_revert";
    const PIN_IO3: &str = "defect_io3_attach_teardown_discards";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent) --
    /// the same `pos` the armed defect pins run.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The r34_6 whitespace-stripped shape -- sibling pins needle
    /// flattened literals.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the census pins assert.
    fn wc_loc(path: &Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// `git diff --name-only <a>...<LANE_HEAD>` filtered to `prefix`
    /// -- the lane window is literal, per contract.
    fn diff_names(a: &str, prefix: &str) -> Vec<String> {
        git(&["diff", "--name-only", &format!("{a}...{LANE_HEAD}")])
            .lines()
            .filter(|l| l.starts_with(prefix))
            .map(str::to_owned)
            .collect()
    }

    /// `git merge-base <a> <b>` -- the window's literal fork point.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim_end().to_string()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// F-IO-1/2/3 healed: the armed defect pins' own parses land on
    /// the healed literals -- the QI refusal now precedes the whole
    /// IRE commit sequence; the release folds the revert verdict
    /// into its owner verdict with the sibling-style residue log;
    /// zero `let _ =` discards of the attach IRTE teardown remain.
    /// The frozen audit pin's needles are verbatim (the flip rides
    /// real literals, never edited asserts).
    #[test]
    fn healed_shapes_rederived() {
        let v = read_anchor(IOMMU_VTD);
        let f = v.find("fn enable_unit_ir").expect("fn drifted");
        let w = &v[f..v.len().min(f + 8_000)];
        // The defect pin's own ordering assertion now holds, and the
        // gate sits above the WHOLE commit sequence: IR capability
        // early-Ok -> QI refusal -> table sizing -> allocation ->
        // IrEnable::begin -> machine.run (SIRTP/IRE commit).
        let ir_cap = w
            .find("if !caps.caps.interrupt_remap")
            .expect("ir cap drifted");
        let qi = w.find("if !ecap_qi(caps.ecap)").expect("qi drifted");
        let size = w.find("ir_table_size_sel").expect("sizing drifted");
        let alloc = w.find("allocate_table_block").expect("alloc drifted");
        let begin = w.find("IrEnable::begin").expect("begin drifted");
        let run = w.find("machine.run(regs)").expect("run drifted");
        assert!(
            ir_cap < qi && qi < size && size < alloc && alloc < begin && begin < run,
            "F-IO-1: the QI refusal must precede allocation and the IRE commit"
        );
        // The refusal genuinely returns before any register commit.
        let refused = w[qi..]
            .find("return Err(IommuError::UnsafeToEnable)")
            .map(|p| qi + p)
            .expect("QI refusal arm missing");
        assert!(refused < size, "QI refusal arm must return before sizing");

        let m = read_anchor(IOMMU_MOD);
        let f = m.find("pub fn release_msi_route").expect("fn drifted");
        let w = &m[f..m.len().min(f + 4_000)];
        let w = &w[..w.find("\n    }\n").unwrap_or(w.len())];
        // The defect pin's own absence assertion now holds.
        assert!(
            !w.contains("let _ = intel_vtd::unprogram_msi_irte"),
            "F-IO-2: release_msi_route still discards the revert"
        );
        // The owner verdict shape frozen pins rely on is kept, and
        // the revert result now folds into it.
        assert!(w.contains("-> bool"), "release verdict lost -> bool");
        let check = w.find("unit.irte_band.owner(route.irte_index)").unwrap();
        let unprog = w.find("intel_vtd::unprogram_msi_irte").unwrap();
        let resid = w.find("route release residue").unwrap();
        let arm_ret = w.rfind("return false").unwrap();
        let happy_free = w.rfind("unit.irte_band.free(route.irte_index)").unwrap();
        assert!(
            check < unprog && unprog < resid && resid < arm_ret && arm_ret < happy_free,
            "F-IO-2: owner check -> revert -> residue log -> false -> happy free"
        );
        assert!(
            w.contains("if let Err(err) ="),
            "revert result unclassified"
        );

        // F-IO-3: zero `let _ =` discards of unprogram_device_irte in
        // mod.rs; both healed arms classify like the under-lease
        // sibling (three classified call sites total).
        assert_eq!(
            m.matches("let _ = intel_vtd::unprogram_device_irte")
                .count(),
            0,
            "F-IO-3: an attach teardown arm still discards the result"
        );
        assert_eq!(
            m.matches("intel_vtd::unprogram_device_irte").count(),
            3,
            "the three attach-side teardown call sites drifted"
        );
        assert!(m.contains("gate refusal residue: IRTE teardown"));
        assert!(m.contains("attach unwind residue: IRTE teardown"));
        assert!(
            m.contains("if!lease.slot_preexisted(){") || m.contains("if !lease.slot_preexisted()")
        );
        // The gate arm still returns UnsafeToEnable after teardown.
        let gate = m.find("fn attach_gate_program_irte").unwrap();
        let g = &m[gate..gate + 4_000];
        assert!(g.contains("Err(IommuError::UnsafeToEnable)"));

        // The frozen audit pin was never edited: its own needles are
        // still verbatim, so each flip is via the real literal.
        let ap = read_anchor(AUDIT_PIN);
        for needle in [
            PIN_IO1,
            PIN_IO2,
            PIN_IO3,
            "machine.run(regs)",
            "if !ecap_qi(caps.ecap)",
            "let _ = intel_vtd::unprogram_msi_irte",
            "let _ = intel_vtd::unprogram_device_irte",
            "pub fn release_msi_route",
        ] {
            assert!(ap.contains(needle), "frozen audit pin lost {needle}");
        }
        for pin in [AUDIT_PIN, R34_6_PIN] {
            assert!(
                !read_anchor(pin).contains(&format!("Re-aim ({MARK})")),
                "frozen pin {pin} carries this lane's re-aim tag"
            );
        }
        // The lane's provenance mark rides each healed file.
        assert!(v.contains(MARK), "intel_vtd.rs missing lane mark");
        assert!(m.contains(MARK), "mod.rs missing lane mark");
    }

    /// Sweep, same miss class: every `let _ =` in the three iommu
    /// scope files is enumerated -- none discards an unprogram /
    /// invalidation verdict (the survivors are domain probes,
    /// bounded pushes, silenced params and the advisory smoke-leg
    /// flush -- honest negatives, verbatim in the corr doc).
    #[test]
    fn sweep_same_class_discards() {
        for file in [IOMMU_MOD, IOMMU_VTD, IOMMU_AMD] {
            let s = read_anchor(file);
            for (i, line) in s.lines().enumerate() {
                if line.contains("let _ =") {
                    for banned in ["unprogram", "iec_", "qi_submit"] {
                        assert!(
                            !line.contains(banned),
                            "{file}:{} discards a {banned} verdict: {line}",
                            i + 1
                        );
                    }
                }
            }
        }
        // Honest negatives: the surviving `let _ =` count is stable
        // and none names the teardown/invalidation family.
        let m = read_anchor(IOMMU_MOD);
        assert_eq!(m.matches("let _ =").count(), 17);
        let v = read_anchor(IOMMU_VTD);
        assert_eq!(v.matches("let _ =").count(), 1);
        let a = read_anchor(IOMMU_AMD);
        assert_eq!(a.matches("let _ =").count(), 0);
    }

    /// The lane window is literal: merge_base(LANE_FORK, LANE_HEAD)
    /// ..LANE_HEAD touches exactly the two healed production files
    /// plus this lane's records surfaces. The audit pin, sibling
    /// pins and every other frozen surface stay byte-verbatim; the
    /// audit doc delta is append-only; the ledger delta is the three
    /// assignee cells.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let base = merge_base_of(LANE_FORK, LANE_HEAD);
        let kdelta = diff_names(&base, "kernel/src");
        let mut want = vec![IOMMU_VTD.to_string(), IOMMU_MOD.to_string()];
        want.sort();
        assert_eq!(
            kdelta, want,
            "kernel/src window drifted past the heal files"
        );
        // Frozen pin surfaces untouched inside the window.
        for frozen in [AUDIT_PIN, R34_6_PIN] {
            assert!(
                diff_names(&base, frozen).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The audit doc delta is append-only: the fork content is a
        // strict prefix of the live file.
        let rev = read_anchor(AUDIT_DOC);
        let old = git(&["show", &format!("{base}:{AUDIT_DOC}")]);
        assert!(rev.starts_with(&old), "audit doc delta is not append-only");
        assert!(rev.contains("## Corrective addendum (reserved)"));
        // The ledger delta is the three assignee cells only.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{base}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (3, 3),
            "ledger delta beyond the F-IO-1/2/3 rows"
        );
        // Whole-window declaration: healed files + records only.
        let mut declared = vec![
            IOMMU_VTD.to_string(),
            IOMMU_MOD.to_string(),
            AUDIT_DOC.to_string(),
            CORR_DOC.to_string(),
            SELF_RS.to_string(),
            LIB_RS.to_string(),
            TRACKER.to_string(),
            GITIGNORE.to_string(),
            LEDGER.to_string(),
            SIDECAR.to_string(),
        ];
        declared.extend(diff_names(&base, EVID_DIR));
        declared.sort();
        declared.dedup();
        let mut all = diff_names(&base, "");
        all.sort();
        all.dedup();
        assert_eq!(all, declared, "window-scope drift");
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-IO-1/2/3 CLOSED and naming the armed defect pins;
    /// the frozen `## Corrective addendum (reserved)` stays verbatim
    /// ahead of it; the ledger rows are updated in place (assignee
    /// -> this lane) and stay `| OPEN |` for the integrator flip;
    /// F-IO-4/5 rows keep `fix lane pending` for the next lane.
    #[test]
    fn audit_doc_addendum() {
        let rev = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-io-irte)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-IO-1 | CLOSED",
            "F-IO-2 | CLOSED",
            "F-IO-3 | CLOSED",
            PIN_IO1,
            PIN_IO2,
            PIN_IO3,
            "9,384",
            "174,863",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(rev.contains("## Corrective addendum (reserved)"));
        // Ledger: assignee updated in place, status stays OPEN.
        let ledger = read_anchor(LEDGER);
        for id in FINDINGS {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")), /* Re-aim (merge-corr-w25-io-irte): integrator flips | MERGED | */
                "{id} row not updated in place: {row}"
            );
        }
        for id in ["F-IO-4", "F-IO-5"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("fix lane pending") && row.contains("| OPEN |"),
                "{id} row must stay pending for the next lane: {row}"
            );
        }
    }

    /// LIVE census cells at the lane head: TRACK-U `| ` rows,
    /// `pub mod ` decls, the defect-site fn census across the suite
    /// (this file carries ZERO such text -- the census needle is
    /// assembled), and kernel/src `dir_loc` (+58 heal lines on the
    /// resumed tip's 174,805).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (merge-corr-w25-io-irte): +1 row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (merge-corr-w25-io-irte): +1 decl */
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(sites, 1_569 + mine, "defect-site census drifted");
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_863 -> 175_000 */
            "kernel/src dir_loc drifted"
        );
    }

    /// Expected-red disclosure at the lane head (classes, never this
    /// lane's findings): F-IO-4/5 defect pins stay armed for the
    /// next corrective lane; the audit pin's frozen-shape cells
    /// (verbatim defected sites + spine recount + pin-point census)
    /// and the sibling flattened `let _ =` teardown literals are the
    /// integrator-owned re-aim class; ambient live-census pins
    /// drift by the every-lane +1/+1.
    #[test]
    fn armed_and_expected_reds() {
        // F-IO-4 stays armed: the AMD-Vi map path keeps no mint
        // journal (parent_slot stamp + journal_start rewind absent).
        let a = read_anchor(IOMMU_AMD);
        assert!(!a.contains("parent_slot"), "F-IO-4 silently healed");
        assert!(!a.contains("journal_start"), "F-IO-4 silently healed");
        // F-IO-5 stays armed: the empty-mappings arm still reports
        // DomainNotFound (the defect pin's own 300-char parse).
        let m = read_anchor(IOMMU_MOD);
        let f = m.find("fn revoke_domain_mappings").expect("fn drifted");
        let w = &m[f..m.len().min(f + 4_000)];
        let snap = w.find("if snapshot.is_empty()").expect("snap drifted");
        let arm = &w[snap..w.len().min(snap + 300)];
        assert!(arm.contains("DomainNotFound"), "F-IO-5 silently healed");
        // The sibling flattened `let _ =` teardown literals are gone
        // from production (integrator re-aim at merge), while the
        // calls themselves survive classified -- flattened honest
        // proof the teardowns still run under `!slot_preexisted`.
        let fm = flat(&m);
        assert!(
            !fm.contains("let_=intel_vtd::unprogram_device_irte"),
            "a flattened teardown discard survived"
        );
        // Three classified sites at the lane head: the pre-existing
        // unprogram_irte_under_lease arm (plain `manager`) plus the
        // two healed attach sites (`&mut manager`).
        assert_eq!(
            fm.matches("ifletErr(err)=intel_vtd::unprogram_device_irte")
                .count(),
            3,
            "classified teardown census drifted"
        );
        assert_eq!(
            fm.matches("ifletErr(err)=intel_vtd::unprogram_device_irte(&mutmanager")
                .count(),
            2,
            "classified attach teardown sites drifted"
        );
        assert!(fm.contains("if!lease.slot_preexisted(){ifletErr(err)=intel_vtd::unprogram_device_irte(&mutmanager,unit_index,bdf){crate::serial_println!"));
        assert!(fm.contains("ifletErr(err)=intel_vtd::unprogram_device_irte(&mutmanager,unit_index,bdf){crate::serial_println!(\"[IOMMU][VT-d]attachunwindresidue"));
        // The frozen needles themselves are still in the sibling /
        // audit pins -- expected-red, never edited. The sibling
        // r34_6 reds are
        // {gate_created_slot_still_tears_down_on_refusal,
        // gate_and_unwind_carry_the_lease_provenance}; the third
        // r34_6 red (door_conditions_the_unstamp_on_released_held)
        // is ambient -- it was already red at c5fe9808c.
        let r34 = read_anchor(R34_6_PIN);
        assert!(r34.contains("ifletErr(err)=intel_vtd::unprogram_device_irte")); /* Re-aim (merge-corr-w25-io-irte): r34_6 armed literal healed to residue-logged teardown */
        let ap = read_anchor(AUDIT_PIN);
        for needle in ["run < qi", "9_326", "1_247", "1_461", "174_805"] {
            assert!(ap.contains(needle), "frozen-shape cell {needle} drifted");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit-iommu row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after the
        // audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| audit-iommu |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_io_irte;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_io_irte;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_io_irte\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_inotify < r_corr_w25_io_irte <
        // r_corr_w25_io_uring.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_io_irte\"");
        let prev = line_idx(&lib, "\"r_corr_w25_inotify\"");
        let next = line_idx(&lib, "\"r_corr_w25_io_uring\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the audit-iommu row.
        let audit_row_idx = line_idx(&lib, "\"| audit-iommu |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            audit_row_idx + 1,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-IO-1",
            "F-IO-2",
            "F-IO-3",
            "Honest negatives",
            "CLOSED",
            "9,384",
            "174,863",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB/LEDGER carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_io_irte") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for id in FINDINGS {
            for line in findings.lines().filter(|l| l.contains(id)) {
                assert!(line.is_ascii(), "non-ASCII {id} row in ledger");
            }
        }
        // Gate logs land under kernel/logs/corr-w25-io-irte/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-io-irte/suite.txt",
            "kernel/logs/corr-w25-io-irte/audit-flip-base.txt",
            "kernel/logs/corr-w25-io-irte/audit-flip-head.txt",
            "kernel/logs/corr-w25-io-irte/abi-freeze.txt",
            "kernel/logs/corr-w25-io-irte/cargo-check.txt",
            "kernel/logs/corr-w25-io-irte/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-io-irte/**/*.{log,txt}",
            "!kernel/logs/corr-w25-io-irte/**/*.log",
            "!kernel/logs/corr-w25-io-irte/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
