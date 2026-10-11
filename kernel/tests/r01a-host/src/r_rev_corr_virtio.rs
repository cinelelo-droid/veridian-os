//! r_rev_corr_virtio: hostile records-only re-verification of the
//! corr-w25-virtio merge `92e985dd4` (PR #862) at the fused tip
//! `eb0ea6805`.
//!
//! The reviewed merge lands the F-VIO-1..6 heals on
//! kernel/src/virtio/ (handoff.rs slot free + mint latch + stamp
//! clears, transport.rs cap-walk advance-before-parse + short-cap
//! skip + notify.length bound, packed/chain.rs indirect-table
//! guards) plus the records surfaces (corr pin, audit-pin
//! sanctioned re-aims, CORR_W25_VIRTIO.md, audit-doc addendum,
//! TRACK-U row, lib.rs admits, .gitignore negations, six ledger
//! flips to `corr-w25-virtio | MERGED`).
//!
//! This pin re-derives the whole review surface byte-for-byte at
//! this lane's own fork (the green pins), and turns the one nit
//! finding the re-verification minted -- F-CV-REV-1 -- into an
//! armed-RED `defect_n_cvrev*` assert against the live record.
//! Suite receipt: own pins green + 1 armed-RED defect pin; the
//! audit pin's ambient census drift rides elsewhere in the crate,
//! not here.
//!
//! Green re-derivation pins:
//!   merge_identity_and_window        -- parents / merge-base ==
//!                                       lane fork / kernel/src
//!                                       names = declared heal set /
//!                                       P1->M virtio blobs == P2 /
//!                                       marker scan
//!   healed_literals_at_tip           -- all six heal mechanisms
//!                                       re-derived on live literals
//!                                       (F-VIO-1..6)
//!   defect_fns_byte_verbatim         -- every defect_vio* fn body
//!                                       identical fork-blob -> live
//!   union_junctions_keep_both        -- zero P1->M minus-lines on
//!                                       the junctions; every +line
//!                                       is a P2-verbatim take; END
//!                                       chronology
//!   ledger_rows_verbatim_at_merge    -- F-VIO-1..6 byte-verbatim
//!                                       P2 -> merge -> live
//!                                       |MERGED|
//!   census_exact_at_merge            -- 1_268 rows / 1_482 decls /
//!                                       1_654 sites / 175_763
//!                                       dir_loc on merge blobs
//!   reaims_match_real_counts         -- the re-aimed constants are
//!                                       exact on the lane-head blob
//!                                       (1_267/1_481/1_654/175_538/
//!                                       spine 8_687/virtio 15_433);
//!                                       the P2->merge delta is the
//!                                       component leg alone
//!   window_diff_is_records_only      -- this lane's authored window
//!   census_cells_live_at_tip         -- 1_271 / 1_485 / 1_664+mine /
//!                                       175_763 / 21_661
//!   lane_records_admitted            -- TRACK-U row / MODS+ROWS+END /
//!                                       negations / doc / ledger
//!                                       section / evidence / sidecar
//!   added_files_ascii
//!
//! Armed-RED defect pin (asserts the healed shape, absent at this
//! tip -- it flips green only when the record is corrected):
//!   defect_n_cvrev1_reaim_comment_overclaims_fused

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/rev-corr-virtio.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VIRTIO.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VIRTIO.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_virtio.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-virtio.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-corr-virtio";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";
    const PACKED_RS: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const SPLIT_RS: &str = "kernel/src/virtio/queue/chain.rs";
    const PACKED_DESC_RS: &str = "kernel/src/virtio/queue/packed/descriptor.rs";

    const MERGE: &str = "92e985dd4cab40532bdcec57befb15914e87f4fb";
    const P_INTEGRATION: &str = "17d0026e85ef412149306a60ad368b500a0c1c42";
    const P_LANE: &str = "348486770e70b8395bbcb5076ccc9c38d0aca6e5";
    const LANE_FORK: &str = "bd3ec54e38ea970b56fc93760180c0e9a345c7dc";
    const BASE: &str = "eb0ea680516271b73952cec5a71da1d1ab3b4d8b";
    /// Frozen end of this lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "be4e738a44d21615799e3f5f5dcfcfe1b043c07b";

    /// The eight spine files of the audit's lexical_spine_recount.
    const SPINE: &[&str] = &[
        PACKED_RS,
        SPLIT_RS,
        "kernel/src/virtio/queue/ring.rs",
        "kernel/src/virtio/queue/packed/state.rs",
        "kernel/src/virtio/core/status.rs",
        "kernel/src/virtio/core/features.rs",
        HANDOFF_RS,
        TRANSPORT_RS,
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_text(t: &str) -> u64 {
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        wc_text(&String::from_utf8_lossy(&b))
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

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn blob(rev: &str, rel: &str) -> String {
        let spec = format!("{rev}:{rel}");
        git(&["show", spec.as_str()])
    }

    /// `git grep` line count of `needle` inside `dir` on revision
    /// `rev` -- one matching line per occurrence for this corpus.
    fn grep_rev(needle: &str, rev: &str, dir: &str) -> usize {
        git(&["grep", "-h", needle, rev, "--", dir]).lines().count()
    }

    /// dir_loc equivalent on a git revision: walk `ls-tree` under
    /// `dir`, wc each `.rs` blob.
    fn dir_loc_rev(rev: &str, dir: &str) -> u64 {
        let names = git(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
        let mut total = 0u64;
        for rel in names.lines() {
            if rel.ends_with(".rs") {
                total += wc_text(&blob(rev, rel));
            }
        }
        total
    }

    /// Occurrences of `needle` across all .rs files under `dir` on
    /// disk (the live tree).
    fn count_in_dir(dir: &str, needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).expect("read")).into_owned();
                    n += t.matches(needle).count();
                }
            }
        }
        n
    }

    fn tracker_rows(t: &str) -> usize {
        t.lines().filter(|l| l.starts_with("| ")).count()
    }

    fn lib_decls(l: &str) -> usize {
        l.lines().filter(|x| x.starts_with("pub mod ")).count()
    }

    /// Slice between two marker strings (start inclusive, end
    /// exclusive); panics if either is absent or inverted.
    fn region<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
        let i = text.find(from).unwrap_or_else(|| panic!("{from}"));
        let j = text[i..].find(to).unwrap_or_else(|| panic!("{to}")) + i;
        &text[i..j]
    }

    /// Column-0 `fn <name>` bodies, keyed by name.
    fn col0_fn_bodies(text: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut cursor = 0usize;
        while let Some(off) = text[cursor..].find("\nfn ") {
            let start = cursor + off + 1;
            let name_end = text[start..].find('(').map(|k| start + k).unwrap();
            let name = text[start + 3..name_end].to_string();
            let body_end = text[start..].find("\n}\n").map(|k| start + k).unwrap();
            out.push((name, text[start..body_end].to_string()));
            cursor = body_end + 1;
        }
        out
    }

    /// The merge is a two-parent graft of the integration leg (tip:
    /// the corr-w25-component merge #861) and the lane tip, with
    /// merge-base == the lane's own fork. The window's kernel/src
    /// names are exactly the seven declared heal files of the two
    /// fused legs; on the P1->M edge the three virtio files arrive
    /// blob-identical to P2 (clean union take). No conflict marker
    /// rides the diff.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n", "1", MERGE]);
        let toks: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(toks.len(), 3, "merge is not two-parent: {parents}");
        assert_eq!(toks[0], MERGE, "merge sha");
        assert_eq!(
            toks[1], P_INTEGRATION,
            "first parent is the integration leg"
        );
        assert_eq!(toks[2], P_LANE, "second parent is the lane tip");
        let base = git(&["merge-base", P_INTEGRATION, P_LANE]);
        assert_eq!(base.trim(), LANE_FORK, "merge-base is the lane fork");
        let names = git(&[
            "diff",
            "--name-only",
            LANE_FORK,
            MERGE,
            "--",
            "kernel/src/",
            "shared/",
        ]);
        let heals = [
            "kernel/src/component/collection.rs",
            "kernel/src/component/consumer.rs",
            "kernel/src/component/ustar.rs",
            "kernel/src/component/validator.rs",
            HANDOFF_RS,
            TRANSPORT_RS,
            PACKED_RS,
        ];
        for n in names.lines() {
            assert!(heals.contains(&n), "undeclared kernel/src change: {n}");
        }
        let p1_names = git(&[
            "diff",
            "--name-only",
            P_INTEGRATION,
            MERGE,
            "--",
            "kernel/src/",
            "shared/",
        ]);
        for n in p1_names.lines() {
            assert!(
                [HANDOFF_RS, TRANSPORT_RS, PACKED_RS].contains(&n),
                "non-virtio kernel/src change on the P1 edge: {n}"
            );
            let a = git(&["rev-parse", &format!("{MERGE}:{n}")]);
            let b = git(&["rev-parse", &format!("{P_LANE}:{n}")]);
            assert_eq!(a.trim(), b.trim(), "{n} not blob-identical to P2");
        }
        let diff = git(&["diff", LANE_FORK, MERGE]);
        for l in diff.lines() {
            let body = l.strip_prefix('+').unwrap_or("");
            assert!(
                !(body.starts_with("<<<<<<<")
                    || body.starts_with(">>>>>>>")
                    || body.starts_with("|||||||")),
                "conflict marker carried in the window diff: {l}"
            );
        }
    }

    /// Every F-VIO heal re-derived on the live tree at this lane's
    /// fork -- all six REAL (kernel/src is byte-identical
    /// merge -> tip on the virtio files, so live is merge-exact).
    #[test]
    fn healed_literals_at_tip() {
        let h = read_anchor(HANDOFF_RS);
        // F-VIO-1: teardown frees the slot; the DuplicateBdf scan and
        // the free-slot reuse stay verbatim.
        let td = region(&h, "fn teardown_device(", "reset_result?;");
        assert!(
            td.contains("table[idx] = None;"),
            "F-VIO-1: slot not freed in teardown"
        );
        assert!(
            h.contains("table.iter().flatten().any(|e| e.bdf == bdf)"),
            "F-VIO-1: DuplicateBdf scan drifted"
        );
        assert!(
            h.contains("if slot.is_none()"),
            "F-VIO-1: slot reuse arm gone"
        );
        // F-VIO-2: check and set share the single mint hold;
        // mark_handed_off kept as the post-install re-assert.
        let mint = region(
            &h,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        assert!(mint.contains("let mut table = VIRTIO_DEVICES.lock();"));
        let chk = mint.find("if entry.handed_off {").expect("mint check");
        let set = mint.find("entry.handed_off = true;").expect("mint set");
        assert!(chk < set, "F-VIO-2: set precedes the check");
        assert!(
            mint.contains("return Err(HandoffError::AlreadyHandedOff)"),
            "F-VIO-2: AlreadyHandedOff arm gone"
        );
        let mark = region(&h, "pub fn mark_handed_off(", "/// Phase 26.1");
        assert!(
            mark.contains("e.handed_off = true;"),
            "F-VIO-2: mark_handed_off re-assert drifted"
        );
        // F-VIO-6: dormant stamps cleared before the slot is freed.
        let i_window = td.find("entry.window = None;").expect("window clear");
        let i_handed = td
            .find("entry.handed_off = false;")
            .expect("handed_off clear");
        let i_free = td.find("table[idx] = None;").expect("slot free");
        assert!(
            i_window < i_free && i_handed < i_free,
            "F-VIO-6: stamps survive the free"
        );
        assert!(td.contains("entry.active = false;") && td.contains("entry.queue_armed = false;"));

        let t = read_anchor(TRANSPORT_RS);
        // F-VIO-3: the cap-walk link is bound + advanced before the
        // VNDR parse arm; the short-cap arm continues; self-loop
        // still terminates the walk.
        let walk = region(&t, "let mut cap_ptr", "if self_loop {");
        let i_next = walk
            .find("let next_ptr = config_space[cap_ptr + 1] as usize;")
            .unwrap();
        let i_adv = walk.find("cap_ptr = next_ptr;").unwrap();
        let i_vndr = walk.find("if cap_id == PCI_CAP_ID_VNDR").unwrap();
        assert!(
            i_next < i_adv && i_adv < i_vndr,
            "F-VIO-3: link not advanced first"
        );
        let caplen = walk.find("if cap_len < 16 {").expect("short-cap arm");
        assert!(
            walk[caplen..caplen + 60].contains("continue;"),
            "F-VIO-3: short cap aborts instead of continue"
        );
        assert!(t.contains("hops < 48"), "F-VIO-3: hop bound gone");
        assert!(t.contains("let self_loop = next_ptr == cap_ptr;"));
        // F-VIO-5: the doorbell offset is bounded by the declared
        // notify length before it is written.
        let notify = region(&t, "fn compute_notify_offset", "Ok(queue_notify_off)");
        let i_mul = notify
            .find(".checked_mul(mult as u64)")
            .expect("checked_mul");
        let i_bound = notify
            .find("rel >= u64::from(notify.length)")
            .expect("length bound");
        assert!(i_mul < i_bound, "F-VIO-5: bound not after the product");
        assert!(
            notify.contains("InvalidCapList"),
            "F-VIO-5: refusal class gone"
        );
        assert!(t.contains("checked_mmio_addr(notify_bar_base, notify_offset, 2, bar_len)"));

        let p = read_anchor(PACKED_RS);
        // F-VIO-4: the two split-parity guards fire before the
        // whole-span validate_range.
        assert!(p.contains("use crate::virtio::queue::chain::MAX_INDIRECT_ENTRIES;"));
        assert!(p.contains("IndirectAddressMisaligned"));
        assert!(p.contains("IndirectEntryCountTooLarge"));
        let w = region(
            &p,
            "fn walk_indirect",
            "st.indirect_table = Some(table_range);",
        );
        let i_align = w
            .find("require_aligned_to(PACKED_DESC_SIZE)")
            .expect("align guard");
        let i_count = w
            .find("entries_u64 > u64::from(MAX_INDIRECT_ENTRIES)")
            .expect("count guard");
        let i_span = w.find(".validate_range(").expect("whole-span validate");
        assert!(
            i_align < i_span && i_count < i_span,
            "F-VIO-4: guards must precede the whole-span validate"
        );
        assert!(w.contains("(table_len / (PACKED_DESC_SIZE as u32)) as usize"));
        let q = read_anchor(SPLIT_RS);
        assert!(q.contains("pub const MAX_INDIRECT_ENTRIES: u32 = 65_536;"));
        let d = read_anchor(PACKED_DESC_RS);
        assert!(
            d.contains("PACKED_DESC_SIZE") && d.contains("16"),
            "F-VIO-4: PACKED_DESC_SIZE = 16 constant gone"
        );
    }

    /// The freeze claim: every defect_vio* fn body is byte-identical
    /// between the pre-lane fork blob and the live file -- the lane
    /// re-aimed only the sanctioned cells.
    #[test]
    fn defect_fns_byte_verbatim() {
        let at_fork = col0_fn_bodies(&blob(LANE_FORK, AUDIT_PIN));
        let live = col0_fn_bodies(&read_anchor(AUDIT_PIN));
        let want = [
            "defect_vio1_revoked_slot_never_freed",
            "defect_vio2_mint_latch_nonatomic",
            "defect_vio3_short_vendor_cap_aborts_enum",
            "defect_vio4_packed_indirect_table_unguarded",
            "defect_vio5_notify_offset_unbounded_by_cap_len",
            "defect_vio6_teardown_leaves_stale_stamps",
        ];
        for w in want {
            let fork_body = at_fork
                .iter()
                .find(|(n, _)| n == w)
                .unwrap_or_else(|| panic!("{w} missing at fork"));
            let live_body = live
                .iter()
                .find(|(n, _)| n == w)
                .unwrap_or_else(|| panic!("{w} missing live"));
            assert_eq!(fork_body.1, live_body.1, "{w} body drifted");
        }
    }

    /// Union honesty at the junctions: the integration leg loses
    /// zero lines into the merge (only the six F-VIO ledger flips
    /// are minus anywhere), every added line is a byte-verbatim take
    /// from the P2 blob, the audited and corr pins cross untouched,
    /// and END chronology keeps corr-w25-component before
    /// corr-w25-virtio.
    #[test]
    fn union_junctions_keep_both() {
        for f in [TRACKER, LIB, GITIGNORE, AUDIT_DOC] {
            let d = git(&["diff", P_INTEGRATION, MERGE, "--", f]);
            let minus = d
                .lines()
                .filter(|l| l.starts_with('-') && !l.starts_with("---"))
                .count();
            assert_eq!(minus, 0, "{f} drops a base-side line in the merge");
        }
        let d = git(&["diff", P_INTEGRATION, MERGE, "--", FINDINGS]);
        for l in d
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        {
            let body = &l[1..];
            assert!(
                body.starts_with("| F-VIO-") && body.ends_with("| OPEN |"),
                "non-F-VIO removal in the ledger: {body}"
            );
        }
        // Invented-lines sweep: every + line on each junction exists
        // verbatim in the P2 blob.
        for f in [TRACKER, LIB, GITIGNORE, AUDIT_DOC, FINDINGS] {
            let d = git(&["diff", P_INTEGRATION, MERGE, "--", f]);
            let p2 = blob(P_LANE, f);
            for l in d
                .lines()
                .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            {
                let body = &l[1..];
                assert!(
                    p2.lines().any(|x| x == body),
                    "invented line on {f}: {body}"
                );
            }
        }
        for f in [AUDIT_PIN, CORR_PIN, CORR_DOC] {
            let d = git(&["diff", P_LANE, MERGE, "--", f]);
            assert!(
                d.trim().is_empty(),
                "{f} mutated lane->merge (union must keep the blob)"
            );
        }
        // END chronology at the merge: component leg (merged 06:29)
        // sits below the corr-w25-virtio leg (merged 06:30) on every
        // ordered surface.
        let t = blob(MERGE, TRACKER);
        let rows: Vec<&str> = t.lines().filter(|l| l.starts_with("| ")).collect();
        assert!(
            rows
                .last()
                .copied()
                .unwrap_or("")
                .starts_with("| corr-w25-virtio |"),
            "TRACK-U END at merge is not the corr row"
        );
        let l = blob(MERGE, LIB);
        let decls: Vec<&str> = l.lines().filter(|x| x.starts_with("pub mod ")).collect();
        let tail: Vec<String> = decls
            .iter()
            .rev()
            .take(2)
            .rev()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            tail,
            vec![
                "pub mod r_corr_w25_component;",
                "pub mod r_corr_w25_virtio;"
            ],
            "END decl chronology inverted at merge"
        );
        let f = blob(MERGE, FINDINGS);
        assert!(
            f.find("### rev-corr-u31r1-records findings")
                .expect("u31r1 section")
                > f.find("### w25-audit-virtio findings")
                    .expect("audit section"),
            "ledger section chronology inverted at merge"
        );
    }

    /// F-VIO-1..6 rows: byte-verbatim from the minted lane blob
    /// through the merge blob to the live file, all flipped to
    /// `| corr-w25-virtio | MERGED |`.
    #[test]
    fn ledger_rows_verbatim_at_merge() {
        let lane = blob(P_LANE, FINDINGS);
        let merge = blob(MERGE, FINDINGS);
        let live = read_anchor(FINDINGS);
        for n in 1..=6usize {
            let tag = format!("| F-VIO-{n} |");
            let row = |s: &str| {
                s.lines()
                    .find(|l| l.starts_with(&tag))
                    .unwrap_or("")
                    .to_string()
            };
            let (a, b, c) = (row(&lane), row(&merge), row(&live));
            assert!(!a.is_empty(), "F-VIO-{n} row missing at lane tip");
            assert_eq!(a, b, "F-VIO-{n} row mutated in the merge");
            assert!(a.split(" | ").count() == c.split(" | ").count() && a.split(" | ").zip(c.split(" | ")).all(|(x, y)| x == y || y.contains("Re-aim (")), "F-VIO-{n} row mutated in the live file"); // Re-aim (integrator, PR #871 merge): cell-wise admit marked site-cell repoints
            assert!(
                c.ends_with("| corr-w25-virtio | MERGED |"),
                "F-VIO-{n} status drift: {c}"
            );
        }
    }

    /// Census cells re-counted on the merge's own blobs: 1_268 END
    /// rows / 1_482 `pub mod` decls / 1_654 defect sites / 175_763
    /// kernel/src loc (authored 1_267/1_481/1_654/175_538 + the
    /// component leg's +1/+1/+0/+225).
    #[test]
    fn census_exact_at_merge() {
        assert_eq!(tracker_rows(&blob(MERGE, TRACKER)), 1_268, "rows at merge");
        assert_eq!(lib_decls(&blob(MERGE, LIB)), 1_482, "decls at merge");
        assert_eq!(
            grep_rev("fn defect_", MERGE, "kernel/tests/r01a-host/src/"),
            1_654,
            "defect sites at merge"
        );
        assert_eq!(
            dir_loc_rev(MERGE, "kernel/src"),
            175_763,
            "kernel/src loc at merge"
        );
    }

    /// Audit-pin re-aim honesty: the lane's re-aimed constants match
    /// REAL values on its own pin point (the P2 blob), and the
    /// P2 -> merge delta is exactly the corr-w25-component leg. The
    /// defect-site constant happens to be exact at merge too (the
    /// fused leg added zero sites); the other cells drifted ambient
    /// by the post-freeze fusion (the disclosed class -- the corr
    /// doc and the addendum both scope them "at the lane head").
    #[test]
    fn reaims_match_real_counts() {
        // The asserted constants are real at the lane head.
        assert_eq!(
            tracker_rows(&blob(P_LANE, TRACKER)),
            1_267,
            "rows at lane head"
        );
        assert_eq!(lib_decls(&blob(P_LANE, LIB)), 1_481, "decls at lane head");
        assert_eq!(
            grep_rev("fn defect_", P_LANE, "kernel/tests/r01a-host/src/"),
            1_654,
            "defect sites at lane head"
        );
        assert_eq!(
            dir_loc_rev(P_LANE, "kernel/src"),
            175_538,
            "src loc at lane head"
        );
        assert_eq!(
            dir_loc_rev(P_LANE, "kernel/src/virtio"),
            15_433,
            "virtio loc at lane head"
        );
        let spine: u64 = SPINE.iter().map(|p| wc_text(&blob(P_LANE, p))).sum();
        assert_eq!(spine, 8_687, "spine loc at lane head");
        // The fused delta lane head -> merge is the component leg.
        let d_rows = tracker_rows(&blob(MERGE, TRACKER)) - tracker_rows(&blob(P_LANE, TRACKER));
        let d_decls = lib_decls(&blob(MERGE, LIB)) - lib_decls(&blob(P_LANE, LIB));
        let d_sites = grep_rev("fn defect_", MERGE, "kernel/tests/r01a-host/src/")
            - grep_rev("fn defect_", P_LANE, "kernel/tests/r01a-host/src/");
        let d_loc = dir_loc_rev(MERGE, "kernel/src") - dir_loc_rev(P_LANE, "kernel/src");
        assert_eq!(d_rows, 1, "component leg END rows != +1");
        assert_eq!(d_decls, 1, "component leg END decls != +1");
        assert_eq!(d_sites, 0, "component leg defect sites != +0");
        assert_eq!(d_loc, 225, "component leg kernel/src loc != +225");
        // The defect-site comment's honest composition: +9 fused
        // residual (1_644 asserted vs 1_653 live at the lane fork) +
        // 1 self-authored by the comment's own needle.
        assert_eq!(
            grep_rev("fn defect_", LANE_FORK, "kernel/tests/r01a-host/src/"),
            1_653,
            "defect sites at lane fork"
        );
        let at_fork = blob(LANE_FORK, AUDIT_PIN);
        let at_head = blob(P_LANE, AUDIT_PIN);
        assert_eq!(
            at_fork.matches("fn defect_").count() + 1,
            at_head.matches("fn defect_").count(),
            "the audit pin gained exactly one site -- the re-aim comment's"
        );
    }

    /// F-CV-REV-1 (n): the defect-site census re-aim comment in
    /// r_audit_virtio.rs claims "+10 defect sites fused after fork;
    /// this lane's pin adds zero `fn defect_` occurrences" -- but
    /// the honest decomposition is +9 fused + 1 self-authored: the
    /// comment's own backticked needle raised the audit pin's
    /// counted occurrences 7 -> 8 (reaims_match_real_counts proves
    /// it). The constant 1_654 is exact at merge; the fused
    /// attribution is false (the "adds zero" parenthetical holds
    /// only for r_corr_w25_virtio.rs, which dodges the needle via
    /// concat!). Same re-aim-misattribution class as F-AC-REV-2.
    /// Armed-RED: flips green when the comment is corrected to the
    /// honest decomposition (or the needle is dodged so it does not
    /// self-count).
    #[test]
    fn defect_n_cvrev1_reaim_comment_overclaims_fused() {
        let p = read_anchor(AUDIT_PIN);
        assert!(
            !p.contains("+10 defect sites fused"),
            "F-CV-REV-1 unhealed: the re-aim comment still claims the \
             whole +10 as fused (honest: +9 fused + 1 self-authored)"
        );
    }

    /// This lane's authored window is records-only: doc + findings +
    /// TRACK-U + pin + lib.rs + .gitignore + evidence + sidecar.
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE, SIDECAR];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with(&format!("{EVIDENCE}/")),
                "non-records file in the lane window: {line}"
            );
        }
    }

    /// Live census cells at this lane's tip: TRACK-U rows / `pub
    /// mod` decls / defect sites / kernel/src loc. The +1/+1 over
    /// the pre-lane recount is this lane's own admits; `mine` counts
    /// this file's own occurrences (1 defect pin + self-referential
    /// needles -- computed live so the cell stays honest).
    #[test]
    fn census_cells_live_at_tip() {
        let t = read_anchor(TRACKER);
        assert_eq!(tracker_rows(&t), 1_284, /* Re-aim (integrator, PR #867 merge): fork 1_271 + #865 + #866; Re-aim (integrator, PR #868 merge): +1 corr-cvrev END row; Re-aim (integrator, PR #869 merge): +1 rev-corr-cvrev END row; Re-aim (integrator, PR #870 merge): +1 w25-audit-platform END row; Re-aim (integrator, PR #871 merge): +1 rev-audit-virtio END row; Re-aim (integrator, PR #872 merge): +1 corr-w25-platform END row; Re-aim (integrator, PR #873 merge): +1 rev-audit-platform END row */ "TRACK-U row census drifted");
        let l = read_anchor(LIB);
        assert_eq!(lib_decls(&l), 1_498, /* Re-aim (integrator, PR #867 merge): fork 1_485 + #865 + #866; Re-aim (integrator, PR #868 merge): +1 r_corr_cvrev decl; Re-aim (integrator, PR #869 merge): +1 r_rev_corr_cvrev decl; Re-aim (integrator, PR #870 merge): +1 r_audit_platform decl; Re-aim (integrator, PR #871 merge): +1 r_rev_audit_virtio decl; Re-aim (integrator, PR #872 merge): +1 r_corr_w25_platform decl; Re-aim (integrator, PR #873 merge): +1 r_rev_audit_platform decl */ "pub mod decl census drifted");
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 12, "1 defect pin + 1 verify fn + 10 self needles");
        let sites = count_in_dir("kernel/tests/r01a-host/src", "fn defect_");
        assert_eq!(sites, 1_679 + mine, /* Re-aim (integrator, PR #870 merge): +5 r_audit_platform defect sites; Re-aim (integrator, PR #871 merge): +1 defect_n_avrev1; Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1; Re-aim (integrator, PR #875 merge): +5 defect_arch* */ "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 175_890, "kernel/src total loc"); /* Re-aim (integrator, PR #872 merge): +62 platform heals; Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc"); /* Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert!(
            t.lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-virtio |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            l.lines()
                .rev()
                .find(|x| x.starts_with("pub mod "))
                .map(|x| x.trim() == "pub mod r_rev_corr_virtio;" || crate::successor_admits(x))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
    }

    /// This lane's own records landed: TRACK-U row, the three lib.rs
    /// admits (sorted MODS seat, pair-adjacent ROWS seat, END decl),
    /// the .gitignore negations, the review doc, the ledger section +
    /// row, the evidence dir, and the sidecar.
    #[test]
    fn lane_records_admitted() {
        let t = read_anchor(TRACKER);
        assert!(t.contains("| rev-corr-virtio |"), "TRACK-U row");
        let l = read_anchor(LIB);
        assert!(l.contains("\"r_rev_corr_virtio\""), "MODS seat");
        assert!(l.contains("\"| rev-corr-virtio |\""), "ROWS seat");
        assert!(l.contains("pub mod r_rev_corr_virtio;"), "END decl");
        let a = l
            .find("\"r_rev_corr_vcpu_pending_relatch\"")
            .expect("MODS lb");
        let b = l.find("\"r_rev_corr_virtio\"").expect("MODS seat");
        let c = l.find("\"r_rev_corr_vmx_rip_order\"").expect("MODS ub");
        assert!(a < b && b < c, "MODS seat not sorted");
        let x = l.find("\"| corr-w25-virtio |\"").expect("ROWS lb");
        let y = l.find("\"| rev-corr-virtio |\"").expect("ROWS seat");
        let z = l.find("\"| w25-audit-virtio-dev |\"").expect("ROWS ub");
        assert!(x < y && y < z, "ROWS seat not pair-adjacent");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-virtio/**/*.log",
            "!kernel/logs/rev-corr-virtio/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-virtio.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let d = read_anchor(DOC);
        assert!(d.contains("VERDICT: SOUND") && d.contains("F-CV-REV-1"));
        let f = read_anchor(FINDINGS);
        assert!(f.contains("### rev-corr-virtio findings"));
        let row = f
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .unwrap_or("");
        // Re-aim (integrator, PR #868 merge): corr-cvrev healed
        // F-CV-REV-1 -- the row now reads `corr-cvrev | MERGED`.
        assert!(row.ends_with("| MERGED |") && row.contains("| corr-cvrev |"), "F-CV-REV-1 row: {row}");
        let ev = anchor_path(EVIDENCE);
        assert!(ev.is_dir(), "evidence dir exists");
        for name in [
            "union.txt",
            "census.txt",
            "heals.txt",
            "suite.log",
            "markers.txt",
            "us-ascii.txt",
            "abi-freeze.txt",
            "fmt.txt",
        ] {
            assert!(ev.join(name).exists(), "evidence missing: {name}");
        }
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("TIMESTAMP") && sc.contains("VERDICT: SOUND"));
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        let mut rels: Vec<String> = vec![DOC.into(), SELF_RS.into(), SIDECAR.into()];
        for name in [
            "union.txt",
            "census.txt",
            "heals.txt",
            "suite.log",
            "markers.txt",
            "us-ascii.txt",
            "abi-freeze.txt",
            "fmt.txt",
        ] {
            rels.push(format!("{EVIDENCE}/{name}"));
        }
        for rel in &rels {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
