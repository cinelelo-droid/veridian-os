//! r_corr_w25_mega2_rev -- lane corr-w25-mega2-rev
//! (corr/w25-mega2-rev): the corrective leg closing the five
//! RECORD/doc findings of rev-w25-audit-mega2 (PR #723, merged
//! a952a1cc1; review doc
//! `docs/tracku/reviews/w25-audit-mega2.md`). The audit doc
//! `docs/tracku/AUDIT_MEGA2.md` audits the pinned tree
//! `1f5e79d429abf5d428276bebb446a262aa1dc890`; this lane corrects
//! the mislabeled site rows in place (verdict/basis cells, and the
//! drifted line/preview cells where the token sits one line lower)
//! and appends the corrective addendum at the file end. BASE =
//! `0ca9b8157` (origin/wave1-integration tip at fork). ZERO
//! kernel/src production bytes -- this is a records heal.
//!
//!   * F-MG2-REV-1 (C): `mm/vmm.rs:1820` telemetry `.expect` was
//!     labeled BOOT-ONLY while `create_new_vspace` is door-called
//!     (`SYS_VSPACE_CREATE` at syscall/mod.rs:4183,
//!     consumer.rs:536). Row reclassified CONFIRMED-USER-PANIC --
//!     the kernel site was healed post-pin by #711
//!     (expect->rollback+None); headline "0 CONFIRMED-USER-PANIC"
//!     claim corrected to account for the at-pin door chain.
//!   * F-MG2-REV-2 (M): all 106 TEST-SCOPE rows in
//!     production-satisfiable cfg regions reclassified by the
//!     semantic pass the audit skipped -- 107 OK (propagation
//!     arms, sentinel defaults, pointer-token `*`, closure
//!     `.ok()`) + 31 INVARIANT-PROTECTED (const shifts, bound-
//!     established sub/rem/index, SAFETY-contracted unsafe)
//!     across the 106 census rows plus 32 sibling rows the
//!     census missed inside the same production fns.
//!   * F-MG2-REV-3 (M): 54 BOOT-ONLY rows reclassified -- 9
//!     runtime-fn rows (8 syscall/telemetry.rs rows under the
//!     `TELEMETRY_PHYS_FRAME != 0` publish gate + the vmm.rs:1820
//!     row) + 45 `#[cfg(test)]` host-test helper rows now
//!     TEST-SCOPE.
//!   * F-MG2-REV-4 (m): the full 383-row +1 line-map drift in
//!     cap/space.rs corrected (line + preview re-emitted under
//!     the proven emit convention); zero other files drifted.
//!   * F-MG2-REV-5 (n): counts re-derived -- 143 uncommented
//!     `unsafe {}` blocks under a 6-line SAFETY lookback (147
//!     under the audit's stricter contiguous-block classifier,
//!     disclosed with the 4 divergent sites), 166,284 \\n-lines
//!     verified, and 100 rows inside boot/self-test fns unified
//!     to the audit's own BOOT-ONLY convention.
//!
//! `| corr-w25-mega2-rev |` is the TRACK-U END row and
//! `kernel/logs/solo-integration/corr-w25-mega2-rev.cmd.txt`
//! holds the verbatim gate tails. 8 tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mega2_rev.rs";
    const BASE: &str = "0ca9b81570e000383841138a1ac0605f1e4c9804";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "f620bdd2c7ed85c4e1385e4fd21590f371f95f13";
    /// The audit doc's pinned tree (verbatim from the doc header).
    const PIN: &str = "1f5e79d429abf5d428276bebb446a262aa1dc890";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_MEGA2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MEGA2_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_mega2.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mega2-rev.cmd.txt";
    const EVIDENCE_DIR: &str = "kernel/logs/corr-w25-mega2-rev";
    const MARK: &str = "corr-w25-mega2-rev";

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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// File text at the audited pin (`git show PIN:path`).
    fn pinned_file(path: &str) -> String {
        git(&["show", &format!("{PIN}:{path}")])
    }

    /// The audit doc's own site-preview emit convention (proven
    /// byte-exact on all 10,479 rows): strip -> non-ASCII '?' ->
    /// truncate 80 -> escape '|'.
    fn emit(raw: &str) -> String {
        let mut s: String = raw
            .trim()
            .chars()
            .map(|c| if c.is_ascii() { c } else { '?' })
            .collect();
        s.truncate(80);
        s.replace('|', "\\|")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The addendum tail (everything after the corrective addendum
    /// header of this lane).
    fn addendum_tail() -> String {
        let doc = read_anchor(AUDIT_DOC);
        doc.split("## Corrective addendum (corr-w25-mega2-rev)")
            .nth(1)
            .expect("corr addendum missing")
            .to_string()
    }

    /// The 6-line SAFETY-lookback classifier re-derivation over the
    /// pinned kernel/src (the review's stated recount method):
    /// count `unsafe {` sites with no `SAFETY` comment in the six
    /// lines above.
    fn undocumented_unsafe_lookback6() -> usize {
        let list = git(&["ls-tree", "-r", "--name-only", PIN, "--", "kernel/src"]);
        let mut n = 0usize;
        for path in list.lines().filter(|p| p.ends_with(".rs")) {
            let text = git(&["show", &format!("{PIN}:{path}")]);
            let lines: Vec<&str> = text.lines().collect();
            for (i, ln) in lines.iter().enumerate() {
                if !ln.contains("unsafe {") {
                    continue;
                }
                let lo = i.saturating_sub(6);
                let mut documented = false;
                for j in lo..i {
                    if lines[j].contains("SAFETY") && lines[j].contains("//") {
                        documented = true;
                        break;
                    }
                }
                if !documented {
                    n += 1;
                }
            }
        }
        n
    }

    // === F-MG2-REV-1 (C): the door-reachable panic row carries its
    //        honest class, and the headline accounts for it.

    /// `mm/vmm.rs:1820` is CONFIRMED-USER-PANIC (healed-by-#711
    /// status in the basis), never again BOOT-ONLY; the headline
    /// verdict claim counts it. Premises re-derived at the pin:
    /// the literal expect text is at vmm.rs:1820 and the
    /// SYS_VSPACE_CREATE door arm reaches create_new_vspace.
    #[test]
    fn f_mg2_rev1_door_panic_reclassified() {
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("| 1820 | expect | create_new_vspace | CONFIRMED-USER-PANIC |"),
            "vmm.rs:1820 row not reclassified"
        );
        assert!(
            !doc.contains("| 1820 | expect | create_new_vspace | BOOT-ONLY"),
            "vmm.rs:1820 row still BOOT-ONLY"
        );
        assert!(
            doc.contains("healed post-pin by #711"),
            "row does not carry the healed-by-#711 status"
        );
        assert!(
            doc.contains("CONFIRMED-USER-PANIC count: 1 at the audited pin"),
            "headline claim not corrected"
        );
        assert!(
            !doc.contains("CONFIRMED-USER-PANIC count: 0."),
            "stale zero-claim survives"
        );
        // Premises at the pinned tree.
        let vmm = pinned_file("kernel/src/mm/vmm.rs");
        let vline = vmm.lines().nth(1819).expect("vmm 1820");
        assert!(
            vline.contains(".expect(\"[VMM] telemetry mapping"),
            "pin vmm.rs:1820 lost the expect literal"
        );
        let sys = pinned_file("kernel/src/syscall/mod.rs");
        assert!(
            sys.contains("SYS_VSPACE_CREATE") && sys.contains("create_new_vspace"),
            "pin syscall/mod.rs lost the door path"
        );
    }

    // === F-MG2-REV-2 (M): the 106 TEST-SCOPE-on-production rows
    //        reclassified by a real semantic pass (107 OK +
    //        31 INVARIANT-PROTECTED across the 106 census rows
    //        plus 32 census-missed siblings), each carrying its
    //        actual justification.

    /// The addendum's reclassification table carries exactly the
    /// 106 TEST-SCOPE transitions, and the defect needles' rows
    /// now show their semantic classes (drifted lines included).
    #[test]
    fn f_mg2_rev2_test_scope_semantics() {
        let tail = addendum_tail();
        let t_ok = tail.matches("| TEST-SCOPE | OK |").count();
        let t_inv = tail.matches("| TEST-SCOPE | INVARIANT-PROTECTED |").count();
        assert_eq!(t_ok, 107, "TEST-SCOPE->OK transitions != 107");
        assert_eq!(t_inv, 31, "TEST-SCOPE->INVARIANT-PROTECTED != 31");
        // 106 census doclines + 32 census-missed sibling rows in the
        // same production fns (a 33rd same-name cfg(test) twin stays).
        assert_eq!(t_ok + t_inv, 138, "TEST-SCOPE reclassifications != 138");
        let doc = read_anchor(AUDIT_DOC);
        // The eight defect needles healed -- rows now carry their
        // real class (9419 -> 9420 is also the drift fix).
        for needle in [
            "| 242 | ok_or | read_dword_phys | OK |",
            "| 244 | unsafe | read_dword_phys | INVARIANT-PROTECTED |",
            "| 254 | unsafe | write_dword_phys | INVARIANT-PROTECTED |",
            "| 346 | unsafe | map_ecam_page | INVARIANT-PROTECTED |",
            "| 1763 | unsafe | reclaim_thread_main | INVARIANT-PROTECTED |",
            "| 6628 | ok_or | dma_domain_attach_device | OK |",
            "| 9420 | mul | sharedframe_dma_program | INVARIANT-PROTECTED |",
            "| 2098 | let_else | claim_handoff_index | OK |",
        ] {
            assert!(doc.contains(needle), "healed row missing: {needle}");
        }
        // No production-satisfiable row may carry the blanket
        // cfg(test)/test-fn basis any more.
        for stale in [
            "| 2098 | let_else | claim_handoff_index | TEST-SCOPE",
            "| 6628 | ok_or | dma_domain_attach_device | TEST-SCOPE",
            "| 242 | ok_or | read_dword_phys | TEST-SCOPE",
        ] {
            assert!(!doc.contains(stale), "stale TEST-SCOPE row: {stale}");
        }
    }

    // === F-MG2-REV-3 (M): 54 BOOT-ONLY rows reclassified -- the
    //        9 runtime-fn sites carry real invariants, the 45
    //        cfg(test) helpers carry the honest TEST-SCOPE class.

    /// Telemetry rows (door/ISR/sched callers) now
    /// INVARIANT-PROTECTED under the published-frame gate; the 45
    /// host-test helpers read TEST-SCOPE.
    #[test]
    fn f_mg2_rev3_boot_only_scope() {
        let doc = read_anchor(AUDIT_DOC);
        for needle in [
            "| 49 | unsafe | record_context_switch | INVARIANT-PROTECTED |",
            "| 82 | unsafe | record_syscall | INVARIANT-PROTECTED |",
            "| 94 | unsafe | record_page_fault | INVARIANT-PROTECTED |",
            "| 106 | unsafe | record_cpu_tick | INVARIANT-PROTECTED |",
            "| 124 | unsafe | publish_sched_now_us | INVARIANT-PROTECTED |",
            "| 140 | unsafe | sched_now_us | INVARIANT-PROTECTED |",
            "| 68 | unsafe | note_cpu_online | INVARIANT-PROTECTED |",
            "| 74 | shl | note_cpu_online | INVARIANT-PROTECTED |",
            "| 18 | unwrap | native_parts | TEST-SCOPE | inside #[cfg(test)] host-test module",
            "| 15 | unwrap | dep_cmp | TEST-SCOPE | inside #[cfg(test)] host-test module",
        ] {
            assert!(doc.contains(needle), "reclassified row missing: {needle}");
        }
        let tail = addendum_tail();
        assert_eq!(
            tail.matches("| BOOT-ONLY | TEST-SCOPE |").count(),
            45,
            "BOOT-ONLY->TEST-SCOPE transitions != 45"
        );
        assert_eq!(
            tail.matches("| BOOT-ONLY | INVARIANT-PROTECTED |").count(),
            8,
            "BOOT-ONLY->INVARIANT-PROTECTED transitions != 8"
        );
        assert_eq!(
            tail.matches("| BOOT-ONLY | CONFIRMED-USER-PANIC |").count(),
            1,
            "BOOT-ONLY->CONFIRMED-USER-PANIC transitions != 1"
        );
        // The runtime callers are real at the pin: record_syscall
        // fires in the dispatch door, the ISRs and the scheduler
        // call the rest.
        let sys = pinned_file("kernel/src/syscall/mod.rs");
        assert!(
            sys.contains("record_syscall();"),
            "pin syscall/mod.rs lost the door telemetry call"
        );
        let sched = pinned_file("kernel/src/sched/scheduler.rs");
        assert!(
            sched.contains("record_context_switch"),
            "pin scheduler.rs lost the context-switch telemetry call"
        );
    }

    // === F-MG2-REV-4 (m): the 383-row +1 drift in cap/space.rs is
    //        corrected and every row re-verified live against the
    //        pinned tree's emit convention.

    /// Every drift-table row's corrected preview equals the pinned
    /// source line's emitted text, and the row cell carries the
    /// corrected line number.
    #[test]
    fn f_mg2_rev4_site_line_drift() {
        let doc = read_anchor(AUDIT_DOC);
        let tail = addendum_tail();
        let space = pinned_file("kernel/src/cap/space.rs");
        let lines: Vec<&str> = space.lines().collect();
        let mut drift_rows = 0usize;
        let mut drift_parse_err: Option<String> = None;
        for l in tail.lines() {
            let Some(rest) = l.strip_prefix("| ") else {
                continue;
            };
            let cells: Vec<&str> = rest.split(" | ").collect();
            // drift table rows have 4 cells: row | stated | corrected | `preview`
            if cells.len() != 4 {
                continue;
            }
            let Ok(stated) = cells[1].parse::<usize>() else {
                continue;
            };
            let Ok(corrected) = cells[2].parse::<usize>() else {
                continue;
            };
            drift_rows += 1;
            let preview = cells[3].trim_end_matches('|').trim().trim_matches('`');
            let real = emit(lines[corrected - 1]);
            if real != preview {
                drift_parse_err = Some(format!(
                    "row {} -> {corrected}: `{real}` != `{preview}`",
                    cells[0]
                ));
                break;
            }
            assert_eq!(
                corrected,
                stated + 1,
                "drift row {} is not a +1 correction",
                cells[0]
            );
            // The doc row at the recorded physical line carries the
            // corrected site line.
            let docline = doc.lines().nth(cells[0].parse::<usize>().unwrap() - 1);
            let dl = docline.expect("docline out of range");
            assert!(
                dl.starts_with(&format!("| {corrected} |")),
                "doc row {} does not carry corrected line {corrected}: {dl}",
                cells[0]
            );
        }
        assert!(
            drift_parse_err.is_none(),
            "{}",
            drift_parse_err.unwrap_or_default()
        );
        assert_eq!(drift_rows, 383, "drift table != 383 rows");
        // The reviewer's two witnesses healed.
        assert!(
            doc.contains("| 12741 | expect |"),
            "12741 expect row absent"
        );
        assert!(doc.contains("| 12741 | index |"), "12741 index row absent");
        assert!(
            doc.contains("`let cap = caps[index].as_ref().expect(\"validated IPC cap\");`"),
            "12741 preview not the real site line"
        );
        assert!(
            doc.contains("| 16999 | index | free_dma_domain |")
                && doc.contains("| 16999 | sub | free_dma_domain |"),
            "16999 free_dma_domain rows absent"
        );
    }

    // === F-MG2-REV-5 (n): the cited counts are re-derived under a
    //        stated method and the per-fn verdict mixes are gone.

    /// The 143 recount re-derives live under the 6-line lookback at
    /// the pin; the coverage totals carry the post-heal verdict
    /// histogram; the verdict-mix inside boot/self-test fns is
    /// normalized (100 INVARIANT/OK rows -> BOOT-ONLY).
    #[test]
    fn f_mg2_rev5_counts_rederived() {
        assert_eq!(
            undocumented_unsafe_lookback6(),
            143,
            "6-line SAFETY-lookback recount != 143 at the pin"
        );
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("143 `unsafe {}` blocks lack a SAFETY comment under a 6-line lookback"),
            "F-MG2-2 row not corrected to the re-derived count"
        );
        assert!(
            !doc.contains("147 `unsafe {}` blocks carry no SAFETY comment"),
            "stale 147 claim survives"
        );
        assert!(doc.contains("166,284"), "verified line-total claim missing");
        assert!(
            doc.contains("| **total** | 10479 | 10479 | 1 | 1 | 1448 | 4881 | 1988 | 2160 |"),
            "post-heal coverage totals row missing"
        );
        let tail = addendum_tail();
        let inv_boot = tail.matches("| INVARIANT-PROTECTED | BOOT-ONLY |").count();
        let ok_boot = tail.matches("| OK | BOOT-ONLY |").count();
        assert_eq!(
            inv_boot + ok_boot,
            100,
            "self-test verdict-mix normalization != 100 rows"
        );
        // The two stragglers named by the review now sit at
        // BOOT-ONLY under their self-test fns.
        for needle in [
            "| 8596 | index | test_dma_window_validation | BOOT-ONLY |",
            "| 8711 | index | test_ioport_recompute | BOOT-ONLY |",
        ] {
            assert!(doc.contains(needle), "verdict-mix row unhealed: {needle}");
        }
    }

    // === Scope: records/doc surfaces only -- zero kernel/src or
    //        production bytes; the audit-doc delta is row-cell edits
    //        plus the tail addendum; the rev pin file is untouched
    //        (its defect pins flip green by doc heal, not by pin
    //        edits).

    /// Literal-window scope guard over `BASE..LANE_HEAD`.
    #[test]
    fn corr_scope_records_only() {
        // ZERO kernel/src production bytes, and no production dir.
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(BASE, &[dir]);
            assert!(names.is_empty(), "corr lane touched {dir}: {names:?}");
        }
        // The review pin file is byte-identical at LANE_HEAD --
        // its defect_* pins flip by healing the doc, not by
        // editing the pins.
        let rev_delta = diff_names(BASE, &[REV_PIN]);
        assert!(rev_delta.is_empty(), "rev pin file touched: {rev_delta:?}");
        // Audit-doc delta discipline: every deleted line is either
        // a site-table row (its verdict/basis/line/preview cells
        // were corrected per the defect pins) or one of the
        // disclosed prose cells (coverage rows, headline count,
        // F-MG2-2 row, self-audit mention). No other deletions.
        let allowed_deleted =
            ["| Set D (honest negatives -- deadlock/livelock + unreachable-safe panic sites) |"];
        let mut addendum_start = usize::MAX;
        let diff = diff_text(BASE, AUDIT_DOC);
        for l in diff.lines() {
            if !l.starts_with('-') || l.starts_with("---") {
                continue;
            }
            let body = l.strip_prefix('-').unwrap_or(l);
            let is_site_row = {
                let b = body.strip_prefix("| ").unwrap_or(body);
                b.split(" | ")
                    .next()
                    .is_some_and(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit()))
            };
            let is_cov_row = body.starts_with("| A |")
                || body.starts_with("| B |")
                || body.starts_with("| C |")
                || body.starts_with("| D |")
                || body.starts_with("| **total** |");
            let is_prose = allowed_deleted.iter().any(|p| body.starts_with(p))
                || body.starts_with("CONFIRMED-USER-PANIC count:")
                || body.contains("`unsafe {}` blocks carry no SAFETY comment")
                || body.contains("uncommented blocks are all the reborrow");
            assert!(
                is_site_row || is_cov_row || is_prose,
                "audit-doc delta deleted an out-of-scope line: {body:?}"
            );
        }
        // The addendum is a tail append: nothing before the
        // addendum header was added out of thin air outside the
        // corrected cells -- the section exists at file end.
        let doc = read_anchor(AUDIT_DOC);
        let pos = doc.rfind("## Corrective addendum (corr-w25-mega2-rev)");
        assert!(pos.is_some(), "corr addendum missing");
        let tail_len = doc.len() - pos.unwrap();
        assert!(tail_len > 20_000, "addendum tail implausibly small");
        addendum_start = pos.unwrap();
        assert!(addendum_start > doc.len() / 2, "addendum not at file end");
        // TRACKER delta adds only this lane's END row.
        for l in diff_text(BASE, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-mega2-rev |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            AUDIT_DOC, CORR_DOC, TRACKER, LIB_RS, SELF_RS, SIDECAR, GITIGNORE,
        ];
        for f in diff_names(BASE, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with(&format!("{EVIDENCE_DIR}/")),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane records: addendum closes exactly the five findings,
    //        TRACK-U END row + lib.rs x3 admits, corr doc, sidecar,
    //        ASCII, and the rev module's defect pins stay verbatim
    //        (they flip green on this heal).

    /// The addendum carries one `| CLOSED |` row per finding.
    #[test]
    fn audit_addendum_closes_five_findings() {
        let tail = addendum_tail();
        assert_eq!(
            tail.matches("| CLOSED |").count(),
            5,
            "addendum does not close exactly the five findings"
        );
        for id in [
            "F-MG2-REV-1",
            "F-MG2-REV-2",
            "F-MG2-REV-3",
            "F-MG2-REV-4",
            "F-MG2-REV-5",
        ] {
            assert!(tail.contains(id), "addendum missing {id}");
        }
    }

    /// TRACK-U END row + lib.rs x3 admits + corr doc + sidecar +
    /// authored-surface ASCII.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mega2-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w25-mega2-rev |"))
            .expect("TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mega2_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("\"r_corr_w25_mega2_rev\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mega2-rev |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_map_shadow_stack <
        // r_corr_w25_mega2_rev < r_corr_w25_membarrier.
        let mine = line_idx(&lib, "\"r_corr_w25_mega2_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_map_shadow_stack\"");
        let next = line_idx(&lib, "\"r_corr_w25_membarrier\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS at lane-head; at merged tip a later
        // lane's ROWS admit (`| w25-audit-virtio-dev |`) seats
        // between rev and corr rows -- verbatim-admit-drift heal,
        // integrator: assert the chronological invariant (corr
        // after its rev) rather than exact adjacency.
        let rev_row = line_idx(&lib, "\"| w25-audit-mega2-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-mega2-rev |\"");
        assert!(
            my_row > rev_row,
            "corr row must seat chronologically after the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(
            anchor_path(&format!("{EVIDENCE_DIR}/reclass-census.txt")).exists(),
            "reclass census evidence absent"
        );
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-MG2-REV-1",
            "F-MG2-REV-2",
            "F-MG2-REV-3",
            "F-MG2-REV-4",
            "F-MG2-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_mega2_rev") || l.contains("corr-w25-mega2-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let audit = read_anchor(AUDIT_DOC);
        assert!(audit.contains(MARK), "audit addendum unmarked");
        // .gitignore carries the lane's unbraced twins + sidecar
        // negation.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mega2-rev/**/*.log",
            "!kernel/logs/corr-w25-mega2-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-mega2-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
