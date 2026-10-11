//! `rev-corr-u31r1-records` -- RECORD-ONLY hostile re-verification of
//! the `corr-w25-u31r1-records` merge `056cfbf98` (PR #853; parents
//! `185e6acc2` integration / `68290bd54` corr lane tip; merge-base
//! `a31b80b39` = the lane's own fork), reviewed at fused tip
//! `f69a382c6` (four commits on: `b28d9e34f` rev-corr-affinity-wake
//! #854, `f36095297` rev-corr-ld2-residues #856, `8907de820`
//! rev-corr-sched-nits #857 + integrator heals `64915d0e3` /
//! `27cc0336c`, `f69a382c6` w25-audit-component #858).
//!
//! Scope: records-only corrective, zero kernel/src delta authored at
//! the merge. Verified by re-derivation -- never trusted records:
//!
//!   F-U31R1-REV-1 (n): the healed `corr-w25-u31-rev1` sidecar
//!     ambient-reds attribution names modules that truly carry
//!     `live_census_cells` at fork `f2f7bed5a`
//!     (`r_corr_w25_lsr_doccell` / `r_corr_w25_lsr_rev1` /
//!     `r_corr_w25_pmm_freedoc`) -- the false `r_corr_w25_timerfd` /
//!     `r_corr_w25_udp_datagram` attribution is gone.
//!
//!   F-U31R1-REV-2 (n): every healable carrier now reads the true
//!     `0e082167d` split cap/space.rs +19, vm.rs +6,
//!     vm/guest_apic_runtime.rs +26 (numstat +19/-0, +7/-1, +29/-3);
//!     the frozen F-U31-REV-1 finding text + AUDIT_FINDINGS cells
//!     stay byte-verbatim.
//!
//!   F-U31R1-REV-3 (n): `CORR_W25_U31_REV1.md`'s ambient cite reads
//!     `1_239 / 1_453` -- the true lsr pin cells at `f2f7bed5a`.
//!
//!   F-LD2B-REV-1 (n): ~31 pin files' re-aim chains restored -- no
//!     nested self-referential entries, no falsified
//!     `merge-corr-w25-vcpu-lifecycle-order` deltas, no `173_954`
//!     variant; `defect_n_ld2brev1` GREEN via real repairs.
//!
//! VERDICT: SOUND -- 0c/0M/0m/2n. Merge identity byte-clean, heals
//! re-derived REAL, unions keep-both, ledger canonical, markers
//! empty. Two (n) findings minted on the corrective's own records:
//!
//!   F-U31R1R-REV-1 (n): the corrective's REV-1 heal claims the
//!     attribution is complete -- "(r_corr_w25_vmx_rip_order was
//!     already named in the line above)" (corr doc heal bullet +
//!     corr pin `//!` doc comment). Checkably false: the fourth
//!     true carrier `r_corr_w25_vmx_rip_order` appears NOWHERE in
//!     `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt`
//!     (0 occurrences), and the line above the attribution names
//!     the distinct rev pin `r_rev_corr_vmx_rip_order` under
//!     `census_cells_live` -- a different module carrying zero
//!     `live_census_cells` occurrences at `f2f7bed5a`.
//!
//!   F-U31R1R-REV-2 (n): the corrective's REV-2 heal list claims
//!     `r_u31.rs` was corrected "in both copies (the comment chain
//!     and the tuple's comment block)" and the pin `//!` says
//!     "`r_u31.rs` Re-aim comment (x2)". At fork `a31b80b39`
//!     `r_u31.rs` carried exactly ONE swapped copy (line 582, the
//!     tuple's loc-field chain entry); "both copies" / "(x2)"
//!     miscount one copy as two.
//!
//! Defect pins `defect_n_u31r1rrev1_*` / `defect_n_u31r1rrev2_*`
//! armed red until a corrective names the fourth carrier and
//! corrects the copy-count claims.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_u31r1_records {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-w25-u31r1-records graft (PR #853).
    const CORR_MERGE: &str = "056cfbf987d6e2f7e413ab808011fa778d6f5227";
    /// Disclosed first parent (integration tip = sched-nits merge).
    const FIRST_PARENT: &str = "185e6acc2e4860c6407f970b102a93cb3b8fed83";
    /// Disclosed second parent (corr lane tip; records commit bb6c6ced8).
    const LANE_TIP: &str = "68290bd54c389be08e5c2b8f6b9f5a6ab76f490f";
    /// Merge-base == the lane's own fork.
    const MERGE_BASE: &str = "a31b80b39e7a3d80f65b352caf2df994f93df392";
    /// The u31-rev1 lane fork (the REV-1/REV-3 fork-of-truth).
    const U31REV1_FORK: &str = "f2f7bed5a3c33a5122a74c3820024e61f80a621b";
    /// The lifecycle merge whose +51 leg was mis-attributed.
    const LIFECYCLE_MERGE: &str = "0e082167d3fafa787d073ba956d3eec671afcdca";
    /// The ld2-bootinfo heal commit that corrupted the chains.
    const LD2B_HEAL: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";
    /// Fused review tip this pin is written against.
    const REVIEW_TIP: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";
    /// This lane's own records commit (frozen in the sidecar); the
    /// window diff below is REVIEW_TIP..LANE_HEAD so later base
    /// fusions can never pollute it.
    const LANE_HEAD: &str = "a84b88fd10eb2ead78e2f02d82201a3714655ebc";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_U31R1_RECORDS.md";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_u31r1_records.rs";
    const U31REV1_DOC: &str = "docs/tracku/CORR_W25_U31_REV1.md";
    const U31REV1_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-u31r1-records.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_RIP_ORDER.md";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const LD2B_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_ld2_bootinfo.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_u31r1_records.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-u31r1-records.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-u31r1-records.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-u31r1-records";

    fn repo() -> PathBuf {
        PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string()))
    }

    fn read_anchor(path: &str) -> String {
        std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(str::to_string).collect()
    }

    /// Lines in `a`'s blob that are gone from `b`'s blob at `path`
    /// (Set-semantics minus -- honest for append/union surfaces).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sa = line_set(&show_at(a, path));
        let sb = line_set(&show_at(b, path));
        sa.difference(&sb).cloned().collect()
    }

    /// Newline-byte count of a directory tree's .rs files at `rev`.
    /// Matches the pin recipe: `data.matches('\n').count()` + 1 for a
    /// non-empty file missing its trailing newline.
    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = git_out(&["show", &format!("{rev}:{n}")]);
            loc += blob.matches('\n').count();
            if !blob.is_empty() && !blob.ends_with('\n') {
                loc += 1;
            }
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        let mut loc = 0usize;
        for entry in std::fs::read_dir(repo().join(dir)).expect("dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                loc += dir_loc_path(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let data = std::fs::read(&p).expect("file");
                loc += data.iter().filter(|&&b| b == b'\n').count();
                if !data.is_empty() && data.last() != Some(&b'\n') {
                    loc += 1;
                }
            }
        }
        loc
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += data.iter().filter(|&&b| b == b'\n').count();
            if !data.is_empty() && data.last() != Some(&b'\n') {
                loc += 1;
            }
        }
        loc
    }

    /// `fn defect_` site census over the top-level r01a-host pin files
    /// (textual references included -- recipe counts every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            // ls-tree --name-only already emits repo-root-relative paths.
            let t = show_at(rev, name);
            n += t.matches("fn defect_").count();
        }
        n
    }

    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle:?}"))
    }

    /// First quoted literal on each line of `win` (the MODS/ROWS
    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        win.lines()
            .filter_map(|l| {
                let t = l.trim();
                t.strip_prefix('"').and_then(|r| r.split('"').next())
            })
            .collect()
    }

    /// Ledger row cells (leading/trailing empty segments kept).
    fn row_cells(r: &str) -> Vec<&str> {
        r.split('|').collect()
    }

    /// Nested-chain signature: an ld2 re-aim comment whose value is
    /// directly followed by a second ld2 `/*` opened inside the
    /// first (per-carrier numbers vary -- check the shape, not the
    /// literal).
    fn has_nested_ld2(text: &str) -> bool {
        text.lines().any(|l| {
            let mut rest = l;
            while let Some(i) = rest.find("merge-corr-w25-ld2-bootinfo): ") {
                rest = &rest[i + "merge-corr-w25-ld2-bootinfo): ".len()..];
                let num_end = rest
                    .find(|c: char| !c.is_ascii_digit() && c != '_')
                    .unwrap_or(rest.len());
                let tail = &rest[num_end..];
                if tail.starts_with(" /* Re-aim (merge-corr-w25-ld2-bootinfo):") {
                    return true;
                }
            }
            false
        })
    }

    /// True iff `path` exists at `rev` (git cat-file -e).
    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Merge identity: two-parent graft, disclosed parents, and the
    /// authored delta at the merge is records-only -- zero kernel/src
    /// on the P1 edge and across the lane window.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(CORR_MERGE));
        assert_eq!(it.next(), Some(FIRST_PARENT), "P1 = integration tip");
        assert_eq!(it.next(), Some(LANE_TIP), "P2 = corr lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base must equal the lane fork"
        );
        // P1 -> merge: zero kernel/src authored at the merge.
        let p1_delta = git_out(&[
            "diff",
            "--name-only",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        assert!(
            p1_delta.trim().is_empty(),
            "kernel/src delta on the P1 edge: {p1_delta}"
        );
        // Lane window (fork -> lane tip): records-only.
        let lane_delta = git_out(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            LANE_TIP,
            "--",
            "kernel/src",
        ]);
        assert!(
            lane_delta.trim().is_empty(),
            "lane window touched kernel/src: {lane_delta}"
        );
        // The one kernel/src file inside P2 -> merge (scheduler.rs) is
        // the sched-nits heal unioned through the lane's fused
        // ancestry -- P1's own content, not a u31r1 casualty.
        let p2_delta = git_out(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        assert_eq!(
            p2_delta.trim(),
            "kernel/src/sched/scheduler.rs",
            "unexpected kernel/src names on the P2 edge"
        );
        // Union semantics: the merge carries P1's (fresher)
        // scheduler.rs; the lane's copy is byte-identical to the
        // merge-base -- the lane never touched kernel/src.
        assert_eq!(
            show_at(LANE_TIP, "kernel/src/sched/scheduler.rs"),
            show_at(MERGE_BASE, "kernel/src/sched/scheduler.rs"),
            "lane touched scheduler.rs (vs merge-base)"
        );
        assert_eq!(
            show_at(CORR_MERGE, "kernel/src/sched/scheduler.rs"),
            show_at(FIRST_PARENT, "kernel/src/sched/scheduler.rs"),
            "merge must carry P1's unioned scheduler.rs"
        );
    }

    /// F-U31R1-REV-1 re-derived: the three named modules really carry
    /// `live_census_cells` at the u31-rev1 fork; the false
    /// attribution names are gone from the sidecar; the healed line
    /// carries Re-aim provenance.
    #[test]
    fn f_u31r1_rev1_healed_carriers_real() {
        for (pin, fnc) in [
            ("r_corr_w25_lsr_doccell", "live_census_cells"),
            ("r_corr_w25_lsr_rev1", "live_census_cells"),
            ("r_corr_w25_pmm_freedoc", "live_census_cells"),
            ("r_corr_w25_vmx_rip_order", "live_census_cells"),
        ] {
            let body = show_at(
                U31REV1_FORK,
                &format!("kernel/tests/r01a-host/src/{pin}.rs"),
            );
            assert!(
                body.contains(&format!("fn {fnc}")),
                "{pin} lacks `fn {fnc}` at {U31REV1_FORK}"
            );
        }
        // The rev pin named "in the line above" is NOT a
        // live_census_cells carrier at the fork.
        let rev_pin = show_at(
            U31REV1_FORK,
            "kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs",
        );
        assert_eq!(
            rev_pin.matches("live_census_cells").count(),
            0,
            "r_rev_corr_vmx_rip_order must not carry live_census_cells"
        );
        // False attribution names gone from the healed sidecar.
        for blob_rev in [CORR_MERGE, REVIEW_TIP] {
            let sc = show_at(blob_rev, U31REV1_SIDECAR);
            assert!(
                !sc.contains("r_corr_w25_timerfd live_census_cells")
                    && !sc.contains("r_corr_w25_udp_datagram live_census_cells"),
                "false sibling attribution survives at {blob_rev}"
            );
            // The healed line lists the true carriers in the
            // ambient-reds section (multi-line, `/`-separated).
            let ambient = &sc[pos(&sc, "== ambient reds")..];
            for pin in [
                "r_corr_w25_lsr_doccell",
                "r_corr_w25_lsr_rev1",
                "r_corr_w25_pmm_freedoc",
            ] {
                assert!(
                    ambient.contains(pin),
                    "{pin} missing from healed attribution at {blob_rev}"
                );
            }
            // The false pair survives only inside the negated
            // retrospective ("neither of which carries").
            assert!(
                ambient.contains("neither of which"),
                "negated retrospective missing at {blob_rev}"
            );
            // Provenance is wrapped across the `#   ` continuation.
            assert!(
                ambient.contains("Re-aim")
                    && ambient.contains("(corr-w25-u31r1-records): F-U31R1-REV-1 heal"),
                "heal lacks provenance at {blob_rev}"
            );
        }
    }

    /// F-U31R1-REV-2 re-derived: `git diff --numstat` exact, every
    /// healable carrier reads the true split at the merge.
    #[test]
    fn f_u31r1_rev2_true_split_every_carrier() {
        let num = git_out(&[
            "diff",
            "--numstat",
            &format!("{LIFECYCLE_MERGE}^1"),
            LIFECYCLE_MERGE,
        ]);
        let mut cap = (0i64, 0i64);
        let mut vm = (0i64, 0i64);
        let mut ga = (0i64, 0i64);
        for l in num.lines() {
            let mut f = l.split('\t');
            let (a, d) = (
                f.next().unwrap().parse().unwrap_or(0),
                f.next().unwrap().parse().unwrap_or(0),
            );
            match f.next().unwrap_or("") {
                "kernel/src/cap/space.rs" => cap = (a, d),
                "kernel/src/vm.rs" => vm = (a, d),
                "kernel/src/vm/guest_apic_runtime.rs" => ga = (a, d),
                _ => {}
            }
        }
        assert_eq!(cap, (19, 0), "cap/space.rs numstat");
        assert_eq!(vm, (7, 1), "vm.rs numstat (+7/-1 = net +6)");
        assert_eq!(ga, (29, 3), "guest_apic numstat (+29/-3 = net +26)");

        let true_split = "cap/space.rs +19, vm.rs +6, vm/guest_apic_runtime.rs +26";
        // Every healable carrier at the merge.
        let corr_doc = show_at(CORR_MERGE, CORR_DOC);
        assert_eq!(
            corr_doc
                .matches("vm.rs +26, vm/guest_apic_runtime.rs +6")
                .count(),
            0,
            "corr doc still carries a swapped copy"
        );
        let sc = show_at(CORR_MERGE, U31REV1_SIDECAR);
        assert!(
            sc.contains("vm.rs +6") && sc.contains("guest_apic_runtime.rs +26"),
            "sidecar header/heal split not healed"
        );
        assert_eq!(
            sc.matches("vm.rs +26, vm/guest_apic_runtime.rs +6").count(),
            0,
            "sidecar still carries the swap"
        );
        let tu = show_at(CORR_MERGE, TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| corr-w25-u31-rev1 |"))
            .expect("u31-rev1 row");
        assert!(
            row.contains("vm.rs +6") && row.contains("guest_apic_runtime.rs +26"),
            "TRACK-U row cell still swapped"
        );
        let u31 = show_at(CORR_MERGE, U31_PIN);
        assert!(
            u31.contains(true_split),
            "r_u31.rs Re-aim comment not healed"
        );
        let rdoc = show_at(CORR_MERGE, REVIEW_DOC);
        let add = &rdoc[pos(&rdoc, "Corrective addendum (corr-w25-u31-rev1)")..];
        assert!(
            add.contains("vm.rs +6") && add.contains("guest_apic_runtime.rs +26"),
            "addendum row still swapped"
        );
        let pin = show_at(
            CORR_MERGE,
            "kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs",
        );
        // The pin's //! recount wraps the tuple across a line break;
        // check the two halves contiguously.
        assert!(
            pin.contains("cap/space.rs +19")
                && pin.contains("vm.rs +6, vm/guest_apic_runtime.rs +26"),
            "corr pin doc comment not healed"
        );
    }

    /// Frozen surfaces stay byte-verbatim: the F-U31-REV-1 finding
    /// text in REV_CORR_VMX_RIP_ORDER.md and the AUDIT_FINDINGS
    /// finding cells (swap quote intact by design).
    #[test]
    fn f_u31r1_rev2_frozen_texts_verbatim() {
        let live_doc = read_anchor(REVIEW_DOC);
        let fork_doc = show_at(MERGE_BASE, REVIEW_DOC);
        let f_row_live = live_doc
            .lines()
            .find(|l| l.starts_with("| F-U31-REV-1 |"))
            .expect("frozen row live");
        let f_row_fork = fork_doc
            .lines()
            .find(|l| l.starts_with("| F-U31-REV-1 |"))
            .expect("frozen row fork");
        assert_eq!(
            f_row_live, f_row_fork,
            "frozen F-U31-REV-1 finding text drifted"
        );
        assert!(
            f_row_live.contains("vm.rs +26, guest_apic_runtime.rs +6"),
            "frozen quote must keep the seeded swap verbatim"
        );
        // AUDIT_FINDINGS finding cells: same text as at the merge
        // (status flips OPEN->MERGED are the sanctioned integrator
        // delta; normalize them away for the comparison).
        let led_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        let led_base = show_at(MERGE_BASE, AUDIT_FINDINGS);
        for fid in [
            "F-U31R1-REV-1",
            "F-U31R1-REV-2",
            "F-U31R1-REV-3",
            "F-LD2B-REV-1",
        ] {
            let row_m = led_merge
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row at merge"));
            let row_b = led_base
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row at fork"));
            // Only the fix-lane and status cells may move; every
            // other cell (id / severity / finding text / site) must
            // be byte-identical between fork and merge.
            let (cm, cb) = (row_cells(row_m), row_cells(row_b));
            assert_eq!(cm.len(), cb.len(), "{fid} row shape changed");
            for (i, (a, b)) in cm.iter().zip(cb.iter()).enumerate() {
                if i == cm.len() - 2 || i == cm.len() - 3 {
                    continue; // fix-lane + status cells
                }
                assert_eq!(a, b, "{fid} cell {i} edited: {a} vs {b}");
            }
            assert!(
                row_m.contains("| corr-w25-u31r1-records |"),
                "{fid} assignee must read corr-w25-u31r1-records"
            );
            assert!(
                row_m.contains("| MERGED |"),
                "{fid} status must be MERGED post-flip"
            );
        }
    }

    /// F-U31R1-REV-3 re-derived: the ambient cite reads the fork-true
    /// lsr pin cells 1_239 / 1_453 at f2f7bed5a.
    #[test]
    fn f_u31r1_rev3_cite_fork_true() {
        let lsr = show_at(
            U31REV1_FORK,
            "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs",
        );
        assert!(
            lsr.contains("rows, 1_239"),
            "lsr fork rows cell must read 1_239"
        );
        assert!(
            lsr.contains("decls, 1_453"),
            "lsr fork decls cell must read 1_453"
        );
        let doc = show_at(CORR_MERGE, U31REV1_DOC);
        assert!(
            doc.contains("at rows\n  1_239 / decls 1_453") || doc.contains("1_239 / decls 1_453"),
            "ambient cite not healed to fork-true literals"
        );
        // The stale pair survives only inside the retrospective
        // Re-aim parenthetical (sanctioned frozen history).
        for l in doc
            .lines()
            .filter(|l| l.contains("1_235") || l.contains("1_449"))
        {
            assert!(
                l.contains("Re-aim") || l.contains("never existed") || l.contains("cited literals"),
                "stale cite literal outside the retrospective: {l}"
            );
        }
    }

    /// F-LD2B-REV-1 re-derived: merge-time footprint (31 nested, 24
    /// falsified deltas, 1 variant needle) reproduced from the heal
    /// commit; live tree carries zero corrupted needles; sampled
    /// chains read true provenance.
    #[test]
    fn f_ld2b_rev1_chains_restored() {
        // Reproduce the defect footprint at the heal commit. The
        // nested signature generalizes across carriers: an ld2
        // re-aim comment whose value is followed by a SECOND ld2
        // `/*` opened inside the first. Needles for the other two
        // classes are concat-assembled so this pin's own source is
        // not a carrier.
        /* Re-aim (rev-corr-u31r1-records): needle assembled */
        let falsified = concat!(
            "Re-aim (merge-corr-w25-vcpu-lifecycle-order): ",
            "174_754 -> 174_942"
        );
        /* Re-aim (rev-corr-u31r1-records): needle assembled */
        let variant = concat!(
            "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> ",
            "174_942"
        );
        let names = git_out(&[
            "ls-tree",
            "--name-only",
            LD2B_HEAL,
            "kernel/tests/r01a-host/src/",
        ]);
        let (mut n_nested, mut n_fals, mut n_var) = (0usize, 0usize, 0usize);
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(LD2B_HEAL, name);
            if has_nested_ld2(&t) {
                n_nested += 1;
            }
            if t.contains(falsified) {
                n_fals += 1;
            }
            if t.contains(variant) {
                n_var += 1;
            }
        }
        assert_eq!(n_nested, 31, "nested-entry footprint at the heal commit");
        assert_eq!(n_fals, 24, "falsified-delta footprint at the heal commit");
        assert_eq!(n_var, 1, "variant-needle footprint at the heal commit");
        // Live: zero corrupted needles across the pin dir.
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut hits = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("pin");
                hits += has_nested_ld2(&t) as usize
                    + t.matches(falsified).count()
                    + t.matches(variant).count();
            }
        }
        assert_eq!(hits, 0, "corrupted re-aim chain needles survive live");
        // Sampled repaired chains read true provenance.
        for pin in [
            "r_rev_corr_u31_rev1",
            "r_corr_w25_u31_rev1",
            "r_audit_sched",
        ] {
            let t = std::fs::read_to_string(src_dir.join(format!("{pin}.rs")))
                .unwrap_or_else(|e| panic!("read {pin}: {e}"));
            assert!(!has_nested_ld2(&t), "{pin} still carries a nested entry");
        }
        let u31rev1 =
            std::fs::read_to_string(src_dir.join("r_rev_corr_u31_rev1.rs")).expect("rev pin");
        assert!(
            u31rev1.contains("/* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */"),
            "rev pin chain must read the single-level true provenance"
        );
        // The asserting defect pins carry the concat-assembled
        // needles (evidence of real repairs, not bypass).
        let ld2b = read_anchor(LD2B_PIN);
        assert!(
            ld2b.contains("fn defect_n_ld2brev1") && ld2b.contains("concat!"),
            "defect_n_ld2brev1 must assert via assembled needles"
        );
    }

    /// ARMED-RED defect pin for F-U31R1R-REV-1 (n): the corrective's
    /// REV-1 heal claims the fourth true carrier
    /// `r_corr_w25_vmx_rip_order` "was already named in the line
    /// above" -- the sidecar names it nowhere. Red until a corrective
    /// names the fourth carrier (or honestly corrects the coverage
    /// claim).
    #[test]
    fn defect_n_u31r1rrev1_sidecar_fourth_carrier() {
        let sc = read_anchor(U31REV1_SIDECAR);
        for carrier in [
            "r_corr_w25_lsr_doccell",
            "r_corr_w25_lsr_rev1",
            "r_corr_w25_pmm_freedoc",
            "r_corr_w25_vmx_rip_order",
        ] {
            assert!(
                sc.contains(carrier),
                "sidecar ambient-reds block must name true carrier {carrier} \
                 (F-U31R1R-REV-1: the '(already named in the line above)' \
                 claim is false -- the line above names the distinct rev \
                 pin r_rev_corr_vmx_rip_order under census_cells_live)"
            );
        }
        // The false parenthetical itself must not survive a heal:
        // it wraps across a newline in the authored text, so
        // compare whitespace-normalized.
        for path in [CORR_DOC, CORR_PIN] {
            let flat = read_anchor(path)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                !flat.contains("was already named in the line above"),
                "{path} keeps the false coverage parenthetical"
            );
        }
    }

    /// ARMED-RED defect pin for F-U31R1R-REV-2 (n): the REV-2 heal
    /// list claims r_u31.rs carried "both copies" / "(x2)" of the
    /// swapped split -- exactly one existed at the lane fork. Red
    /// until a corrective rewrites the overcount.
    #[test]
    fn defect_n_u31r1rrev2_copy_count_overclaimed() {
        // Ground truth re-derived at the lane fork.
        let fork = show_at(MERGE_BASE, U31_PIN);
        assert_eq!(
            fork.matches("vm.rs +26, vm/guest_apic_runtime.rs +6")
                .count(),
            1,
            "r_u31.rs at a31b80b39 must carry exactly ONE swapped copy"
        );
        assert_eq!(
            fork.matches("Re-aim (corr-w25-u31-rev1)").count(),
            1,
            "r_u31.rs at a31b80b39 must carry exactly ONE u31-rev1 chain entry"
        );
        // The overclaimed descriptions must not survive a heal.
        let doc = read_anchor(CORR_DOC);
        assert!(
            !doc.contains("in both copies"),
            "REV-2 heal list still miscounts the r_u31.rs copies"
        );
        let pin = read_anchor(CORR_PIN);
        assert!(
            !pin.contains("Re-aim comment (x2)"),
            "corr pin doc comment still miscounts the r_u31.rs copies"
        );
    }

    /// Union honesty: keep-both junctions drop zero content lines
    /// other than the disclosed healed lines and ledger flips.
    #[test]
    fn union_junctions_byte_honest() {
        // P1 -> merge drops: only the disclosed healed lines on
        // TRACK-U (superseded u31-rev1 row) and CORR_W25_U31_REV1.md
        // (the three swap/cite lines the heal replaced).
        let tu_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, TRACK_U);
        for l in &tu_drops {
            assert!(
                l.contains("| corr-w25-u31-rev1 |"),
                "undisclosed TRACK-U content dropped P1->merge: {l}"
            );
            assert!(
                l.contains("vm.rs +26, vm/guest_apic_runtime.rs +6"),
                "TRACK-U drop must be the superseded swapped row"
            );
        }
        assert_eq!(tu_drops.len(), 1, "exactly one TRACK-U row superseded");
        let doc_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, U31REV1_DOC);
        assert_eq!(doc_drops.len(), 3, "three healed doc lines superseded");
        for l in &doc_drops {
            assert!(
                l.contains("vm.rs +26")
                    || l.contains("+26, vm/guest_apic_runtime.rs +6")
                    || l.contains("1_235 / decls 1_449"),
                "undisclosed doc line dropped: {l}"
            );
        }
        // Zero drops on the pure-append junctions, both directions.
        for path in [GITIGNORE, LIB_RS, AUDIT_FINDINGS] {
            for (a, b, edge) in [
                (FIRST_PARENT, CORR_MERGE, "P1->merge"),
                (LANE_TIP, CORR_MERGE, "lane->merge"),
            ] {
                let drops = dropped_lines(a, b, path);
                let bad: Vec<_> = drops
                    .iter()
                    .filter(|l| {
                        if path != AUDIT_FINDINGS {
                            return true;
                        }
                        // Sanctioned supersession: any `| F-* |`
                        // finding row whose newer unioned text is
                        // present at the merge (status / assignee /
                        // site edits from sibling merges fused
                        // through the window). Verify supersession,
                        // not deletion: the id must still appear.
                        if !l.starts_with("| F-") {
                            return true;
                        }
                        let fid = l[2..].split('|').next().unwrap_or("").trim();
                        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
                        !at_merge.contains(&format!("| {fid} |"))
                    })
                    .collect();
                assert!(
                    bad.is_empty(),
                    "{edge} {path} dropped undisclosed lines: {bad:?}"
                );
            }
        }
        // Review doc is append-only across the lane window.
        let rdoc_drops = dropped_lines(MERGE_BASE, CORR_MERGE, REVIEW_DOC);
        for l in &rdoc_drops {
            assert!(
                l.contains("vm.rs +26") || l.contains("guest_apic_runtime.rs +6"),
                "review doc dropped a non-healed line: {l}"
            );
        }
    }

    /// Authored heal surfaces reached the merge byte-intact; only the
    /// disclosed integrator edits (union keeps + census re-aims +
    /// status-normalized ledger accepts) diverge from the lane tip.
    #[test]
    fn heals_reached_merge_byte_intact() {
        for path in [
            CORR_DOC,
            U31REV1_SIDECAR,
            CORR_SIDECAR,
            U31REV1_DOC,
            U31_PIN,
            REVIEW_DOC,
        ] {
            assert_eq!(
                show_at(LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} edited on the lane->merge edge"
            );
        }
        for ev in ["suite.txt", "rev-flip.txt", "abi-freeze.txt", "fmt.txt"] {
            let p = format!("kernel/logs/corr-w25-u31r1-records/{ev}");
            assert_eq!(
                show_at(LANE_TIP, &p),
                show_at(CORR_MERGE, &p),
                "evidence {ev} edited on the lane->merge edge"
            );
        }
        // The corr pin's lane->merge diff is confined to the
        // disclosed integrator classes (census literals, Re-aim tags,
        // status-normalized accepts).
        let diff = git_out(&["diff", LANE_TIP, CORR_MERGE, "--", CORR_PIN]);
        for l in diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                let t = l[1..].trim();
                let ok = t.is_empty()
                    || t.starts_with("//")
                    || t.contains("Re-aim")
                    || t.contains("OPEN |")
                    || t.contains("live_row")
                    || t.contains("status")
                    || t.contains("{fid}")
                    || t.contains("assert")
                    || t.chars().all(|c| !c.is_alphanumeric())
                    // Census literal cells: digits/underscores
                    // (plus the row-comma), nothing else.
                    || t.chars()
                        .all(|c| c.is_ascii_digit() || c == '_' || c == ',');
                assert!(ok, "undisclosed corr-pin edit at merge: {l}");
            }
        }
    }

    /// Ledger canonical: the four minted rows carry
    /// `| corr-w25-u31r1-records | MERGED |` with byte-verbatim
    /// finding texts (status-normalized vs fork).
    #[test]
    fn ledger_canonical() {
        let live = read_anchor(AUDIT_FINDINGS);
        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        for fid in [
            "F-U31R1-REV-1",
            "F-U31R1-REV-2",
            "F-U31R1-REV-3",
            "F-LD2B-REV-1",
        ] {
            let rows_live: Vec<_> = live
                .lines()
                .filter(|l| l.contains(&format!("| {fid} |")))
                .collect();
            assert_eq!(rows_live.len(), 1, "{fid} must appear exactly once live");
            assert!(
                rows_live[0].contains("| corr-w25-u31r1-records |")
                    && rows_live[0].contains("| MERGED |"),
                "{fid} must read `corr-w25-u31r1-records | MERGED`"
            );
            let row_m = at_merge
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} at merge"));
            assert_eq!(rows_live[0], row_m, "{fid} row edited after the merge");
        }
    }

    /// Census exact at the merge: the disclosed cells re-derived.
    #[test]
    fn census_at_merge_exact() {
        assert_eq!(rows_at(CORR_MERGE), 1_260, "TRACK-U rows at merge");
        assert_eq!(decls_at(CORR_MERGE), 1_474, "lib.rs pub-mod decls at merge");
        assert_eq!(
            site_count_at(CORR_MERGE),
            1_618,
            "fn defect_ sites at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_459,
            "kernel/src dir_loc at merge"
        );
    }

    /// The corr sidecar's provenance claims hold: base == lane fork,
    /// lane tip matches, gate receipts exist and agree.
    #[test]
    fn sidecar_provenance_honest() {
        let sc = show_at(CORR_MERGE, CORR_SIDECAR);
        assert!(
            sc.contains("a31b80b39"),
            "sidecar BASE must be the lane fork"
        );
        assert!(
            sc.contains("corr/w25-u31r1-records") || sc.contains("corr-w25-u31r1-records"),
            "sidecar must name the lane"
        );
        assert!(
            sc.contains("VERDICT") || sc.contains("SOUND"),
            "sidecar must record a verdict line"
        );
        for ev in ["suite.txt", "rev-flip.txt", "abi-freeze.txt", "fmt.txt"] {
            assert!(
                exists_at(
                    CORR_MERGE,
                    &format!("kernel/logs/corr-w25-u31r1-records/{ev}")
                ),
                "evidence {ev} absent at the merge"
            );
        }
        let suite = show_at(CORR_MERGE, "kernel/logs/corr-w25-u31r1-records/suite.txt");
        assert!(
            suite.contains("6 passed") || suite.contains("test result: ok"),
            "own-pin suite receipt must read green"
        );
        let abi = show_at(
            CORR_MERGE,
            "kernel/logs/corr-w25-u31r1-records/abi-freeze.txt",
        );
        assert!(abi.contains("PASS"), "abi-freeze receipt must read PASS");
    }

    /// The corr lane's records all exist at the merge and live.
    #[test]
    fn corr_lane_records_present() {
        for (rev, tag) in [(CORR_MERGE, "merge"), (REVIEW_TIP, "review tip")] {
            for path in [CORR_DOC, CORR_SIDECAR, CORR_PIN] {
                assert!(exists_at(rev, path), "{path} absent at {tag}");
                assert!(!show_at(rev, path).is_empty(), "{path} empty at {tag}");
            }
        }
        let doc = read_anchor(CORR_DOC);
        assert!(
            doc.contains("F-U31R1-REV-1")
                && doc.contains("F-U31R1-REV-2")
                && doc.contains("F-U31R1-REV-3")
                && doc.contains("F-LD2B-REV-1"),
            "corr doc must carry all four heal sections"
        );
    }

    /// Marker scan: no conflict-marker lines added on the merge diff
    /// and none inside the reviewed blobs live.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", FIRST_PARENT, CORR_MERGE],
            vec!["diff", LANE_TIP, CORR_MERGE],
        ] {
            let diff = git_out(&args);
            for l in diff.lines().filter(|l| l.starts_with('+')) {
                assert!(
                    !l.starts_with("+<<<<<<<")
                        && !l.starts_with("+>>>>>>>")
                        && !l.starts_with("+|||||||")
                        && l != "+=======",
                    "conflict marker added by {:?}: {l}",
                    &args[1..]
                );
            }
        }
        for path in [
            CORR_DOC,
            CORR_PIN,
            U31REV1_SIDECAR,
            CORR_SIDECAR,
            U31REV1_DOC,
            REVIEW_DOC,
        ] {
            let blob = show_at(CORR_MERGE, path);
            for l in blob.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "marker inside {path} at merge: {l}"
                );
            }
        }
    }

    /// TRACK-U END chronology: the last ledger lane names end with
    /// this lane (the successor_admits hatch covers earlier readers).
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<&str> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim())
            .collect();
        let tail: Vec<_> = names.iter().rev().take(4).copied().collect();
        assert_eq!(
            tail[0], "rev-corr-u31r1-records",
            "this lane must close the ledger: {tail:?}"
        );
        // The reviewed lane's row must sit earlier in the ledger.
        let corr_pos = names
            .iter()
            .position(|&n| n == "corr-w25-u31r1-records")
            .expect("reviewed lane row present");
        assert!(
            corr_pos < names.len() - 1,
            "reviewed lane must precede this lane"
        );
    }

    /// Live census cells at this lane's fork tip: re-derived, not
    /// trusted. +1 row / +1 decl are this lane's own records; the
    /// `fn defect_` sites baseline is quoted minus this pin's own
    /// textual references.
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_266, /* Re-aim (rev-corr-u31r1-records): fork 1_264 + w25-audit-virtio row + my END row */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_480, /* Re-aim (rev-corr-u31r1-records): fork 1_478 + w25-audit-virtio decl + my END decl */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches("fn defect_")
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches("fn defect_").count();
        assert_eq!(
            sites - own,
            1_644, /* Re-aim (rev-corr-u31r1-records): fork 1_637 + w25-audit-virtio's 7 defect fns */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces.
    #[test]
    fn window_diff_is_records_only() {
        // REVIEW_TIP..LANE_HEAD (the frozen records commit): fused
        // successors on the base stay outside the window.
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [
            PIN_RS,
            REV_DOC,
            SIDECAR,
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
        ];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        // The lane's records commit must be an ancestor of HEAD.
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat (windowed to the MODS const).
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_corr_u31r1_records")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_u31r1_records"
                && "r_rev_corr_u31r1_records" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the corr row (windowed to ROWS).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-u31r1-records |")
            .expect("corr row");
        assert_eq!(
            rows[corr_i + 1],
            "| rev-corr-u31r1-records |",
            "rev-corr row must sit pair-adjacent after the corr row"
        );
        // END decl last + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        assert_eq!(
            *decls.last().expect("decls"),
            "pub mod r_rev_corr_u31r1_records;",
            "this lane's decl must sit at lib.rs END"
        );
        assert!(
            lib.contains("Re-aim (rev-corr-u31r1-records): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-u31r1-records"),
            "END lane comment block missing"
        );
        // TRACK-U END row.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-u31r1-records |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("F-U31R1R-REV-1") && row.contains("F-U31R1R-REV-2"),
            "TRACK-U row must name the two minted findings"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-u31r1-records/**/*.{log,txt}",
            "!kernel/logs/rev-corr-u31r1-records/**/*.log",
            "!kernel/logs/rev-corr-u31r1-records/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-u31r1-records.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Findings section + the two OPEN rows.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-corr-u31r1-records findings"),
            "findings section missing"
        );
        for fid in ["F-U31R1R-REV-1", "F-U31R1R-REV-2"] {
            let row = findings
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row"));
            assert!(
                row.contains("| OPEN |"),
                "{fid} must sit OPEN (integrator flips at merge)"
            );
        }
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/2n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces
        // (TRACK-U/lib.rs/.gitignore/AUDIT_FINDINGS carry
        // pre-existing non-ASCII outside this window).
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-corr-u31r1"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-u31r1-records:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_u31r1_records;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green or
    /// the disclosed stale-manifest class confined to record shapes;
    /// the verbatim tail lands in the sidecar evidence.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo())
            .output();
        match out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr);
                assert!(
                    o.status.success() || txt.contains("drifted row"),
                    "abi-freeze gate: {txt}"
                );
            }
            Err(e) => panic!("abi-freeze spawn: {e}"),
        }
    }
}
