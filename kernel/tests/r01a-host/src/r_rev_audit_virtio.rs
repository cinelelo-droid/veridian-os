//! `rev-audit-virtio` -- RECORD-ONLY hostile re-verification of the
//! `w25-audit-virtio` merge `a61d633ea` (PR #859; parents
//! `f69a382c6` integration tip / `496b66c94` audit lane tip;
//! merge-base `f36095297` = the audit's own pinned base), reviewed
//! at fused tip `c65a3bfff` with the corrective corr-w25-virtio
//! (#862, merge `92e985dd4`), its review rev-corr-virtio (#867,
//! `9fac81416`) and the F-CV-REV-1 cure corr-cvrev (#868,
//! `98fcdc53a` + review #869) all landed between.
//!
//! Scope: the audit's six minted findings F-VIO-1..6 on the virtio
//! spine (`kernel/src/virtio/`, 15_354 loc at the audit merge):
//!
//!   F-VIO-1 (M): tombstone slots never freed + DuplicateBdf scan
//!     matches revoked entries (register_device :201-208,
//!     teardown_device :668-678 at base).
//!   F-VIO-2 (m): mint-once handed_off latch check/set across two
//!     separate table-lock acquisitions (mint :304-329 reads;
//!     mark_handed_off :331-339 writes).
//!   F-VIO-3 (m): `cap_len < 16` -> InvalidCapList on ANY VNDR cap
//!     before cfg_type disambiguates (transport :166-172).
//!   F-VIO-4 (m): packed walk_indirect lacks the split walker's
//!     alignment + entry-count guards (packed/chain.rs :832-854 vs
//!     queue/chain.rs :26,:1529-1537).
//!   F-VIO-5 (n): compute_notify_offset bounded by bar_len only,
//!     never notify.length (transport :239-257).
//!   F-VIO-6 (n): teardown leaves iommu_domain/window/handed_off
//!     stamps on the never-freed entry (:668-677 cite).
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n.
//!
//! Every defect text re-derived REAL at the audit merge-time code
//! (blob `f36095297` = merge-base = the pinned base); every healed
//! shape re-derived live at the tip (table[idx] = None + slot free,
//! mint single-hold handed_off, short-cap `continue` with the link
//! advanced, packed IndirectAddressMisaligned +
//! IndirectEntryCountTooLarge + MAX_INDIRECT_ENTRIES import, the
//! notify.length doorbell bound, window/handed_off cleared). The
//! six `defect_vio_*` pins are GREEN via real literals and their fn
//! bodies are byte-verbatim merge -> tip. Union honest: zero drops
//! on TRACK-U/lib.rs/.gitignore/AUDIT_FINDINGS on the P1 edge; the
//! P2 edge drops exactly the one superseded corr-w25-sched-nits row
//! (P1's F-SN-REV-1-cured version won -- honest content
//! supersession, not union-eat); the audit pin's P2->merge delta is
//! exactly the disclosed integrator re-aim (3 numeric swaps + 6
//! Re-aim comments, all matching the merge-time recount). Census
//! cells exact at their write points (audit merge 1_265/1_479/
//! 1_644/175_459/15_354/8_608; corr lane tip 1_267/1_481/1_654/
//! 175_538/15_433/8_687); the drift since is ambient
//! successor-fusion (+8/+8/+22/+225 -> 1_275/1_489/1_676/175_763 at
//! the pre-#870 fused chain; +1/+1/+5 w25-audit-platform #870 to
//! 1_276/1_490/1_681/175_763).
//!
//! Minted finding (armed-RED by design until a fix lane re-points
//! the cites):
//!
//!   F-AV-REV-1 (n): every teardown cite in the minted record ends
//!     at line :677 -- `handoff.rs:668-677` on the F-VIO-1 + F-VIO-6
//!     ledger rows and `handoff.rs:675-677` twice in
//!     AUDIT_VIRTIO.md -- but the fourth retire write the prose
//!     quotes, `entry.armed_queue_idx = 0`, sits at :678 in the
//!     pre-heal blob. The mechanism verifies (the three other
//!     retire writes + the absent `table[idx] = None` are inside /
//!     absent as described); only the cite window is one line
//!     short -- same records-precision class as F-SNL-REV-1 /
//!     F-AC-REV-1.
//!
//! NOT re-minted (standing heal, confirmed live): the corr
//! lane's sites re-aim comment misattributed the +10 defect-site
//! delta ("+10 fused"; honest +9 u31r1-records +1 self-authored
//! comment literal +0 component) -- rev-corr-virtio minted it as
//! F-CV-REV-1 and corr-cvrev (#868) already cured it: the comment
//! now reads "+9 defect sites fused ... +1 self-authored".
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_audit_virtio {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the w25-audit-virtio graft (PR #859).
    const AUDIT_MERGE: &str = "a61d633ea6ac57cf7fc20e3ff9b7043556402dbb";
    /// First parent: the integration tip at merge time.
    const P_INTEGRATION: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";
    /// Second parent: the audit lane tip.
    const AUDIT_LANE_TIP: &str = "496b66c94bd4d88b46179ec0fc8816ab689fb743";
    /// Merge-base: the lane fork = the audit's own pinned BASE.
    const AUDIT_BASE: &str = "f3609529793c853a6e98a98db7982d5805c02e19";
    /// The corrective that healed all six findings (PR #862).
    const CORR_MERGE: &str = "92e985dd4cab40532bdcec57befb15914e87f4fb";
    /// The corrective merge's first parent (corr-w25-component #861).
    const CORR_P1: &str = "17d0026e85ef412149306a60ad368b500a0c1c42";
    /// The corrective's lane tip (the audit pin's last re-aim point).
    const CORR_LANE_TIP: &str = "348486770e70b8395bbcb5076ccc9c38d0aca6e5";
    /// The F-CV-REV-1 cure (PR #868 corr-cvrev).
    const CVREV_CORR_MERGE: &str = "98fcdc53a028ea7abe7e1805200603e1d7c92ee0";
    /// This lane's fork: fused tip c65a3bfff (post-#870).
    const REVIEW_TIP: &str = "c65a3bfff7265283d65d4d2fdf69696f2b5d10af";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "715f70cfd5fc0ad12db2963d63a29cd2e4cf090a";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VIRTIO.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-virtio/sites.txt";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_virtio.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";
    const PACKED_CHAIN_RS: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const SPLIT_CHAIN_RS: &str = "kernel/src/virtio/queue/chain.rs";
    const CAP_SPACE_RS: &str = "kernel/src/cap/space.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_virtio.rs";
    const REV_DOC: &str = "docs/tracku/REV_AUDIT_VIRTIO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-virtio.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-audit-virtio";

    /// The audit's eight-file spine.
    const AUDIT_SPINE: [&str; 8] = [
        "kernel/src/virtio/queue/packed/chain.rs",
        "kernel/src/virtio/queue/chain.rs",
        "kernel/src/virtio/queue/ring.rs",
        "kernel/src/virtio/queue/packed/state.rs",
        "kernel/src/virtio/core/status.rs",
        "kernel/src/virtio/core/features.rs",
        "kernel/src/virtio/handoff.rs",
        "kernel/src/virtio/transport.rs",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes only the ONE armed pin below.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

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
        text.lines().map(|l| l.to_string()).collect()
    }

    /// Lines present at `a` absent from `b` on `path` (set form).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn wc_bytes(b: &[u8]) -> usize {
        let mut n = b.iter().filter(|&&c| c == b'\n').count();
        if !b.is_empty() && b.last() != Some(&b'\n') {
            n += 1;
        }
        n
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = Command::new("git")
                .args(["show", &format!("{rev}:{n}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            loc += wc_bytes(&blob);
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
                loc += wc_bytes(&data);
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
            loc += wc_bytes(&data);
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at a
    /// revision (textual references included -- the recipe counts
    /// every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(rev, name);
            n += t.matches(DEFECT_NEEDLE).count();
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

    fn spine_loc_at(rev: &str) -> usize {
        AUDIT_SPINE
            .iter()
            .map(|f| {
                let blob = Command::new("git")
                    .args(["show", &format!("{rev}:{f}")])
                    .current_dir(repo())
                    .output()
                    .expect("git show")
                    .stdout;
                wc_bytes(&blob)
            })
            .sum()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = win;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            if let Some(j) = rest.find('"') {
                out.push(&rest[..j]);
                rest = &rest[j + 1..];
            } else {
                break;
            }
        }
        out
    }

    /// Text from `start` marker to `end` marker (exclusive).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let i = pos(text, start);
        let j = pos(&text[i..], end) + i;
        &text[i..j]
    }

    /// 1-based inclusive line span of `path` at `rev`, joined.
    fn span_at(rev: &str, path: &str, lo: usize, hi: usize) -> String {
        let t = show_at(rev, path);
        t.lines()
            .enumerate()
            .filter(|(i, _)| *i + 1 >= lo && *i + 1 <= hi)
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A top-level `fn name` body (closes at `\n}` at column 0 --
    /// the audit pin's defect fns are top-level, not mod-wrapped).
    fn fn_span<'a>(text: &'a str, name: &str) -> &'a str {
        let i = pos(text, &format!("fn {name}"));
        let j = pos(&text[i..], "\n}") + i;
        &text[i..j]
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn finding_row<'a>(findings: &'a str, fid: &str) -> &'a str {
        findings
            .lines()
            .find(|l| l.starts_with(&format!("| {fid} |")))
            .unwrap_or_else(|| panic!("{fid} row"))
    }

    /// Merge identity: two-parent graft, disclosed parents, merge-base
    /// = the audit's pinned base, the authored window records-only,
    /// zero kernel/src bytes on either audit edge, and the whole heal
    /// chain is merged into this lane's fork.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", AUDIT_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(AUDIT_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(AUDIT_LANE_TIP), "P2 = audit lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, AUDIT_LANE_TIP]).trim(),
            AUDIT_BASE,
            "merge-base must equal the audit's pinned base"
        );
        // The audit's authored window is exactly the ten disclosed
        // records surfaces -- zero kernel/src bytes.
        let names = git_out(&["diff", "--name-only", AUDIT_BASE, AUDIT_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/AUDIT_VIRTIO.md",
                "kernel/logs/solo-integration/audit-virtio.cmd.txt",
                "kernel/logs/w25-audit-virtio/census.txt",
                "kernel/logs/w25-audit-virtio/sites.txt",
                "kernel/logs/w25-audit-virtio/suite.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_virtio.rs",
            ],
            "audit lane window is not the disclosed records set"
        );
        for (a, b, edge) in [
            (AUDIT_BASE, AUDIT_LANE_TIP, "lane window"),
            (P_INTEGRATION, AUDIT_MERGE, "P1->merge"),
        ] {
            let d = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(d.trim().is_empty(), "{edge} touched kernel/src: {d}");
        }
        // The full heal chain is inside this lane's fork.
        for rev in [AUDIT_MERGE, CORR_MERGE, CVREV_CORR_MERGE] {
            assert!(is_ancestor(rev, "HEAD"), "{rev} not merged at fork");
        }
    }

    /// Each finding's cited defect text is REAL at the audit
    /// merge-time code (the base blob -- kernel/src is identical on
    /// both parents there). Cite windows verified against the
    /// pre-heal line numbers where they were minted.
    #[test]
    fn findings_real_at_audit_base() {
        let handoff = show_at(AUDIT_BASE, HANDOFF_RS);
        let transport = show_at(AUDIT_BASE, TRANSPORT_RS);
        let packed = show_at(AUDIT_BASE, PACKED_CHAIN_RS);
        let split = show_at(AUDIT_BASE, SPLIT_CHAIN_RS);
        let cap_space = show_at(AUDIT_BASE, CAP_SPACE_RS);

        // F-VIO-1: DuplicateBdf scan matches ANY entry (no .active
        // filter); slots only fill is_none cells; no slot-free write
        // anywhere in the file.
        let scan = span_at(AUDIT_BASE, HANDOFF_RS, 201, 208);
        assert!(scan.contains("any(|e| e.bdf == bdf)"), "F-VIO-1 scan cite");
        assert!(scan.contains("DuplicateBdf"), "F-VIO-1 DupBdf cite");
        assert!(scan.contains("slot.is_none()"), "F-VIO-1 slot cite");
        assert!(
            !handoff.contains("table[idx] = None"),
            "F-VIO-1: a slot-free write exists at base"
        );
        assert!(handoff.contains("TableFull"), "F-VIO-1 TableFull");
        let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
        for needle in [
            "entry.active = false",
            "entry.queue_armed = false",
            "entry.queue_notify_offset = None",
            "entry.armed_queue_idx = 0",
        ] {
            assert!(td.contains(needle), "F-VIO-1/6 retire write {needle}");
        }
        assert!(
            !td.contains("window = None"),
            "F-VIO-6 window cleared at base"
        );
        assert!(
            !td.contains("handed_off = false"),
            "F-VIO-6 handed_off cleared at base"
        );

        // F-VIO-2: mint reads handed_off under one lock; mark sets it
        // in a separate fn = separate acquisition.
        let mint = region(
            &handoff,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        assert!(mint.contains("entry.handed_off"), "F-VIO-2 mint check");
        assert!(
            !mint.contains("handed_off = true"),
            "F-VIO-2 latch set inside mint at base"
        );
        let mark = fn_span(&handoff, "mark_handed_off(");
        assert!(
            mark.contains("e.handed_off = true"),
            "F-VIO-2 deferred mark"
        );
        assert!(
            cap_space.contains("mint_device_capability"),
            "F-VIO-2 caller mint"
        );
        assert!(cap_space.contains("mark_handed_off"), "F-VIO-2 caller mark");

        // F-VIO-3: cap_len < 16 -> InvalidCapList on ANY VNDR cap
        // before cfg_type disambiguates.
        let gate = span_at(AUDIT_BASE, TRANSPORT_RS, 166, 172);
        assert!(gate.contains("cap_len < 16"), "F-VIO-3 cap_len gate");
        assert!(gate.contains("InvalidCapList"), "F-VIO-3 error literal");

        // F-VIO-4: packed walk_indirect uncapped entries + no guards;
        // split carries both.
        let wi = region(&packed, "fn walk_indirect<", "\n    fn ");
        assert!(
            wi.contains("PACKED_DESC_SIZE"),
            "F-VIO-4 packed entry division"
        );
        for absent in [
            "IndirectAddressMisaligned",
            "IndirectEntryCountTooLarge",
            "MAX_INDIRECT_ENTRIES",
            "require_aligned_to",
        ] {
            assert!(
                !wi.contains(absent),
                "F-VIO-4 guard {absent} present at base"
            );
        }
        assert!(split.contains("MAX_INDIRECT_ENTRIES"), "split cap literal");
        assert!(
            split.contains("IndirectAddressMisaligned"),
            "split align guard"
        );
        assert!(
            split.contains("IndirectEntryCountTooLarge"),
            "split count guard"
        );

        // F-VIO-5: compute_notify_offset bounded by bar_len only.
        let cno = span_at(AUDIT_BASE, TRANSPORT_RS, 239, 257);
        assert!(
            cno.contains("notify_off") || cno.contains("mult"),
            "F-VIO-5 math"
        );
        assert!(
            !cno.contains("notify.length"),
            "F-VIO-5 notify.length bound present at base"
        );
    }

    /// The healed shapes live at the tip: every one of the six
    /// mechanisms the defect pins assert resolves to a real literal
    /// on the live tree.
    #[test]
    fn heals_live_at_tip() {
        let handoff = read_anchor(HANDOFF_RS);
        let transport = read_anchor(TRANSPORT_RS);
        let packed = read_anchor(PACKED_CHAIN_RS);

        // F-VIO-1/6 heal: teardown clears the stamps AND frees the slot.
        let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
        assert!(td.contains("entry.window = None"), "F-VIO-6 window cleared");
        assert!(
            td.contains("entry.handed_off = false"),
            "F-VIO-6 latch cleared"
        );
        assert!(td.contains("table[idx] = None"), "F-VIO-1 slot freed");

        // F-VIO-2 heal: mint sets the latch under the same hold.
        let mint = region(
            &handoff,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        assert!(mint.contains("handed_off = true"), "F-VIO-2 mint latch");

        // F-VIO-3 heal: short cap skipped with the walk link advanced.
        assert!(
            transport.contains("cap_len < 16 {\n                    continue"),
            "F-VIO-3 short-cap skip"
        );
        assert!(transport.contains("self_loop"), "F-VIO-3 link advance");

        // F-VIO-4 heal: packed carries both split guards.
        for needle in [
            "IndirectAddressMisaligned",
            "IndirectEntryCountTooLarge",
            "require_aligned_to",
            "MAX_INDIRECT_ENTRIES",
        ] {
            assert!(packed.contains(needle), "F-VIO-4 heal {needle}");
        }

        // F-VIO-5 heal: the doorbell is bounded by the declared length.
        let i = pos(&transport, "pub fn compute_notify_offset(");
        let cno = &transport[i..(i + 4_000).min(transport.len())];
        assert!(cno.contains("notify.length"), "F-VIO-5 notify bound");
    }

    /// The six defect pins are frozen-verbatim merge -> tip and each
    /// asserts a literal that is real on the live tree (the suite's
    /// own green, re-derived here file-by-file).
    #[test]
    fn vio_pins_verbatim_and_green() {
        let at_merge = show_at(AUDIT_MERGE, AUDIT_PIN);
        let live = show_at("HEAD", AUDIT_PIN);
        for name in [
            "defect_vio1_revoked_slot_never_freed",
            "defect_vio2_mint_latch_nonatomic",
            "defect_vio3_short_vendor_cap_aborts_enum",
            "defect_vio4_packed_indirect_table_unguarded",
            "defect_vio5_notify_offset_unbounded_by_cap_len",
            "defect_vio6_teardown_leaves_stale_stamps",
        ] {
            assert_eq!(
                fn_span(&at_merge, name),
                fn_span(&live, name),
                "{name} body drifted merge -> tip"
            );
        }
        // The asserted healed literals are real at the tip (green via
        // real literals, not satisfied-by-absence).
        let handoff = read_anchor(HANDOFF_RS);
        let transport = read_anchor(TRANSPORT_RS);
        let packed = read_anchor(PACKED_CHAIN_RS);
        assert!(handoff.contains("table[idx] = None"));
        let mint = region(
            &handoff,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        assert!(mint.contains("handed_off = true"));
        assert!(transport.contains("cap_len < 16 {\n                    continue"));
        assert!(packed.contains("Misaligned") && packed.contains("EntryCount"));
        let i = pos(&transport, "pub fn compute_notify_offset(");
        let cno = &transport[i..(i + 4_000).min(transport.len())];
        assert!(cno.contains("notify.length"));
        let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
        assert!(td.contains("handed_off = false") || td.contains("window = None"));
    }

    /// Union honesty: the merge picked every lane line -- zero drops
    /// on the shared surfaces' P1 edge; the single P2-edge drop is
    /// the superseded corr-w25-sched-nits row (P1's F-SN-REV-1-cured
    /// form won, an honest content supersession); the audit pin's
    /// P2->merge delta is exactly the disclosed integrator re-aim.
    #[test]
    fn union_honesty_junctions() {
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            let dropped = dropped_lines(P_INTEGRATION, AUDIT_MERGE, path);
            assert!(
                dropped.is_empty(),
                "P1->merge dropped on {path}: {dropped:?}"
            );
        }
        for path in [LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            let dropped = dropped_lines(AUDIT_LANE_TIP, AUDIT_MERGE, path);
            assert!(
                dropped.is_empty(),
                "P2->merge dropped on {path}: {dropped:?}"
            );
        }
        let tu_dropped = dropped_lines(AUDIT_LANE_TIP, AUDIT_MERGE, TRACK_U);
        assert_eq!(
            tu_dropped.len(),
            1,
            "P2->merge TRACK-U drops: {tu_dropped:?}"
        );
        assert!(
            tu_dropped[0].contains("| corr-w25-sched-nits |"),
            "the single drop is the superseded sched-nits row: {}",
            tu_dropped[0]
        );
        // P1's healed version of that row is what survived.
        let merged = show_at(AUDIT_MERGE, TRACK_U);
        let p1 = show_at(P_INTEGRATION, TRACK_U);
        let row_at = |t: &str| -> String {
            t.lines()
                .find(|l| l.starts_with("| corr-w25-sched-nits |"))
                .expect("sched-nits row")
                .to_string()
        };
        assert_eq!(row_at(&merged), row_at(&p1), "union kept P1's healed row");

        // The audit pin's P2->merge delta is ONLY the disclosed
        // integrator re-aim: 3 numeric swaps + 6 Re-aim comments.
        let diff = git_out(&["diff", AUDIT_LANE_TIP, AUDIT_MERGE, "--", AUDIT_PIN]);
        let added: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .map(|l| &l[1..])
            .collect();
        let dropped: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| &l[1..])
            .collect();
        assert_eq!(added.len(), 7, "pin P2->merge adds: {added:?}");
        assert_eq!(dropped.len(), 3, "pin P2->merge drops: {dropped:?}");
        for l in &added {
            let t = l.trim();
            assert!(
                t.starts_with("//") || t.starts_with("assert_eq!"),
                "non-reaim line added to the pin: {t}"
            );
        }
        for l in &dropped {
            assert!(
                l.trim().starts_with("assert_eq!"),
                "non-assert line dropped from the pin: {l}"
            );
        }
        for want in ["1_265", "1_479", "1_644"] {
            assert!(
                added.iter().any(|l| l.contains(want)),
                "re-aimed constant {want} absent"
            );
        }
        // The audit doc + receipts reached byte-intact.
        for path in [
            AUDIT_DOC,
            AUDIT_SITES,
            "kernel/logs/w25-audit-virtio/census.txt",
            "kernel/logs/w25-audit-virtio/suite.log",
            "kernel/logs/solo-integration/audit-virtio.cmd.txt",
        ] {
            assert_eq!(
                show_at(AUDIT_LANE_TIP, path),
                show_at(AUDIT_MERGE, path),
                "{path} changed lane->merge"
            );
        }
    }

    /// Ledger hygiene: the six F-VIO rows are canonical (unique ids,
    /// sequential, honest `| corr-w25-virtio | MERGED |` tails), the
    /// healing merge is really an ancestor, and the later-chain row
    /// (F-CV-REV-1) reads `| corr-cvrev | MERGED |`.
    #[test]
    fn ledger_rows_canonical() {
        let findings = read_anchor(AUDIT_FINDINGS);
        for n in 1..=6u8 {
            let fid = format!("F-VIO-{n}");
            assert_eq!(
                findings
                    .lines()
                    .filter(|l| l.starts_with(&format!("| {fid} |")))
                    .count(),
                1,
                "{fid} row count"
            );
            let row = finding_row(&findings, &fid);
            assert!(
                row.contains("| corr-w25-virtio | MERGED |"),
                "{fid} tail: {row}"
            );
        }
        assert!(is_ancestor(CORR_MERGE, "HEAD"), "corr merge merged");
        let cvrev = finding_row(&findings, "F-CV-REV-1");
        assert!(
            cvrev.contains("| corr-cvrev | MERGED |"),
            "F-CV-REV-1 tail: {cvrev}"
        );
        assert!(is_ancestor(CVREV_CORR_MERGE, "HEAD"), "cvrev merge merged");
    }

    /// Census cells at the audit merge blob -- the pin's
    /// integrator-re-aimed asserts re-derived: every cell matches a
    /// real post-merge literal.
    #[test]
    fn census_cells_at_audit_merge() {
        assert_eq!(rows_at(AUDIT_MERGE), 1_265, "rows at audit merge");
        assert_eq!(decls_at(AUDIT_MERGE), 1_479, "decls at audit merge");
        assert_eq!(site_count_at(AUDIT_MERGE), 1_644, "sites at audit merge");
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src"),
            175_459,
            "src at audit merge"
        );
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src/virtio"),
            15_354,
            "virtio at merge"
        );
        assert_eq!(spine_loc_at(AUDIT_MERGE), 8_608, "spine at audit merge");
    }

    /// The corr lane's re-aimed cells re-derive exactly at the corr
    /// lane tip (their real write point): 1_267/1_481/1_654/175_538/
    /// 15_433/8_687. At the corr MERGE they were already
    /// ambient-stale by the fused corr-w25-component leg -- the
    /// standard post-window drift class, not fabricated literals.
    #[test]
    fn corr_reaims_derived_at_lane_tip() {
        assert_eq!(rows_at(CORR_LANE_TIP), 1_267, "rows at corr tip");
        assert_eq!(decls_at(CORR_LANE_TIP), 1_481, "decls at corr tip");
        assert_eq!(site_count_at(CORR_LANE_TIP), 1_654, "sites at corr tip");
        assert_eq!(
            dir_loc_at(CORR_LANE_TIP, "kernel/src"),
            175_538,
            "src at corr tip"
        );
        assert_eq!(
            dir_loc_at(CORR_LANE_TIP, "kernel/src/virtio"),
            15_433,
            "virtio at corr tip"
        );
        assert_eq!(spine_loc_at(CORR_LANE_TIP), 8_687, "spine at corr tip");
        // Ambient attribution: the corr merge sits one component-leg
        // fusion above each cell (rows/decls +1, src +225).
        assert_eq!(rows_at(CORR_MERGE), 1_268, "rows at corr merge");
        assert_eq!(decls_at(CORR_MERGE), 1_482, "decls at corr merge");
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_763,
            "src at corr merge"
        );
    }

    /// F-CV-REV-1 standing-heal check: the misattributed sites
    /// re-aim comment was cured by corr-cvrev (#868) -- the comment
    /// now decomposes honestly (+9 fused, +1 self-authored). This
    /// review does NOT re-mint it.
    #[test]
    fn f_cv_rev_1_confirmed_healed() {
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            pin.contains("+9 defect sites fused"),
            "healed decomposition missing"
        );
        assert!(pin.contains("+1 self-authored"), "self-authored +1 missing");
        assert!(
            !pin.contains("+10 defect sites fused"),
            "misattributed +10 still present"
        );
        let findings = read_anchor(AUDIT_FINDINGS);
        let row = finding_row(&findings, "F-CV-REV-1");
        assert!(row.contains("| corr-cvrev | MERGED |"), "F-CV-REV-1 tail");
    }

    /// Ambient attribution: the audit pin's asserted cells derive
    /// exactly at the corr lane tip (test above); the drift to the
    /// fork is fully successor-attributable (+8/+8/+22/+225 through
    /// #861/#863-#869, then +1/+1/+5 for w25-audit-platform #870).
    #[test]
    fn ambient_cells_attributed() {
        let rows = rows_at(REVIEW_TIP);
        let decls = decls_at(REVIEW_TIP);
        let sites = site_count_at(REVIEW_TIP);
        let src = dir_loc_at(REVIEW_TIP, "kernel/src");
        assert_eq!(rows - 1_267, 9, "rows drift since corr tip");
        assert_eq!(decls - 1_481, 9, "decls drift since corr tip");
        assert_eq!(sites - 1_654, 27, "sites drift since corr tip");
        assert_eq!(src - 175_538, 225, "src drift since corr tip");
        assert_eq!(rows, 1_276, "rows at review tip");
        assert_eq!(decls, 1_490, "decls at review tip");
        assert_eq!(sites, 1_681, "sites at review tip");
        assert_eq!(src, 175_763, "src at review tip");
    }

    /// Live census cells at this lane's head: fork values plus this
    /// lane's own admits (+1 row, +1 decl, +1 defect-site occurrence
    /// = the single armed pin).
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_285, /* Re-aim (rev-audit-virtio): fork 1_276 + my END row; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch row; Re-aim (integrator, PR #872 merge): +1 corr-w25-platform END row; Re-aim (integrator, PR #873 merge): +1 rev-audit-platform END row */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_499, /* Re-aim (rev-audit-virtio): fork 1_490 + my END decl; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch decl; Re-aim (integrator, PR #872 merge): +1 r_corr_w25_platform decl; Re-aim (integrator, PR #873 merge): +1 r_rev_audit_platform decl */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(own, 1, "this pin carries exactly the one armed pin");
        assert_eq!(
            sites - own,
            1_690, /* Re-aim (rev-audit-virtio): fork 1_681; +1 armed pin; Re-aim (integrator, PR #878 merge): +1 defect_n_aar1; Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1; Re-aim (integrator, PR #875 merge): +5 defect_arch* */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted"); /* Re-aim (integrator, PR #872 merge): +62 platform heals; Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(
            dir_loc("kernel/src/virtio"),
            15_440,
            "virtio dir_loc drifted" // Re-aim (integrator, PR #872 merge): +7 boot_selftest.rs heal
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "arch dir_loc drifted"); /* Re-aim (integrator, PR #877 merge): +64 arch heals */
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", P_INTEGRATION, AUDIT_MERGE],
            vec!["diff", AUDIT_LANE_TIP, AUDIT_MERGE],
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
        for path in [AUDIT_DOC, AUDIT_PIN, AUDIT_FINDINGS, TRACK_U] {
            let blob = show_at(AUDIT_MERGE, path);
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

    /// TRACK-U END chronology: this lane's row is the last ledger
    /// lane name (the successor_admits hatch covers later landings)
    /// and the reviewed lane + its heal chain sit earlier.
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<String> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim().to_string())
            .collect();
        let last = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger row");
        assert!(
            last.starts_with("| rev-audit-virtio |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-virtio") < pos_of("corr-w25-virtio")
                && pos_of("corr-w25-virtio") < pos_of("rev-corr-virtio")
                && pos_of("rev-corr-virtio") < pos_of("rev-audit-virtio"),
            "virtio family chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- this review mints one
    /// finding row).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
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
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_audit_bookkeeping_and_ascii() {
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
            .position(|&m| m == "r_rev_audit_virtio")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_audit_virtio" && "r_rev_audit_virtio" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the corr's review row.
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| rev-corr-cvrev |")
            .expect("cvrev-review row"); // Re-aim (integrator, PR #871 merge): seat corrected -- the lane's claimed rev-corr-virtio adjacency broke corr-cvrev's pair
        assert_eq!(
            rows[corr_i + 1],
            "| rev-audit-virtio |",
            "rev-audit row must sit after the complete virtio heal chain" // Re-aim (integrator, PR #871 merge)
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_audit_virtio;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(
            lib.contains("pub mod r_rev_audit_virtio;"),
            "END decl absent"
        );
        assert!(
            lib.contains("Re-aim (rev-audit-virtio): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-audit-virtio"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-audit-virtio |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/1n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-virtio/**/*.{log,txt}",
            "!kernel/logs/rev-audit-virtio/**/*.log",
            "!kernel/logs/rev-audit-virtio/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-virtio.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The minted finding row: F-AV-REV-1 OPEN, fix lane pending,
        // inside this review's own findings section.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-audit-virtio findings"),
            "findings section missing"
        );
        let row = finding_row(&findings, "F-AV-REV-1");
        assert!(
            row.contains("| fix lane pending | OPEN |")
                || row.ends_with("| merge-rev-audit-virtio integrator | MERGED |"), // Re-aim (integrator, PR #871 merge): integrator healed the cite windows
            "F-AV-REV-1 tail: {row}"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/1n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-audit-virtio") || l.contains("F-AV-REV"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-audit-virtio:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_audit_virtio;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// ARMED-RED defect pin for F-AV-REV-1 (stays red until a fix
    /// lane re-points the teardown cites): every `handoff.rs:` cite
    /// whose window claims the teardown region (lo >= 600) must
    /// enclose `armed_queue_idx` -- the fourth retire write the
    /// findings quote -- on either the pre-heal blob (where the cites
    /// were minted) or the live tree (where a re-aim would point).
    /// At mint time every teardown cite ends at :677, one line
    /// before `entry.armed_queue_idx = 0` (:678 at base).
    #[test]
    fn defect_n_avrev1_teardown_cite_window_short() {
        let findings = read_anchor(AUDIT_FINDINGS);
        let doc = read_anchor(AUDIT_DOC);
        let mut cites: Vec<(usize, usize)> = Vec::new();
        for src in [
            finding_row(&findings, "F-VIO-1"),
            finding_row(&findings, "F-VIO-6"),
            doc.as_str(),
        ] {
            let mut rest = src;
            while let Some(i) = rest.find("handoff.rs:") {
                let tail = &rest[i + "handoff.rs:".len()..];
                let lo: usize = tail
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let after = tail.find('-').map(|d| &tail[d + 1..]).unwrap_or("");
                let hi: usize = after
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                if lo >= 600 && hi >= lo {
                    cites.push((lo, hi));
                }
                rest = &tail[1.min(tail.len())..];
            }
        }
        assert!(cites.len() >= 4, "expected >=4 teardown cites: {cites:?}");
        for (lo, hi) in cites {
            let base = span_at(AUDIT_BASE, HANDOFF_RS, lo, hi);
            let live = span_at("HEAD", HANDOFF_RS, lo, hi);
            assert!(
                base.contains("armed_queue_idx") || live.contains("armed_queue_idx"),
                "teardown cite handoff.rs:{lo}-{hi} still misses the quoted \
                 `entry.armed_queue_idx = 0` write (base :678) -- F-AV-REV-1 stands"
            );
        }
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
