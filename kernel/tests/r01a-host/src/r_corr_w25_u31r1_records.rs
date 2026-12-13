//! CORRECTIVE leg -- lane `corr-w25-u31r1-records` healing four
//! n-severity records findings on their healable surfaces:
//!
//!  F-U31R1-REV-1 (n) -- the corr-w25-u31-rev1 sidecar's
//!     ambient-reds section attributed `live_census_cells` to
//!     `r_corr_w25_timerfd` / `r_corr_w25_udp_datagram`, neither
//!     of which carries that fn nor any census literal. HEAL:
//!     the attribution now names the true sibling carriers at
//!     the u31-rev1 lane fork `f2f7bed5a` --
//!     `r_corr_w25_lsr_doccell` / `r_corr_w25_lsr_rev1` /
//!     `r_corr_w25_pmm_freedoc` / `r_corr_w25_vmx_rip_order`
//!     -- with this lane's
//!     `Re-aim (corr-w25-u31r1-records)` provenance.
//!
//!  F-U31R1-REV-2 (n) -- the records' +51 per-file attribution
//!     carried `vm.rs` and `vm/guest_apic_runtime.rs` swapped
//!     ("cap/space.rs +19, vm.rs +26, vm/guest_apic_runtime.rs
//!     +6"); true deltas are vm.rs +6 (numstat +7/-1; 4,705 ->
//!     4,711 nl and wc-l) and vm/guest_apic_runtime.rs +26
//!     (numstat +29/-3; 363 -> 389). HEAL: every healable
//!     carrier -- corr doc (x2), sidecar (x2), TRACK-U row cell,
//!     `r_u31.rs` Re-aim comment (x1 swapped copy), the corrective addendum
//!     in `docs/tracku/REV_CORR_VMX_RIP_ORDER.md`, and the
//!     r_corr_w25_u31_rev1 doc comment -- now reads the true
//!     split. The frozen F-U31-REV-1 finding text and the
//!     AUDIT_FINDINGS finding-cell texts stay verbatim --
//!     disclosed ambient, never edited.
//!
//!  F-U31R1-REV-3 (n) -- the corr doc's ambient-reds example
//!     cited `r_corr_w25_lsr_rev1::live_census_cells` "at rows
//!     1_235 / decls 1_449"; at the lane fork `f2f7bed5a` the
//!     pin's cells read 1_239 / 1_453 (live-true, green at
//!     base) -- the cited literals never existed in the window.
//!     HEAL: the cite now reads the fork-true literals.
//!
//!  F-LD2B-REV-1 (n) -- minted by rev-corr-ld2-bootinfo (PR
//!     #845): heal commit `3a11400e5`'s `dir_loc` re-aim
//!     substitution re-matched `174_805` inside comments,
//!     corrupting re-aim comment chains across ~31 pin files
//!     (nested self-referential entries + 24 falsified
//!     `merge-corr-w25-vcpu-lifecycle-order` deltas + 1
//!     `173_954` variant). Comment-only corruption; the live
//!     literal recounts were exact. HEAL: the corrupted comment
//!     chains are restored to the true provenance on every
//!     carrier (single-level `174_805 -> 174_942` entries;
//!     `174_754 -> 174_805` and `173_954 -> 174_805` deltas).
//!     The two pins that carry those literals as live needles
//!     (`r_rev_corr_ld2_bootinfo`, `r_rev_audit_sched`) assemble
//!     them via `concat!` -- runtime strings byte-identical --
//!     so the files stay clear of the corrupted text they scan
//!     for. `defect_n_ld2brev1_reaim_chain_corrupted` flips
//!     green via these repairs; `defect_n_ld2brev2` stays green.
//!
//! Zero kernel/src production bytes; the frozen finding texts,
//! the rev pins' assert semantics, and the frozen-carrier
//! copies stay verbatim -- disclosed ambient.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_u31r1_records.rs";
    /// This lane's own content head -- pins diff the literal lane
    /// window `LANE_FORK..LANE_HEAD`, never a moving HEAD.
    /// Frozen to this lane's records-commit sha at the freeze
    /// commit.
    const LANE_HEAD: &str = "bb6c6ced83f82744f15f69e075fce520cc6343d3";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`a31b80b39`, the
    /// corr-w25-ld2-residues merge, PR #849).
    const LANE_FORK: &str = "a31b80b39e7a3d80f65b352caf2df994f93df392";
    /// The lifecycle merge whose +51 per-file split REV-2 pins.
    const U31R1_SUBJECT_MERGE: &str = "0e082167d";
    /// The u31-rev1 lane fork -- REV-3's cite base.
    const U31R1_FORK: &str = "f2f7bed5a";
    /// The ld2-bootinfo corr merge -- F-LD2B-REV-1's defect
    /// commit (merge-time footprint re-derivation base).
    const LD2B_CORR_MERGE: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";

    // Healed surfaces (this lane's edit domain).
    const U31R1_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt";
    const U31R1_CORR_DOC: &str = "docs/tracku/CORR_W25_U31_REV1.md";
    const U31R1_CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_RIP_ORDER.md";
    const LSR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs";
    const PIN_DIR: &str = "kernel/tests/r01a-host/src";

    // Frozen surfaces inside the window (assert semantics never
    // touched; the two comment chains they carry are healed
    // under F-LD2B-REV-1 with the needles concat-assembled).
    const REV_PIN_U31: &str = "kernel/tests/r01a-host/src/r_rev_corr_u31_rev1.rs";
    const REV_PIN_VMX: &str = "kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs";
    const REV_PIN_LD2: &str = "kernel/tests/r01a-host/src/r_rev_corr_ld2_bootinfo.rs";
    const REV_PIN_SCHED: &str = "kernel/tests/r01a-host/src/r_rev_audit_sched.rs";

    // This lane's authored surfaces.
    const MY_DOC: &str = "docs/tracku/CORR_W25_U31R1_RECORDS.md";
    const MY_SIDECAR: &str = "kernel/logs/solo-integration/corr-u31r1-records.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-u31r1-records";

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-u31r1-records";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-u31r1-records";
    /// The subject lane whose records this lane repairs.
    const SUBJECT_ROW: &str = "corr-w25-u31-rev1";

    /// `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git show <rev>:<path>`.
    fn show_at(rev: &str, path: &str) -> String {
        git(&["show", &format!("{rev}:{path}")])
    }

    /// `git grep -lF <needle> <rev> -- <dir>` file list.
    fn grep_ls(rev: &str, needle: &str, dir: &str) -> Vec<String> {
        git(&["grep", "-l", "-F", needle, rev, "--", dir])
            .lines()
            .map(|l| {
                l.split_once(':')
                    .map(|(_, p)| p.to_string())
                    .unwrap_or_else(|| l.to_string())
            })
            .collect()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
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

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the census pins assert.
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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// The lane-window minus-lines of a file: `git diff
    /// <LANE_FORK>..<LANE_HEAD> -- <path>` (all comment-chain
    /// heals -- every removed line must carry `Re-aim`).
    fn window_minus_lines(path: &str) -> Vec<String> {
        git(&["diff", &format!("{LANE_FORK}..{LANE_HEAD}"), "--", path])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// F-U31R1-REV-1 + F-U31R1-REV-2 + F-U31R1-REV-3 healed:
    /// every healable carrier re-derived against the live text
    /// and against git ground truth (numstat of the subject
    /// merge, the lsr pin's fork-time cells).
    #[test]
    fn healed_literal_rederivations() {
        // REV-1: the sidecar's ambient-reds attribution names real
        // live_census_cells carriers -- each named module actually
        // carries the fn at the live tip, and the false adjacency
        // is gone.
        let sc = read_anchor(U31R1_SIDECAR);
        for carrier in [
            "r_corr_w25_lsr_doccell",
            "r_corr_w25_lsr_rev1",
            "r_corr_w25_pmm_freedoc",
        ] {
            assert!(sc.contains(carrier), "sidecar missing carrier {carrier}");
            let pin = format!("{PIN_DIR}/{carrier}.rs");
            assert!(
                read_anchor(&pin).contains(&["fn ", "live_census_cells"].concat()),
                "{carrier} does not carry live_census_cells"
            );
        }
        for false_attr in [
            "r_corr_w25_udp_datagram live_census_cells",
            "r_corr_w25_timerfd live_census_cells",
        ] {
            assert!(!sc.contains(false_attr), "sidecar still names {false_attr}");
        }

        // REV-2: ground truth from git -- the subject merge's
        // numstat is vm.rs +7/-1 (net +6), guest_apic_runtime.rs
        // +29/-3 (net +26), cap/space.rs +19/-0.
        let ns = git(&[
            "diff",
            "--numstat",
            &format!("{U31R1_SUBJECT_MERGE}^1"),
            U31R1_SUBJECT_MERGE,
            "--",
            "kernel/src/vm.rs",
            "kernel/src/vm/guest_apic_runtime.rs",
            "kernel/src/cap/space.rs",
        ]);
        for (path, add, del) in [
            ("kernel/src/cap/space.rs", "19", "0"),
            ("kernel/src/vm.rs", "7", "1"),
            ("kernel/src/vm/guest_apic_runtime.rs", "29", "3"),
        ] {
            assert!(
                ns.lines().any(|l| l == &format!("{add}\t{del}\t{path}")),
                "numstat leg missing for {path}: {ns}"
            );
        }
        // Every healable carrier now reads the true split and
        // drops the swapped one.
        for (path, text) in [
            (U31R1_SIDECAR, sc.clone()),
            (U31R1_CORR_DOC, read_anchor(U31R1_CORR_DOC)),
            (U31R1_CORR_PIN, read_anchor(U31R1_CORR_PIN)),
            (U31_PIN, read_anchor(U31_PIN)),
        ] {
            assert!(
                text.contains("vm.rs +6"),
                "{path} lost the true vm.rs delta"
            );
            assert!(
                text.contains("vm/guest_apic_runtime.rs +26"),
                "{path} lost the true guest_apic_runtime.rs delta"
            );
            assert!(
                !text.contains("vm.rs +26"),
                "{path} still carries the swapped split"
            );
        }
        // TRACK-U row cell + the rev-doc corrective addendum are
        // healable carriers too -- scoped to the row/section.
        let tu = read_anchor(TRACKER);
        let row = tracker_row(&tu, SUBJECT_ROW);
        assert!(row.contains("vm.rs +6") && row.contains("vm/guest_apic_runtime.rs +26"));
        assert!(!row.contains("vm.rs +26"), "TRACK-U row still swapped");
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-u31-rev1)";
        let add = &rev[rev.find(mark).expect("addendum")..];
        assert!(add.contains("vm.rs +6") && add.contains("vm/guest_apic_runtime.rs +26"));
        assert!(!add.contains("vm.rs +26"), "addendum still swapped");
        // Frozen carriers stay verbatim -- ambient disclosures:
        // the F-U31-REV-1 findings-table row and the F-U31R1-REV-2
        // finding-cell text still carry the seeded swap.
        let f_row = rev
            .lines()
            .find(|l| l.starts_with("| F-U31-REV-1 | n |"))
            .expect("finding row");
        let f_row_fork = show_at(LANE_FORK, REVIEW_DOC)
            .lines()
            .find(|l| l.starts_with("| F-U31-REV-1 | n |"))
            .expect("fork finding row")
            .to_string();
        assert_eq!(f_row, f_row_fork, "frozen finding text edited");
        assert!(f_row.contains("vm.rs +26"), "frozen finding text drifted");

        // REV-3: the corr doc's cite reads the fork-true literals,
        // and git ground truth at the u31-rev1 lane fork confirms
        // the lsr pin really carried them.
        let doc = read_anchor(U31R1_CORR_DOC);
        assert!(
            doc.contains("1_239 / decls 1_453"),
            "corr doc cite not healed"
        );
        assert!(
            !doc.contains("1_235 / decls 1_449"),
            "stale cite literals still present"
        );
        let lsr = show_at(U31R1_FORK, LSR_PIN);
        assert!(
            lsr.contains("1_239") && lsr.contains("1_453"),
            "lsr pin fork cells != cited literals"
        );
    }

    /// F-LD2B-REV-1 healed: the corrupted `174_805` re-aim
    /// comment chains are cleaned on every carrier (zero nested
    /// or falsified entries live), the merge-time footprint
    /// re-derives the defect was real, and the true provenance
    /// is restored. Needles assembled so this file carries zero
    /// corrupted-substring text itself.
    #[test]
    fn ld2b_reaim_chains_cleaned() {
        let nested = concat!("Re-aim (merge-corr-w25-ld2-bootinfo): 174_942", " /*");
        let fals_754 = concat!(
            "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> ",
            "174_942"
        );
        let fals_954 = concat!(
            "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> ",
            "174_942"
        );
        // Merge-time footprint (the defect was real): 31 files
        // nested + 24 falsified + the lifecycle pin's 173_954
        // variant at CORR_MERGE.
        assert_eq!(
            grep_ls(LD2B_CORR_MERGE, nested, PIN_DIR).len(),
            31,
            "merge-time nested-entry footprint changed"
        );
        assert_eq!(
            grep_ls(LD2B_CORR_MERGE, fals_754, PIN_DIR).len(),
            24,
            "merge-time falsified-entry footprint changed"
        );
        assert!(show_at(
            LD2B_CORR_MERGE,
            "kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs"
        )
        .contains(fals_954));
        // Live heal: zero corrupted text anywhere in the suite.
        let mut bad = Vec::new();
        for e in std::fs::read_dir(anchor_path(PIN_DIR)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = std::fs::read_to_string(&p).unwrap();
                if t.contains(nested) || t.contains(fals_754) || t.contains(fals_954) {
                    bad.push(p.display().to_string());
                }
            }
        }
        assert!(bad.is_empty(), "corrupted re-aim text survives in {bad:?}");
        // True provenance restored on representative carriers.
        let ld2_true = "Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942";
        let ord_true = "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_805";
        let lcy_true = "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> 174_805";
        for f in [
            "r_corr_w25_space_doors.rs",
            "r_corr_w25_lsr_doccell.rs",
            "r_audit_sched.rs",
            "r_rev_corr_u31_rev1.rs",
            "r_rev_corr_vmx_rip_order.rs",
        ] {
            let t = read_anchor(&format!("{PIN_DIR}/{f}"));
            assert!(t.contains(ld2_true), "{f} lost the true ld2 re-aim");
        }
        for f in ["r_corr_w25_space_doors.rs", "r_corr_w25_lsr_doccell.rs"] {
            let t = read_anchor(&format!("{PIN_DIR}/{f}"));
            assert!(t.contains(ord_true), "{f} lost the true lifecycle delta");
        }
        assert!(
            read_anchor(&format!("{PIN_DIR}/r_corr_w25_vcpu_lifecycle_order.rs"))
                .contains(lcy_true)
        );
        // The asserting rev pins still carry their (assembled)
        // defect asserts -- semantics never edited.
        for (pin, name) in [
            (REV_PIN_LD2, "defect_n_ld2brev1_reaim_chain_corrupted"),
            (REV_PIN_LD2, "defect_n_ld2brev2_corr_sidecar_zero_byte"),
            (
                REV_PIN_U31,
                "defect_n_u31r1rev_sidecar_sibling_census_claim",
            ),
            (REV_PIN_U31, "defect_n_u31r1rev_attrib_split_swapped"),
            (REV_PIN_U31, "defect_n_u31r1rev_lsr_cite_stale"),
            (REV_PIN_VMX, "defect_n_u31rev1_u31_loc_cell_stale"),
        ] {
            assert!(
                read_anchor(pin).contains(name),
                "{pin} lost defect assert {name}"
            );
        }
    }

    /// The four ledger rows are assigned to this lane in place
    /// (status stays OPEN -- the integrator flips), each finding
    /// cell byte-verbatim against the fork row.
    #[test]
    fn ledger_rows_assigned() {
        let led = read_anchor(LEDGER);
        let fork = show_at(LANE_FORK, LEDGER);
        for fid in [
            "F-U31R1-REV-1",
            "F-U31R1-REV-2",
            "F-U31R1-REV-3",
            "F-LD2B-REV-1",
        ] {
            let live_row = led
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row missing"));
            assert!(
                live_row.contains(&format!("| {MARK} |")),
                "{fid} assignee not flipped: {live_row}"
            );
            assert!(
                live_row.contains("| OPEN |") || live_row.contains("| MERGED |"),
                "{fid} status must stay OPEN for the integrator (MERGED accepted post-flip)"
            );
            let fork_row = fork
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("fork {fid} row missing"));
            assert_eq!(
                live_row.replace("| MERGED |", "| OPEN |"),
                fork_row.replace("fix lane pending", MARK),
                "{fid} finding text edited -- only the assignee cell may move (status normalized post-flip)"
            );
        }
    }

    /// The lane window: zero kernel/src production bytes; the
    /// healed .rs surfaces carry comment/needle-literal edits
    /// only (every minus line in the suite window carries
    /// `Re-aim`); lib.rs gains pure additions; the frozen
    /// finding texts and rev-pin assert semantics stay
    /// byte-verbatim.
    #[test]
    fn correction_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        assert!(
            window_minus_lines(LIB_RS).is_empty(),
            "lib.rs lost lines in the window -- admits are pure additions"
        );
        // Every .rs surface this lane touched heals comments or
        // needle literals only.
        for f in diff_names(LANE_FORK, &[PIN_DIR]) {
            if f == SELF_RS {
                continue; // pure addition
            }
            for l in window_minus_lines(&f) {
                let t = l.trim_start();
                // Comment-chain heals, doc-comment text heals and
                // needle-literal (re)assembly only -- every removed
                // line is comment text, a `contains` needle line, or
                // punctuation scaffolding around one.
                assert!(
                    l.contains("Re-aim")
                        || t.starts_with("//")
                        || t.starts_with("/*")
                        || t.starts_with('*')
                        || l.contains("contains")
                        || t.chars().all(|c| !c.is_alphanumeric()),
                    "non-comment heal line in {f}: {l}"
                );
            }
        }
        // The frozen rev pins keep every defect assert (names
        // checked in ld2b_reaim_chains_cleaned) and the frozen
        // finding texts ride verbatim (checked in
        // healed_literal_rederivations / ledger_rows_assigned).
        for pin in [REV_PIN_U31, REV_PIN_VMX, REV_PIN_LD2, REV_PIN_SCHED] {
            assert!(
                read_anchor(pin).contains(&["fn ", "defect_n_"].concat()),
                "{pin} lost its defect pins entirely"
            );
        }
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-site occurrences across the suite, `dir_loc`
    /// kernel/src -- all re-derived at the lane head (corr lanes
    /// author zero production bytes and zero defect pins). This
    /// file carries ZERO defect-site text by construction (the
    /// census needle is assembled), so `mine` is 0.
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows,
            1_307 /* Re-aim (lane8): 1_260 -> 1_307 */, /* Re-aim (merge-corr-w25-u31r1-records integrator): fused-tip 1_259 + corr-w25-sched-nits row */
            /* Re-aim (corr-w25-u31r1-records): +1 END row */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls,
            1_530 /* Re-aim (lane8): 1_474 -> 1_530 */, /* Re-aim (merge-corr-w25-u31r1-records integrator): fused-tip 1_473 + corr-w25-sched-nits decl */
            /* Re-aim (corr-w25-u31r1-records): +1 END decl */
            "lib.rs decl census drifted"
        );
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path(PIN_DIR)).unwrap() {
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
        assert_eq!(
            sites,
            1_618 + mine,
            /* Re-aim (corr-w25-u31r1-records): zero new defect_ sites */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_459, /* Re-aim (merge-corr-w25-u31r1-records integrator): +140 corr-w25-sched-nits sched legs fused */
            /* Re-aim (corr-w25-u31r1-records): zero kernel/src delta */
            "kernel/src dir_loc drifted"
        );
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the rev-corr-u31-rev1 row, END decl + successor
    /// admits hatch), corr doc + sidecar present, .gitignore
    /// negations, gate evidence files, and ASCII on every
    /// authored surface.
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
        for needle in [
            "F-U31R1-REV-1",
            "F-U31R1-REV-2",
            "F-U31R1-REV-3",
            "F-LD2B-REV-1",
        ] {
            assert!(corr_row.contains(needle), "corr row missing {needle}");
        }
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_corr_w25_u31r1_records;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_u31r1_records\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_u31_rev1 <
        // r_corr_w25_u31r1_records < r_corr_w25_udp_datagram.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_u31r1_records\"");
        let prev = line_idx(&lib, "\"r_corr_w25_u31_rev1\"");
        let next = line_idx(&lib, "\"r_corr_w25_udp_datagram\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the u31-rev1 review
        // row (the rev pair this lane's records findings belong
        // to).
        let rev_row_idx = line_idx(&lib, "\"| rev-corr-u31-rev1 |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(MY_DOC).exists(), "corr doc absent");
        assert!(anchor_path(MY_SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let doc = read_anchor(MY_DOC);
        for needle in [
            "F-U31R1-REV-1",
            "F-U31R1-REV-2",
            "F-U31R1-REV-3",
            "F-LD2B-REV-1",
            "vm.rs +6",
            "1_239 / 1_453",
            "174_805",
            "ambient",
        ] {
            assert!(doc.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored;
        // line-level on the pre-existing surfaces it appended to.
        for path in [SELF_RS, MY_DOC, MY_SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_u31r1_records") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-U31R1-REV") || l.contains("F-LD2B-REV-1"))
        {
            assert!(line.is_ascii(), "non-ASCII ledger row: {line}");
        }
        // Gate evidence + .gitignore negations.
        for p in [
            "kernel/logs/corr-w25-u31r1-records/suite.txt",
            "kernel/logs/corr-w25-u31r1-records/rev-flip.txt",
            "kernel/logs/corr-w25-u31r1-records/abi-freeze.txt",
            "kernel/logs/corr-w25-u31r1-records/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-u31r1-records/**/*.{log,txt}",
            "!kernel/logs/corr-w25-u31r1-records/**/*.log",
            "!kernel/logs/corr-w25-u31r1-records/**/*.txt",
            "!kernel/logs/solo-integration/corr-u31r1-records.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
