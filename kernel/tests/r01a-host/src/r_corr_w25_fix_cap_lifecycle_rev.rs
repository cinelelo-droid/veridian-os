// SPDX-License-Identifier: MIT
//
//! Lane corr-w25-fix-cap-lifecycle-rev: the corrective pass for
//! `rev-w25-fix-cap-lifecycle`. The hostile review (merge
//! `d298fd295`) reopened F-CLR-REV-1..3, all in
//! `kernel/src/cap/space.rs`:
//!
//! - F-CLR-REV-1 (m): the F-CL-2 CDT-revoke unwind was site-local
//!   to `insert_derived_cap`; five sibling derive-then-insert doors
//!   (`vm_create`, `dma_domain_create`, `vcpu_create`,
//!   `vm_derive_gmem`, `sharedframe_derive`) stamped the derived
//!   edge onto the fresh cap and called `insert_cap_slot` with no
//!   `CDT.lock().revoke(cdt_node)` on refusal -- `sharedframe_derive`
//!   additionally stranded the freshly allocated `SharedFrame`
//!   registry object. The heal replicates the `insert_derived_cap`
//!   revoke-on-Err shape onto every stamp+insert site; the audit
//!   below counts ALL `derive_cdt_node` -> `insert_cap_slot`
//!   sequences in space.rs (nine doors), not just the five named.
//! - F-CLR-REV-2 (m): the nested `caller_has_tcb_write_cap_for_
//!   vspace` DFS replicated `cspace_reaches_cnode`'s predicate but
//!   dropped the edge-validity/liveness oracles the top-level scan
//!   and `ioport_ranges_for_root` carry -- a dead-edge Tcb+WRITE
//!   cap in a child CNode still authorized the door's vspace
//!   decode. The heal gates the match AND the descent on
//!   `cap_names_live_object` + `cap_edge_valid` (each takes its own
//!   `CDT.lock()`, so the scan never holds CDT across the
//!   `with_tcb_mut` latch -- CAP_SPACE -> CDT / latch, never
//!   CDT -> latch).
//! - F-CLR-REV-3 (n): eight `let _ = report.events.push(...)` sites
//!   dropped the 256-bound journal silently (the F-CL-6 class
//!   again). The heal names the truncation: `events_dropped: usize`
//!   on `DestroyCspaceReport`, incremented by every refused push.
//!
//! This module is the lane's declaration of record: it re-derives
//! every healed literal from `kernel/src`, verifies the review's
//! asserts still stand verbatim (the pins flip green on REAL
//! literals, never edited asserts), verifies the review doc's
//! Corrective addendum is append-only over the LANE_FORK blob,
//! checks the lane's frozen window (rev pin / audit pin / fix pin
//! untouched; the ledger's only delta is the F-CLR-REV-* assignee
//! cells), re-derives the LIVE census cells the review's census
//! pin projected (TRACK-U `| ` rows / `pub mod ` decls /
//! `defect_` sites base+mine / kernel/src dir_loc), and pins the
//! lane's bookkeeping admits (END tracker row, sorted MODS +
//! pair-adjacent ROWS + END decl, corr doc, sidecar, evidence dir,
//! .gitignore negations).
//!
//! LANE_FORK is the dispatch tip (`d298fd295`); LANE_HEAD is the
//! frozen commit asserting it, so the rev pin's owns_head_lane_decl
//! needle stays honest and the verified zero-edit surface stays
//! recoverable.

#[cfg(test)]
mod r_corr_w25_fix_cap_lifecycle_rev {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-cap-lifecycle.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_CAP_LIFECYCLE_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_cap_lifecycle.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-cap-lifecycle-rev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-fix-cap-lifecycle-rev";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const LANE_HEAD: &str = "3a208190e7";
    const LANE_FORK: &str = "d298fd295";
    const MARK: &str = "corr-w25-fix-cap-lifecycle-rev";
    const ROW: &str = "corr-w25-fix-cap-lifecycle-rev";
    const FINDINGS: [&str; 3] = ["F-CLR-REV-1", "F-CLR-REV-2", "F-CLR-REV-3"];
    const DEFECT_PINS: [&str; 3] = [
        "defect_m_clr_rev1_sibling_insert_leak",
        "defect_m_clr_rev2_tcb_scan_no_edge_oracle",
        "defect_n_clr_rev3_events_journal_silent",
    ];

    /// Byte offset of `needle` inside `hay`, asserted present.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A single TRACK-U ledger row by its `| lane |` stem.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("no TRACK-U row for lane {lane}"))
    }

    /// Run `git <args>` in the pinned repo root and return stdout.
    /// Panics on non-zero so a missing blob/ref fails the pin.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).expect("utf8")
    }

    /// `git merge-base` short sha of two revs (proves the frozen tip
    /// IS this lane's fork point, not merely an ancestor chain).
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only LANE_FORK..LANE_HEAD -- <paths>` as a
    /// sorted vec. The pin diffs committed bytes, so the heals must
    /// be committed before the gate runs this pin.
    fn diff_names(a: &str, b: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{a}..{b}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = git(&args);
        let mut names: Vec<String> = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        names.sort();
        names
    }

    /// US-ASCII is the authored-file convention; the pin proves it
    /// instead of trusting it.
    fn assert_ascii(rel: &str) {
        let bytes = std::fs::read(anchor_path(rel)).expect("read authored file");
        assert!(bytes.is_ascii(), "{rel} is not US-ASCII");
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = std::cmp::min(at + 3, text.len());
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|j| j + 1).unwrap_or(0);
        let j = text[fstart..].find("\n}").expect("fn close");
        &text[fstart..fstart + j + 2]
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// Recursive wc-l over a directory's `.rs` files (the
    /// `kernel/src` census cell; non-UTF-8 files decode lossy).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// F-CLR-REV-1 heals: each of the five named doors now carries
    /// the `insert_derived_cap` shape -- the cap is stamped
    /// (`{var}.cdt_node = cdt_node;`) and a refused insert runs
    /// `CDT.lock().revoke(cdt_node)` before the registry rollback.
    /// `sharedframe_derive` also unwinds the `SharedFrame` registry
    /// object it minted for the derive (the door previously had NO
    /// object rollback at all). The audit arm counts EVERY
    /// `derive_cdt_node` -> `insert_cap_slot` sequence in space.rs
    /// and proves each one's enclosing body revokes -- nine doors
    /// today (retype, both mint sites, `insert_derived_cap`, plus
    /// the five named here), so a sixth sibling door cannot grow
    /// past this pin.
    #[test]
    fn corr_rev1_sibling_insert_unwinds() {
        let s = read_anchor(SPACE_RS);
        for (fname, var) in [
            ("fn vm_create", "vm_cap"),
            ("fn dma_domain_create", "domain_cap"),
            ("fn vcpu_create", "vcpu_cap"),
            ("fn vm_derive_gmem", "gmem_cap"),
            ("fn sharedframe_derive", "sf_cap"),
        ] {
            let body = fn_body_at(&s, s.find(fname).expect(fname));
            assert!(
                body.contains(&format!("{var}.cdt_node = cdt_node;")),
                "{fname} lost its derived-edge stamp"
            );
            assert!(
                body.contains("CDT.lock().revoke(cdt_node)"),
                "{fname} insert refusal still leaks the derived edge"
            );
        }
        // `sharedframe_derive` additionally rolls back the window
        // object the derive allocated -- the only door that minted
        // a registry object without any rollback.
        let sf = fn_body_at(&s, s.find("fn sharedframe_derive").expect("sf"));
        assert!(
            sf.contains("self.shared_frames[(handle.id - 1) as usize].object = None"),
            "sharedframe_derive insert refusal strands the allocated object"
        );
        // Audit arm: every derive -> stamp -> insert sequence in the
        // file revokes on refusal. The count is asserted too so a
        // new sibling door cannot land unhealed.
        let mut audited = 0usize;
        for (off, _) in s.match_indices("Self::derive_cdt_node(") {
            let body = fn_body_at(&s, off);
            if body.contains("insert_cap_slot(") && body.contains(".cdt_node = ") {
                audited += 1;
                assert!(
                    body.contains("CDT.lock().revoke("),
                    "unhealed derive->insert door at byte {off}"
                );
            }
        }
        assert_eq!(audited, 9, "derive->insert door set drifted");
    }

    /// F-CLR-REV-2 heal: the nested DFS now consults the same
    /// liveness oracle the top-level scan applies -- BOTH the
    /// Tcb+WRITE match and the CNode descent are gated on
    /// `cap_names_live_object` + `cap_edge_valid`. The DFS shape
    /// itself (visited bitmap, bounded stack, depth limit, descent
    /// oracle) is unchanged, and the function signature/contract is
    /// identical; the reference DFS is untouched.
    #[test]
    fn corr_rev2_scan_edge_oracle() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("fn caller_has_tcb_write_cap_for_vspace")
            .expect("scan fn");
        let body = fn_body_at(&s, at);
        assert!(
            body.contains("cap_names_live_object") && body.contains("cap_edge_valid"),
            "nested tcb scan still consults no liveness oracle"
        );
        // The gate precedes the Tcb predicate AND the descent --
        // dead-edge caps neither match nor walk a subtree.
        let gate = pos(
            body,
            "!self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)",
        );
        assert!(
            pos(body, "cnode.get(slot_idx)") < gate,
            "edge gate must sit inside the slot loop after the slot read"
        );
        assert!(
            gate < pos(
                body,
                "cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE)"
            ),
            "edge gate must precede the Tcb+WRITE match"
        );
        assert!(
            gate < pos(body, "self.is_live_registered_root(child)"),
            "edge gate must precede the CNode descent"
        );
        for needle in [
            "let mut visited = [0u64; MAX_REGISTRY_CNODES / 64]",
            "stack.push((caller_root.id, 0u8))",
            "while let Some((cnode_id, depth)) = stack.pop()",
            "cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE)",
            "self.is_live_registered_root(child)",
            "depth < MAX_CSPACE_WALK_DEPTH as u8",
            "&self,\n        caller_root: ObjectHandle,\n        target_vspace: PhysAddr,\n    ) -> bool",
        ] {
            assert!(body.contains(needle), "scan contract drifted: {needle}");
        }
        let dfs = fn_body_at(&s, s.find("fn cspace_reaches_cnode").expect("dfs"));
        for needle in [
            "let mut visited = [0u64; MAX_REGISTRY_CNODES / 64]",
            "self.is_live_registered_root(child)",
        ] {
            assert!(dfs.contains(needle), "reference DFS lost {needle}");
        }
    }

    /// F-CLR-REV-3 heal: the journal truncation is named, not
    /// silent -- `DestroyCspaceReport.events_dropped` counts every
    /// refused `events.push` and every former `let _ =` site now
    /// checks the push result. The SharedFrame push literal the
    /// sibling sharedframe pin needles is preserved verbatim.
    #[test]
    fn corr_rev3_events_journal_counted() {
        let s = read_anchor(SPACE_RS);
        assert_eq!(
            s.matches("let _ = report.events.push").count(),
            0,
            "silent journal truncation survived"
        );
        assert_eq!(
            s.matches("report.events_dropped += 1").count(),
            8,
            "not every former let _ = site counts the drop"
        );
        let report_at = pos(&s, "pub struct DestroyCspaceReport");
        let report_window =
            &s[report_at..pos(&s[report_at..], "impl DestroyCspaceReport") + report_at];
        assert!(
            report_window.contains("pub events_dropped: usize"),
            "DestroyCspaceReport does not surface the truncation count"
        );
        assert!(
            s.contains("events_dropped: 0"),
            "DestroyCspaceReport::empty() must init events_dropped"
        );
        let free_sf = fn_body_at(&s, s.find("fn free_sharedframe").expect("free_sf"));
        assert!(
            free_sf.contains("report.events.push((CapType::SharedFrame"),
            "SharedFrame journal literal drifted"
        );
    }

    /// The review's defect asserts were never edited: rev pin /
    /// audit pin / fix pin are byte-identical to the LANE_FORK
    /// blob, the three defect names still stand in the rev pin,
    /// and the ledger now attributes F-CLR-REV-* to this lane
    /// (status stays OPEN -- the integrator flips).
    #[test]
    fn corr_defect_pins_verbatim() {
        let frozen = diff_names(LANE_FORK, LANE_HEAD, &[REV_PIN, AUDIT_PIN, FIX_PIN]);
        assert!(
            frozen.is_empty(),
            "pinned surfaces drifted inside the window: {frozen:?}"
        );
        let rev = read_anchor(REV_PIN);
        for pin in DEFECT_PINS {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin lost its {pin} assert"
            );
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            assert!(
                row.contains(&format!("| {MARK} |")),
                "{f} ledger row not attributed to {MARK}"
            );
            // Re-aim (merge-corr-w25-fix-cap-lifecycle-rev): integrator flip landed.
            assert!(row.contains("MERGED"), "{f} row should be MERGED-stamped");
        }
    }

    /// The review doc carries the lane's `## Corrective addendum
    /// (corr-w25-fix-cap-lifecycle-rev)` appended at END -- every
    /// F-CLR-REV-* row flipped CLOSED naming its defect pin --
    /// over bytes append-only vs the LANE_FORK blob.
    #[test]
    fn review_doc_addendum() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-fix-cap-lifecycle-rev)"),
            "review doc lacks the corrective addendum"
        );
        for (f, pin) in FINDINGS.iter().zip(DEFECT_PINS.iter()) {
            assert!(
                doc.contains(&format!("{f} | CLOSED")),
                "addendum missing {f} | CLOSED"
            );
            assert!(doc.contains(pin), "addendum missing {pin}");
        }
        let base = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(
            doc.starts_with(&base),
            "review doc must be append-only over the LANE_FORK blob"
        );
        assert!(
            doc.len() > base.len(),
            "review doc must have grown (addendum appended)"
        );
    }

    /// The lane's own window is tight: LANE_FORK is the merge-base
    /// (the window starts exactly at the fork point -- a stray
    /// predecessor lane cannot smuggle a diff past), kernel/src
    /// changes ONLY in space.rs, the pinned pin surfaces are
    /// untouched, the ledger's only delta is the three F-CLR-REV
    /// assignee cells (3 removed / 3 added rows), and the full
    /// diff is confined to the declared surface set.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET-REPLACE-WITH-HEAD",
            "LANE_HEAD must be frozen to the commit asserting it"
        );
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            git(&["rev-parse", LANE_FORK]).trim(),
            "LANE_FORK is not the lane's fork point"
        );
        let ksrc = diff_names(LANE_FORK, LANE_HEAD, &["kernel/src"]);
        assert_eq!(
            ksrc,
            vec![SPACE_RS.to_string()],
            "kernel/src delta must be exactly the healed file: {ksrc:?}"
        );
        let ledger_diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert_eq!(
            removed.len(),
            3,
            "ledger delta must only be the F-CLR-REV rows"
        );
        assert_eq!(
            added.len(),
            3,
            "ledger delta must only be the F-CLR-REV rows"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(
                l.contains("F-CLR-REV"),
                "ledger delta outside F-CLR-REV rows: {l}"
            );
        }
        assert!(
            added.iter().all(|l| l.contains(MARK)),
            "ledger rows must attribute {MARK}"
        );
        let declared = [
            SPACE_RS, REVIEW_DOC, CORR_DOC, SELF_RS, LIB_RS, TRACKER, GITIGNORE, LEDGER, SIDECAR,
        ];
        let mut all = git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")]);
        all.push_str(&git(&["ls-files", "--others", "--exclude-standard"]));
        for name in all.lines().filter(|l| !l.trim().is_empty()) {
            let n = name.trim();
            assert!(
                declared.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "undeclared surface in lane window: {n}"
            );
        }
    }

    /// The lane's bookkeeping admits: TRACK-U END row (or the
    /// successor_admits hatch naming the next lane), the sorted
    /// MODS seat + pair-adjacent ROWS row + END decl in lib.rs, the
    /// CORR doc, the sidecar and its evidence dir, the .gitignore
    /// negations, and the gate evidence files.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("tracker rows");
        assert!(
            last_row == format!("| {ROW} |") || successor_admits(last_row),
            "TRACK-U END row must admit {ROW} or a successor, got {last_row}"
        );
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        assert!(
            row.contains("corr") || row.contains("corr-w25-fix-cap-lifecycle-rev"),
            "TRACK-U row lacks the lane's corr stem"
        );
        let lib = read_anchor(LIB_RS);
        let mods_at = pos(&lib, "const MODS");
        let rows_at = pos(&lib, "const ROWS");
        let mods_end = pos(&lib[mods_at..], "];") + mods_at;
        let rows_end = pos(&lib[rows_at..], "];") + rows_at;
        let mods: Vec<&str> = lib[mods_at..mods_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let rows: Vec<&str> = lib[rows_at..rows_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let mine = format!("r_{MARK}").replace('-', "_");
        let mi = mods
            .iter()
            .position(|m| *m == mine.as_str())
            .expect("MODS missing lane pin");
        // Sorted seat: the admit convention is a locally-sorted
        // seat (pre-existing unsorted pairs elsewhere are ambient).
        assert!(
            mods.get(mi.wrapping_sub(1))
                .map(|p| *p < mine.as_str())
                .unwrap_or(true)
                && mods.get(mi + 1).map(|n| mine.as_str() < *n).unwrap_or(true),
            "MODS seat must be locally sorted"
        );
        let my_row = format!("| {ROW} |");
        let rev_row = "| rev-w25-fix-cap-lifecycle |";
        let ri = rows
            .iter()
            .position(|r| *r == rev_row)
            .expect("rev row seat");
        assert_eq!(
            rows.get(ri + 1).copied(),
            Some(my_row.as_str()),
            "corr row must sit pair-adjacent after the rev row"
        );
        assert!(
            lib.trim_end().ends_with(&format!("pub mod {mine};"))
                /* Re-aim (merge-corr-w25-lsr-doccell): a later lane decl lands at END; successor_admits covers it */
                || crate::successor_admits(lib.trim_end().lines().last().unwrap_or("").trim()),
            "END decl must be {mine} or a successor-admitted later lane decl"
        );
        assert!(
            lib.contains(&format!("/* Re-aim ({MARK}): this lane's END decl */")),
            "missing the lane's END decl Re-aim comment"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc not ASCII");
        for f in FINDINGS {
            assert!(corr.contains(f), "corr doc missing {f}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        for rel in [
            format!("{EVID_DIR}/suite.txt"),
            format!("{EVID_DIR}/rev-flip.txt"),
            format!("{EVID_DIR}/cargo-check.txt"),
            format!("{EVID_DIR}/abi-freeze.txt"),
            format!("{EVID_DIR}/fmt.txt"),
        ] {
            assert!(anchor_path(&rel).exists(), "gate evidence missing: {rel}");
        }
        let ig = read_anchor(GITIGNORE);
        for needle in [
            format!("!{EVID_DIR}/**/*.{{log,txt}}"),
            format!("!{EVID_DIR}/**/*.log"),
            format!("!{EVID_DIR}/**/*.txt"),
            format!("!{SIDECAR}"),
        ] {
            assert!(ig.contains(&needle), ".gitignore missing {needle}");
        }
    }

    /// The review's census pin projected the LIVE cells at merge;
    /// this lane re-derives them at its own head: TRACK-U `| ` rows
    /// grew by exactly the lane's END row, `pub mod ` decls grew by
    /// exactly the lane's END decl, `defect_` fn sites are the fork
    /// total plus this module's own count (which stays zero -- the
    /// names appear only as bare strings, never as `fn` text), and
    /// kernel/src dir_loc grew only by the space.rs heal delta.
    /// Values are re-aimed at this lane's head.
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (corr-w25-fix-cap-lifecycle-rev): 1_217 at fork + 1 row.
        // Re-aim (merge-corr-w25-fix-cap-lifecycle-rev): 1_218 -> 1_221 live.
        assert_eq!(rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ "TRACK-U `| ` row census drifted"); /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_221 -> 1_223 */
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (corr-w25-fix-cap-lifecycle-rev): 1_431 at fork + 1 decl.
        // Re-aim (merge-corr-w25-fix-cap-lifecycle-rev): 1_432 -> 1_435 live.
        assert_eq!(decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ "pub mod decl census drifted"); /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_435 -> 1_437 */
        let src_dir = anchor_path("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for entry in fs::read_dir(&src_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                sites += String::from_utf8_lossy(&body)
                    .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
            .count();
        // Re-aim (corr-w25-fix-cap-lifecycle-rev): fork total 1_420
        // (the review's 1_414 + its own 6), plus this module's own
        // count which must stay zero.
        assert_eq!(mine, 0, "own pin must carry no defect_ fn sites");
        // Re-aim (merge-corr-w25-fix-cap-lifecycle-rev): 1_420 -> 1_438 --
        // three rev pins landed in the merge window (+18 defect-fn).
        assert_eq!(sites, 1_497 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_492 -> 1_497 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_487 -> 1_492 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_479 -> 1_487 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_468 -> 1_473 */ /* Re-aim (merge-corr-w25-space-doors): base 1_466 -> 1_468 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_462 -> 1_466 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_458 -> 1_462 */ /* Re-aim (merge-audit-vm-runloop): base 1_450 -> 1_458 */, "defect_ site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_442 -> 1_450 */
        /* Re-aim (merge-corr-w25-lsr-doccell): base 1_438 -> 1_442 */
        let loc = dir_loc(&anchor_path("kernel/src"));
        // Re-aim (corr-w25-fix-cap-lifecycle-rev): 173_581 at fork
        // + 66 lines of heals in space.rs.
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src dir_loc drifted"); /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    }

    /// Every authored file on this lane is US-ASCII, and each line
    /// the lane adds to a shared surface is ASCII too (the pin
    /// checks the full file where the lane owns it, per-line where
    /// it shares).
    #[test]
    fn added_files_ascii() {
        for rel in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        let lib = read_anchor(LIB_RS);
        for needle in [
            format!(
                "pub mod {mine}",
                mine = format!("r_{MARK}").replace('-', "_")
            ),
            format!("| {ROW} |"),
            format!("/* Re-aim ({MARK}): this lane's END decl */"),
        ] {
            let line = lib
                .lines()
                .find(|l| l.contains(&needle))
                .unwrap_or_else(|| panic!("lib.rs missing {needle}"));
            assert!(line.is_ascii(), "lib.rs line not ASCII: {line}");
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            assert!(row.is_ascii(), "ledger {f} row not ASCII");
        }
    }
}
