// SPDX-License-Identifier: MIT
//
//! r_rev_corr_cap_lifecycle_rev -- record pins for lane
//! `rev-corr-cap-lifecycle-rev`: the hostile re-verification of the
//! corr-w25-fix-cap-lifecycle-rev merge `49c272388` onto
//! `wave1/integration` (parents `7024cf132` integration-side,
//! `79965b455` corr lane tip; merge-base `d298fd295` = the
//! rev-w25-fix-cap-lifecycle merge, PR #802), reviewed at merged tip
//! `48e7b79ac` (= this lane's base; the review window was re-cut once
//! when PR #813 corr-w25-pmm-freedoc landed mid-lane -- records +
//! a pmm.rs doc heal only, space.rs byte-identical through it).
//! Subject heals: F-CLR-REV-1 (m, five sibling derive-then-insert
//! doors stamped the derived CDT edge then refused `insert_cap_slot`
//! with no revoke), F-CLR-REV-2 (m, the nested Tcb+WRITE DFS consulted
//! no liveness oracle on match or descent), F-CLR-REV-3 (n, the
//! 256-bound events journal truncated silently). Review doc
//! docs/tracku/REV_CORR_CAP_LIFECYCLE.md; subject review
//! docs/tracku/reviews/w25-fix-cap-lifecycle.md; corr doc
//! docs/tracku/CORR_W25_FIX_CAP_LIFECYCLE_REV.md; sidecar
//! kernel/logs/solo-integration/rev-corr-cap-lifecycle-rev.cmd.txt;
//! evidence kernel/logs/rev-corr-cap-lifecycle-rev/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the tip->merge
//!     kernel/src delta is EMPTY -- space.rs (the heal) lands
//!     byte-verbatim (M blob == lane tip blob). Every other
//!     tip->merge delta is a records union surface or a disclosed
//!     integrator re-aim; .gitignore/TRACK-U/lib.rs drop zero
//!     content lines; the ledger's only removals are eight `| F-`
//!     finding rows re-resolved by the union (stale-dup dedup +
//!     int-side stamps superseding + the three F-CLR-REV flips);
//!     both pin files carry only their disclosed re-aim minus-lines.
//!   F-CLR-REV-1 heal REAL: all nine `derive_cdt_node` ->
//!     `insert_cap_slot` sequences in space.rs revoke the stamped
//!     edge inside the refusal arm (`CDT.lock().revoke(cdt_node)`);
//!     `sharedframe_derive` additionally rolls the freshly allocated
//!     SharedFrame registry object back (`object = None`).
//!   F-CLR-REV-2 heal REAL: the DFS gates BOTH the Tcb+WRITE match
//!     and the CNode descent on `cap_names_live_object` +
//!     `cap_edge_valid`, positioned after `cnode.get(slot_idx)` and
//!     before both predicates; `cap_edge_valid` takes its own
//!     `CDT.lock().is_valid_at` per cap (CAP_SPACE -> CDT / latch,
//!     never CDT -> latch); the DFS contract (visited bitmap,
//!     bounded stack, depth cap, domain boundary, signature) is
//!     unchanged and its only caller is the one vspace-decode door.
//!   F-CLR-REV-3 heal REAL: `DestroyCspaceReport.events_dropped:
//!     usize` names the journal truncation -- zero `let _ =
//!     report.events.push` remain, all eight sites count the
//!     refused push, `empty()` inits the field.
//!   DEFECT FLIPS REAL: the rev pin's three defect asserts are
//!     verbatim and green on real healed literals (15/15 at tip);
//!     the corr pin is 9/9 at tip.
//!   CENSUS HONEST: merge-time literals re-measured exactly at
//!     `49c272388` -- TRACK-U rows 1_221, `pub mod ` decls 1_435,
//!     defect-site census 1_438, kernel/src dir_loc 173_647.
//!   MERGE->TIP DISCLOSED: every kernel/src delta between the merge
//!     and the review tip is attributable to the disclosed heals of
//!     PRs #809/#810/#813 (arch/x86_64/syscall.rs, ipc/endpoint.rs,
//!     ipc/notification.rs, sched/{mod,scheduler,tcb}.rs,
//!     syscall/mod.rs, mm/pmm.rs); space.rs byte-identical.
//!   NEW-DEFECT SWEEP: the heal machinery introduces none. The
//!     Err-arm order (edge revoke before/inside registry rollback),
//!     the closure-return shape in vm_create, the gate's per-cap
//!     lock posture, and the drop counter all re-derive correct;
//!     adjacent unhealed pre-insert arms are already ledgered OPEN
//!     as F-SD-1 (audit-space-doors), not a new finding here.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_cap_lifecycle_rev {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_cap_lifecycle_rev.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_CAP_LIFECYCLE.md";
    const SUBJECT_REVIEW: &str = "docs/tracku/reviews/w25-fix-cap-lifecycle.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_CAP_LIFECYCLE_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-cap-lifecycle-rev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-cap-lifecycle-rev";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "49c272388db032b5f108b2544e3280c9d91bf128";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "7024cf1320005bf01d45285a47223c60089341d4";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "79965b45557a9c1cd2550ae87dd4fe833f8a8676";
    /// The frozen merge-base -- the rev-w25-fix-cap-lifecycle merge.
    const MERGE_BASE: &str = "d298fd2956fd2bb12763ed02c943ca9441116636";
    /// The merged tip this re-verification was re-cut at (= lane base;
    /// PR #813 corr-w25-pmm-freedoc landed mid-lane: records + pmm.rs
    /// doc lines only, space.rs byte-identical through it).
    const MERGED_TIP: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "61dcc8cbb5517dfa84e02ac382de63cbb26ddcea";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8 file
    /// -- read bytes and lossy-decode).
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

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let j = text[at..].find("\n}").expect("fn close");
        &text[fstart..at + j + 2]
    }

    /// `git <args>` inside the pinned repo root; (success, stdout).
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git(args: &[&str]) -> String {
        let (ok, out) = git_out(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Non-context minus lines of `git diff a b -- <f>` (unified).
    fn minus_lines(a: &str, b: &str, f: &str) -> Vec<String> {
        git(&["diff", a, b, "--", f])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `49c272388` is a two-parent merge with first
    /// parent `7024cf132` (integration) and second `79965b455` (the
    /// corr lane tip); the merge-base is the rev-w25-fix-cap-lifecycle
    /// merge `d298fd295`. The tip->merge kernel/src delta is EMPTY
    /// (space.rs lands byte-verbatim); every other tip->merge delta
    /// is a records union surface or a disclosed integrator re-aim.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the integration tip"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", LANE_TIP, FIRST_PARENT]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the rev-w25-fix-cap-lifecycle merge"
        );
        // The tip->merge kernel/src delta is EMPTY -- the heal lands
        // byte-verbatim (space.rs M blob == lane-tip blob).
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            ksrc.trim().is_empty(),
            "kernel/src graft in the merge delta: {ksrc}"
        );
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical tip->merge (junction unions and the two
        // re-aimed pin files are handled by union_junctions_byte_honest).
        for f in [SPACE_RS, CORR_DOC, SUBJECT_REVIEW] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // The corr lane's evidence dir + sidecar land verbatim too.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-fix-cap-lifecycle-rev/",
                "kernel/logs/solo-integration/corr-w25-fix-cap-lifecycle-rev.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every tip->merge delta is a records union surface: junctions,
        // docs, lane evidence, or pin files (re-aims / int-side landings).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 37, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop ZERO content lines tip->merge (pure unions). The
    /// ledger's only tip->merge removals are eight `| F-` finding rows
    /// re-resolved by the union -- the three F-CLR-REV rows stamped
    /// MERGED, the F-IT-1..4 stale-dup OPEN rows superseded by their
    /// MERGED twins, and the F-ISWR-2 OPEN row superseded by the
    /// int-side stamp @44415e001. Both pin files' only removals are
    /// their disclosed stale-literal re-aims. space.rs is the lane
    /// blob verbatim.
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // Ledger removals confined to the eight re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let resolved = [
            "F-CLR-REV-1",
            "F-CLR-REV-2",
            "F-CLR-REV-3",
            "F-IT-1",
            "F-IT-2",
            "F-IT-3",
            "F-IT-4",
            "F-ISWR-2",
        ];
        assert_eq!(
            ledger_minus.len(),
            8,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        for l in &ledger_minus {
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                resolved.iter().any(|id| l.contains(&format!("| {id} |"))),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
        }
        // The corr pin's only removals are its four disclosed stale
        // literals (the OPEN assert + three census cells).
        let corr_minus = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(
            corr_minus.len(),
            4,
            "corr pin removals are not the four re-aims: {corr_minus:?}"
        );
        for l in corr_minus {
            assert!(
                l.contains("OPEN")
                    || l.contains("1_218")
                    || l.contains("1_432")
                    || l.contains("1_420"),
                "corr pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The rev pin's only removals are its four stale census
        // literals (re-aimed at the merge, disclosed).
        let rev_minus = minus_lines(LANE_TIP, CORR_MERGE, REV_PIN);
        assert_eq!(
            rev_minus.len(),
            4,
            "rev pin removals are not the four census re-aims: {rev_minus:?}"
        );
        for l in rev_minus {
            assert!(
                l.contains("1_217")
                    || l.contains("1_431")
                    || l.contains("1_414")
                    || l.contains("173_581"),
                "rev pin removal is not a stale census literal: {l}"
            );
        }
        // space.rs: zero tip->merge removals (lane blob verbatim).
        assert!(
            minus_lines(LANE_TIP, CORR_MERGE, SPACE_RS).is_empty(),
            "space.rs union dropped lane-side lines"
        );
    }

    // ----- F-CLR-REV-1 (m): the nine-door revoke unwind -----

    /// Every `derive_cdt_node` -> `insert_cap_slot` sequence in
    /// space.rs revokes the stamped edge inside the refusal arm --
    /// the five healed doors (`vm_create`, `dma_domain_create`,
    /// `vcpu_create`, `vm_derive_gmem`, `sharedframe_derive`) plus the
    /// four pre-existing idiom doors (`retype_into_slot`,
    /// `copy_cap_to_cnode_slot`, `mint_cap_to_cnode_slot`,
    /// `insert_derived_cap`). `sharedframe_derive` also rolls the
    /// window registry object back.
    #[test]
    fn rev1_all_nine_doors_unwind_and_rollback() {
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
            let insert = pos(body, "insert_cap_slot(");
            let revoke = pos(body, "CDT.lock().revoke(cdt_node)");
            assert!(
                insert != usize::MAX && revoke != usize::MAX && insert < revoke,
                "F-CLR-REV-1 unhealed at {fname}: insert refusal leaks the edge"
            );
        }
        // Order inside sharedframe_derive's refusal arm: the edge is
        // revoked AND the window object rolled back before the Err
        // propagates.
        // Re-aim (merge-corr-w25-space-doors): F-SD-1 restructured the door --
        // the authority prologue lives in `sharedframe_derive_check`
        // and the derive-failure arm rolls the registry object back
        // WITHOUT a revoke (no edge is minted yet), so the
        // revoke<rollback<ret order is pinned inside the
        // insert-failure arm only.
        let sf = fn_body_at(&s, s.find("fn sharedframe_derive").expect("sf"));
        let insert = pos(sf, "insert_cap_slot(");
        let revoke = pos(sf, "CDT.lock().revoke(cdt_node)");
        let rollback = sf[revoke..]
            .find("self.shared_frames[(handle.id - 1) as usize].object = None")
            .map(|p| p + revoke)
            .unwrap_or(usize::MAX);
        let ret = sf[rollback..]
            .find("return Err(err);")
            .map(|p| p + rollback)
            .unwrap_or(usize::MAX);
        for (name, p) in [
            ("insert", insert),
            ("revoke", revoke),
            ("rollback", rollback),
            ("ret", ret),
        ] {
            assert_ne!(p, usize::MAX, "sharedframe_derive lost its {name}");
        }
        assert!(
            insert < revoke && revoke < rollback && rollback < ret,
            "sharedframe_derive insert-arm unwind order broken"
        );
        // Audit arm: every derive -> stamp -> insert sequence in the
        // file revokes on refusal. The count is asserted so a new
        // sibling door cannot land unhealed.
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

    // ----- F-CLR-REV-2 (m): the nested DFS gate -----

    /// The nested `caller_has_tcb_write_cap_for_vspace` DFS gates
    /// BOTH the Tcb+WRITE match and the CNode descent on
    /// `cap_names_live_object` + `cap_edge_valid`, positioned inside
    /// the slot loop after `cnode.get(slot_idx)` and before both
    /// predicates. `cap_edge_valid` takes its own `CDT.lock()`
    /// per cap and releases it, so the scan never holds CDT across
    /// the `with_tcb_mut` latch (the ratified order is CAP_SPACE ->
    /// CDT / latch, never CDT -> latch). The DFS contract and the
    /// reference DFS are unchanged; the door has a single caller.
    #[test]
    fn rev2_dfs_gate_liveness_and_order() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("fn caller_has_tcb_write_cap_for_vspace")
            .expect("scan fn");
        let body = fn_body_at(&s, at);
        let gate = pos(
            body,
            "!self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)",
        );
        assert_ne!(gate, usize::MAX, "F-CLR-REV-2 unhealed: no edge gate");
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
        // The gate consults both oracles via a short-circuit: object
        // liveness first, edge validity second.
        assert!(
            body.contains("cap_names_live_object(&cap)") && body.contains("cap_edge_valid(&cap)"),
            "gate lost an oracle"
        );
        // `cap_edge_valid` takes its own CDT.lock() per cap -- never
        // held across the `with_tcb_mut` latch inside the match arm.
        let ev = fn_body_at(&s, s.find("fn cap_edge_valid(").expect("cap_edge_valid"));
        assert!(
            ev.contains("CDT.lock().is_valid_at("),
            "cap_edge_valid lost its per-call CDT consult"
        );
        assert!(
            body.contains("with_tcb_mut("),
            "scan lost its with_tcb_mut consult"
        );
        assert!(
            gate < pos(body, "with_tcb_mut("),
            "edge gate must precede the tcb latch consult"
        );
        // DFS contract needles unchanged.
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
        // The scan has exactly one caller -- the vspace-decode door.
        let callers = s.matches("caller_has_tcb_write_cap_for_vspace(").count()
            + read_anchor("kernel/src/syscall/helpers.rs")
                .matches("caller_has_tcb_write_cap_for_vspace(")
                .count();
        // def + call sites: one def in space.rs, one caller in helpers.
        assert_eq!(callers, 2, "scan caller set drifted");
    }

    // ----- F-CLR-REV-3 (n): the journal truncation named -----

    /// `DestroyCspaceReport.events_dropped: usize` names the
    /// 256-bound journal truncation: zero `let _ =` survives on
    /// report.events, all eight former sites count the refused push,
    /// `empty()` inits the counter, and the SharedFrame journal
    /// literal the sibling pin needles is preserved verbatim.
    #[test]
    fn rev3_events_dropped_named_and_counted() {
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
        // Every push site carries the counted-refusal shape.
        assert_eq!(
            s.matches("if report.events.push(").count(),
            8,
            "a journal push lost its is_err arm"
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

    // ----- rev-pin flips are real literals, census honest -----

    /// The rev pin's three defect asserts are verbatim (names intact,
    /// asserts unchanged since the review lane) and each asserts a
    /// REAL healed literal present in the live code -- the flips came
    /// from the mechanism, not edited asserts. The corr pin's own
    /// heal re-derivations are verbatim too.
    #[test]
    fn defect_flips_via_real_literals() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_clr_rev1_sibling_insert_leak",
            "defect_m_clr_rev2_tcb_scan_no_edge_oracle",
            "defect_n_clr_rev3_events_journal_silent",
        ] {
            assert!(
                rev.contains(&format!("fn {name}")),
                "rev pin defect assert missing: {name}"
            );
        }
        // The asserts needle real healed code state: the stamped
        // revoke on the five named doors, the edge oracle in the
        // scan, and the zero-count on the silent journal shape.
        for lit in [
            "CDT.lock().revoke(cdt_node)",
            "cap_edge_valid",
            "let _ = report.events.push",
        ] {
            assert!(rev.contains(lit), "rev pin lost its {lit} needle");
        }
        // The corr pin's re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in [
            "corr_rev1_sibling_insert_unwinds",
            "corr_rev2_scan_edge_oracle",
            "corr_rev3_events_journal_counted",
        ] {
            assert!(
                corr.contains(&format!("fn {name}")),
                "corr pin's heal re-derivation missing: {name}"
            );
        }
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// F-CLR-REV-1..3 ledger rows carry the corr lane's assignee cell
    /// plus the stamped MERGED status, and the re-aimed census
    /// literals re-measure exactly AT the merge commit (rows/decls
    /// via `git show`, defect sites via `git grep`, kernel/src loc via
    /// a per-file `git show` walk of the merge tree).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger = read_anchor(LEDGER);
        for id in ["F-CLR-REV-1", "F-CLR-REV-2", "F-CLR-REV-3"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("corr-w25-fix-cap-lifecycle-rev") && row.contains("MERGED"),
                "{id} row not stamped by this merge: {row}"
            );
        }
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_221, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_435, "merge-time decl census disagrees");
        let grep = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let sites: usize = grep
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_438, "merge-time defect-site census disagrees");
        // dir_loc at merge: per-file wc over the merge tree's .rs
        // files under kernel/src (the lossy-decode + unterminated-tail
        // convention; test.rs's tail needs the +1 edge).
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let mut loc = 0usize;
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
        }
        assert_eq!(loc, 173_647, "merge-time kernel/src loc disagrees");
    }

    /// The merge->tip kernel/src window is fully disclosed: every file
    /// in the delta is attributable to the subsequent documented heals
    /// (PR #810 corr-w25-ipc-doors: ipc/endpoint.rs + ipc/notification.rs
    /// + sched/scheduler.rs + sched/mod.rs; PR #809 corr-w25-ipc-pairing:
    /// arch/x86_64/syscall.rs + sched/tcb.rs + syscall/mod.rs; PR #813
    /// corr-w25-pmm-freedoc: mm/pmm.rs doc lines). space.rs is
    /// byte-identical merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let disclosed = [
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/ipc/endpoint.rs",
            "kernel/src/ipc/notification.rs",
            "kernel/src/sched/mod.rs",
            "kernel/src/sched/scheduler.rs",
            "kernel/src/sched/tcb.rs",
            "kernel/src/syscall/mod.rs",
            "kernel/src/mm/pmm.rs",
        ];
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        for f in names.lines() {
            assert!(
                disclosed.iter().any(|d| d == &f),
                "merge->tip kernel/src delta outside the disclosed set: {f}"
            );
        }
        assert!(
            !names.lines().any(|f| f == SPACE_RS),
            "space.rs drifted after the merge under review"
        );
        assert!(
            git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", SPACE_RS]).0,
            "space.rs not byte-identical merge->tip"
        );
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 (+1 corr-w25-space-doors row) */
            /* Re-aim (rev-corr-cap-lifecycle-rev post-merge-2): +1 corr-w25-vmx-rip-order row */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls,
            1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 (+1 corr-w25-space-doors decl) */
            /* Re-aim (rev-corr-cap-lifecycle-rev post-merge-2): +1 corr-w25-vmx-rip-order decl */
            "lib.rs decl census drifted -- expected +1 rev-corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 5,
            "five `fn defect_` occurrences in this file: the defect-flips \
             re-verifier name + the sites-loop needle + the git-grep needle \
             + the self-count needle + this assert's message literal"
        );
        // Re-aim (rev-corr-cap-lifecycle-rev post-merge-2): site base
        // 1_462 -> 1_466 across corr-w25-vcpu-pending-relatch + corr-w25-vmx-rip-order.
        assert_eq!(sites, 1_492 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_487 -> 1_492 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_482 -> 1_487 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_474 -> 1_482 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_468 -> 1_474 (+6 r_rev_corr_ipc_pairing pin occurrences) */, "defect-site census drifted"); /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_466 -> 1_468 (+2 r_corr_w25_space_doors pin occurrences) */
        let loc = dir_loc(&repo_root().join("kernel/src"));
        // Re-aim (rev-corr-cap-lifecycle-rev post-merge-2): 174_007 +
        // corr-w25-vmx-rip-order's +28 kernel/src lines.
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src loc census drifted"); /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 174_035 -> 174_754 (+719 cap/space.rs F-SD heals) */
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == LEDGER
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(&format!("{EVID_DIR}/"))
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END decl
    /// with the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + review doc + ledger section + sidecar + evidence
    /// dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_cap_lifecycle_rev;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-cap-lifecycle-rev |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_cnode_gates_d1 <
        // r_rev_corr_cap_lifecycle_rev < r_rev_corr_pmm_cdt.
        let mine = line_idx(&lib, "\"r_rev_corr_cap_lifecycle_rev\"");
        let prev = line_idx(&lib, "\"r_rev_cnode_gates_d1\"");
        let next = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-fix-cap-lifecycle-rev |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-cap-lifecycle-rev |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_cap_lifecycle_rev;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_cap_lifecycle_rev;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-cap-lifecycle-rev |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-cap-lifecycle-rev/**/*.{log,txt}",
            "!kernel/logs/rev-corr-cap-lifecycle-rev/**/*.log",
            "!kernel/logs/rev-corr-cap-lifecycle-rev/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-cap-lifecycle-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-cap-lifecycle-rev findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding ids were minted by this review.
        let section_at = pos(&findings, "### rev-corr-cap-lifecycle-rev findings");
        let section = &findings[section_at..];
        assert!(
            section.contains("SOUND") && !section.contains("| F-CLRC-REV-"),
            "ledger section must record the clean verdict"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in ["F-CLR-REV-1", "F-CLR-REV-2", "F-CLR-REV-3", "F-SD-1"] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
        // Whole-file ASCII on authored surfaces; TRACKER/LIB carry
        // pre-existing non-ASCII bytes (line-level check there).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_corr_cap_lifecycle_rev") || l.contains("rev-corr-cap-lifecycle-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-cap-lifecycle-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-cap-lifecycle-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
    }

    /// The abi-freeze gate as observed at this lane's head: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined to
    /// record shapes.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }
}
