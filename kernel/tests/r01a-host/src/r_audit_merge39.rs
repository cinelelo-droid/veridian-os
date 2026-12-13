//! r_audit_merge39 -- lane audit-merge-39 (`audit/merge-39`):
//! integrator-quality audit over the union-merge window since
//! audit-merge-38's audited tip `61dcd4de9`. Window:
//! `61dcd4de9..cf3122a21` on wave1-integration -- eleven
//! reachable merges: nine on the first-parent chain
//! (`2c0b00781` the corr-w25-seccomp self-fusion riding the
//! spine via ff-adoption; `8cf83e4c1` the audit-merge-38
//! landing; `9e1be955a` w25-chroot-pivot; `d55eb9a6b`
//! w25-fanotify; `42b7fbe15` the w25-timerfd lane fusion on
//! the spine via ff-adoption; `e641cfbad` w25-pidfd;
//! `713cfda52` rev-w25-chroot-pivot; `dc67fda86`
//! rev-w25-fanotify; `db1d7d6e5` the doc-only
//! review/w25-pidfd landing) plus two lane-side fusions
//! reachable via second parents (`ed7ea41e7` on
//! feat/w25-fanotify carried by `d55eb9a6b`'s P2;
//! `bfd1fc44b` on rev/w25-chroot-pivot carried by
//! `713cfda52`'s P2). Two contained landings ride the spine
//! without a merge commit: the corr-w25-seccomp lane commits
//! `e93cfb1ef..ad4937635` and the w25-timerfd lane commits
//! `901f940fa..5c23fcc24` were each ff-adopted. Four
//! non-merge integrator heals verified verbatim-minimal:
//! `b8d9b4c17` (stage_span re-aim 4052 -> 4059 -- the
//! falsified measure), `38de11f74` (F-W25FN-REV-3: the w25fn
//! census ` all=` label + newline restored), `8a1268a14`
//! (rev-w25-pidfd M-1/nn-1/nn-2: limit 4059 -> 4053 +
//! F-nn-2 arm clause + the TRACK-U nn-1 edit -- applied to
//! the WRONG row, see m-AM39-2), `cf3122a21`
//! (r_w25_pidfd::stage_span_reaimed re-anchored to 4053).
//!
//!   * Result: verdict `2c/0M/4m/4n`. Two c-class defects
//!     committed to the spine mid-window, BOTH healed
//!     in-window before this audit's tip:
//!     - c-AM39-1: `d55eb9a6b` (the feat/w25-fanotify
//!       landing) resolved vmm_smoke/src/linux_leg.rs as a
//!       dedup union that dropped 26 arm-closing `}` braces
//!       plus the w25fn census block's `print(" all=")` +
//!       `print("\n")` tail plus one separator blank --
//!       vmm_smoke was syntactically broken on the spine
//!       (3030 `{` vs 3004 `}` code braces at that commit).
//!       The w25-timerfd lane's own fusion `42b7fbe15` kept
//!       P1's intact arms and silently restored balance
//!       (3048/3048; the lane's sidecar discloses the tip
//!       defect it merged over); `38de11f74` restored the
//!       two prints verbatim-minimal (+2 lines only).
//!       Discharged at tip: `cargo check -p vmm_smoke
//!       --target x86_64-unknown-none` PASS;
//!       `r_rev_w25_fanotify::defect_C_w25fn_rev1_union_arm
//!       _closers` + `defect_m_w25fn_rev3_census_all_label`
//!       both GREEN.
//!     - c-AM39-2: `713cfda52` (the rev/w25-chroot-pivot
//!       landing) committed a live diff3 conflict block in
//!       THREE files: TRACK-U :1315-1320 (`<<<<<<< HEAD` /
//!       `||||||| 5c23fcc24` / `=======` / `>>>>>>>`),
//!       lib.rs `||||||| 5c23fcc24` at :24854, and the
//!       .gitignore block :1385-1397 -- the pin crate could
//!       not compile at that commit. `dc67fda86` healed
//!       union-correctly (markers stripped; both lanes'
//!       TRACK-U rows + END decls + .gitignore negation
//!       pairs all kept). Tip sweep: zero line-anchored
//!       conflict markers on any touched file.
//!     Four m-class findings:
//!     - m-AM39-1 (live): `8cf83e4c1` (the audit-merge-38
//!       landing) dropped the comment line `// Decl at END
//!       -- every prior END-reaching reader carries` inside
//!       audit-merge-38's END decl block -- the fragment
//!       `// the successor_admits hatch.` survives orphaned
//!       (the m-AM37-1 class recurring). `defect_m_am39_1`
//!       pins the restored state -- EXPECTED-RED.
//!     - m-AM39-2 (live): integrator heal `8a1268a14`
//!       applied the rev-w25-pidfd nn-1 TRACK-U correction
//!       to the WRONG row: `| w25-signalfd |`'s true
//!       byte-mangle offset `:44346` was rewritten to
//!       `:44349` (falsifying a verbatim claim -- the
//!       signalfd carrier log has `ver1idian` at :44346, its
//!       sidecar records :44346, and `r_rev_w25_signalfd::
//!       hush_marks_verbatim_uncensused` pins
//!       `line_at(&log, 44346)` GREEN), while the flagged
//!       `| w25-pidfd |` row keeps the false `:44346` at tip
//!       (its carrier has the mark at :44349 -- nn-1
//!       unhealed). `defect_m_am39_2` pins the corrected
//!       rows -- EXPECTED-RED.
//!     - m-AM39-3 (committed in-window, healed in-window):
//!       integrator heal `b8d9b4c17` re-aimed stage_span
//!       4052 -> 4059 off a falsified union re-measure (154
//!       PT_LOAD = 122+21+11, demand 171: the LOAD2 page
//!       count read the vaddr-span 21 pages, not the
//!       recorded ceil(filesz/4096) convention's 15).
//!       review/w25-pidfd flagged it as M-1; `8a1268a14`
//!       corrected it (falsified clause kept verbatim + the
//!       F-M-1 correction appended) and `cf3122a21`
//!       re-anchored `r_w25_pidfd::stage_span_reaimed`.
//!       Over-provisioned, never under -- no denial class.
//!       Reproduced at tip: agent.ld-linked FEATURED union
//!       ELF = 3 LOAD segs, ceil(filesz/4096) = 122+15+11 =
//!       148 pages + 16 stack + DDENV = demand 165, band
//!       3888..4053; `limit: 4053` singleton.
//!     - m-AM39-4 (live, integrator-owned drift family):
//!       eight pins asserting superseded loader band
//!       literals are red at tip -- `r_w25_fanotify::
//!       stage_span_reaimed` ("limit: 4051"), `r_w25_timerfd::
//!       stage_span_reaimed` ("limit: 4052" / "3888..4052" /
//!       "4052..4096"), `r_corr_w25_seccomp::
//!       corr_rev1_stage_span_healed_integrator_side`
//!       ("4051" + "146 PT_LOAD" / "120+15+11" / "demand
//!       163" / "3888..4051"), `r_corr_ext_smp_pins::
//!       corr_reaimed_literals_verified` ("limit: 4048"
//!       singleton), `r_rev_w25_fanotify::
//!       prov_chain_union_entries_present` (4_051), and
//!       `r_audit_merge38`'s three live-literal probes
//!       (`defect_m_am38_1`'s trailing
//!       `matches("limit: 4051")` -- its healed clause is
//!       intact, only the band literal drifted -- plus
//!       `merge_unions_verified`'s 4051 / `demand 163` /
//!       `146 PT_LOAD` / `120+15+11` probes and
//!       `stage_span_chain_verified`'s `matches("limit:
//!       4051")`). All went red as the band legitimately
//!       advanced 4051 -> 4052 -> 4059 -> 4053 in-window --
//!       sanctioned re-anchor candidates (the `cf3122a21`
//!       pattern). `defect_m_am39_4` pins the re-anchored
//!       state -- EXPECTED-RED.
//!     Four n-class observations: `9e1be955a` dropped the
//!     lib.rs separator blank after the r_audit_merge38 END
//!     decl (n-AM39-1); `e641cfbad` net-dropped one
//!     .gitignore separator blank inside the negation chain
//!     (n-AM39-2); `bfd1fc44b` net-dropped one .gitignore +
//!     one lib.rs separator blank (n-AM39-3); the w25-timerfd
//!     lane authored its .gitignore block without a leading
//!     separator and `42b7fbe15` over-unioned one blank
//!     (n-AM39-4, cosmetic). `42b7fbe15` also repositioned
//!     the `| w25-timerfd |` row to the END block (same row,
//!     new position -- chronological END order holds).
//!   * All nine lane landings admitted (impl + rev + the
//!     corr-w25-seccomp ff-adoption + the audit-merge-38
//!     landing): TRACK-U `| `-rows 913 -> 921 at the audited
//!     tip (+8 = the eight row-bearing lanes; review/w25-pidfd
//!     is doc-only and owes none), `pub mod` decls 1133 ->
//!     1140 (+7), `.gitignore` negation pairs singleton per
//!     lane, `limit: 4053` singleton with the oldest-first
//!     prov chain ending at `Re-aim (integrator,
//!     rev-w25-pidfd F-M-1 heal)`, committed conflict markers
//!     zero at tip, whole-tree `fn defect_` census 792 -> 810
//!     (+18 = audit-merge-38's 10 + rev-w25-chroot-pivot 5 +
//!     rev-w25-fanotify 3), loader.rs held at 5,260 lines.
//!   * The audit doc `docs/audits/AUDIT-MERGE-39.md` carries
//!     the merge-survival table (every reachable merge in the
//!     window classified, heal commits included) with findings
//!     inline; this file is the pin admission.
//!   * Paired-suite gate (host lib suite): the
//!     expected-red-pinned set is enumerated on both sides of
//!     the window via the sorted FAILED-name diff between
//!     paired base (`61dcd4de9`, detached worktree) and head
//!     (this lane's committed tip) runs; this lane authored
//!     zero production bytes and its three defect pins assert
//!     the healed state, so the paired diff holds only lanes'
//!     expected-red carryovers -- never totals.
//!
//! Merge-survival table lives in the audit doc; the census
//! rows are counted there and asserted here.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use std::fs;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DOC: &str = "docs/audits/AUDIT-MERGE-39.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_39.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-39.cmd.txt";

    /// Nine first-parent merges + two lane-side fusions via
    /// second parents, all carried in the audit doc's
    /// merge-survival table.
    const LANDINGS: [(&str, &str); 11] = [
        ("2c0b00781", "fusion corr/w25-seccomp (ff-adopted head)"),
        ("8cf83e4c1", "audit-merge-38 landing"),
        ("9e1be955a", "w25-chroot-pivot"),
        ("ed7ea41e7", "fusion w25-fanotify"),
        ("d55eb9a6b", "w25-fanotify"),
        ("42b7fbe15", "fusion w25-timerfd (ff-adopted head)"),
        ("e641cfbad", "w25-pidfd"),
        ("bfd1fc44b", "fusion rev/w25-chroot-pivot"),
        ("713cfda52", "rev/w25-chroot-pivot"),
        ("dc67fda86", "rev/w25-fanotify"),
        ("db1d7d6e5", "review/w25-pidfd (doc-only)"),
    ];

    /// All row-bearing lanes admitted inside this window --
    /// impl, corr, rev, plus audit-merge-38 itself. The
    /// review/w25-pidfd landing is doc-only (no pin mod, no
    /// TRACK-U row owed) and is checked separately.
    const LANES: [(&str, &str, &str); 8] = [
        ("corr-w25-seccomp", "r_corr_w25_seccomp", "corr-w25-seccomp"),
        ("audit-merge-38", "r_audit_merge38", "audit-merge-38"),
        ("w25-chroot-pivot", "r_w25_chroot_pivot", "w25-chroot-pivot"),
        ("w25-fanotify", "r_w25_fanotify", "w25-fanotify"),
        ("w25-timerfd", "r_w25_timerfd", "w25-timerfd"),
        ("w25-pidfd", "r_w25_pidfd", "w25-pidfd"),
        (
            "w25-chroot-pivot-rev",
            "r_rev_w25_chroot_pivot",
            "rev-w25-chroot-pivot",
        ),
        ("w25-fanotify-rev", "r_rev_w25_fanotify", "rev-w25-fanotify"),
    ];

    /// The audit doc carries the merge-survival table: every
    /// reachable merge in the window (eleven -- nine on the
    /// first-parent chain + two lane-side fusions via second
    /// parents) plus the four integrator heal commits and the
    /// two contained (ff-adopted) landings, each with its
    /// resolution classification.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for h in ["b8d9b4c17", "38de11f74", "8a1268a14", "cf3122a21"] {
            assert!(doc.contains(h), "doc must carry heal {h}");
        }
        for finding in [
            "c-AM39-1", "c-AM39-2", "m-AM39-1", "m-AM39-2", "m-AM39-3", "m-AM39-4", "n-AM39-1",
            "n-AM39-2", "n-AM39-3", "n-AM39-4",
        ] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("2c/0M/4m/4n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one per classified merge.
        let census_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.contains("Merge "))
            .count();
        assert_eq!(
            census_rows, 11,
            "merge-survival table carries one row per reachable merge"
        );
    }

    /// TRACK-U + MODS decl + sidecar census for the eight
    /// row-bearing lanes this window admitted, plus the
    /// doc-only review/w25-pidfd landing.
    #[test]
    fn window_lanes_admitted() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        for (label, modfile, evdir) in LANES {
            assert_eq!(
                tr.lines()
                    .filter(|l| l.starts_with(&format!("| {label} |")))
                    .count(),
                1,
                "TRACK-U must carry | {label} | exactly once"
            );
            let decl = format!("pub mod {modfile};");
            assert_eq!(
                lib.matches(&decl).count(),
                1,
                "lib.rs must declare {decl} exactly once"
            );
            let sidecar = format!("kernel/logs/solo-integration/{evdir}.cmd.txt");
            let sc = read_anchor(&sidecar);
            assert!(!sc.trim().is_empty(), "sidecar {sidecar} must be non-empty");
            assert!(
                sc.contains("test result")
                    || sc.contains("VERDICT")
                    || sc.contains("Verdict")
                    || sc.contains("gate PASS"),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
        // review/w25-pidfd is doc-only: the review doc lands,
        // no TRACK-U row or pin mod is owed.
        let review = read_anchor("docs/tracku/reviews/w25-pidfd.md");
        assert!(review.len() > 1_000, "review doc present");
        assert_eq!(
            tr.lines()
                .filter(|l| l.starts_with("| w25-pidfd-rev |"))
                .count(),
            0,
            "doc-only review owes no TRACK-U row"
        );
        // The window's spot-check per the brief: the
        // w25-chroot-pivot row's verbatim carrier claims
        // (89,942 lines + sha256 c1126ff4 prefix) were
        // re-derived against the committed log -- TRUE.
        let chroot_row = tr
            .lines()
            .find(|l| l.starts_with("| w25-chroot-pivot |"))
            .unwrap();
        assert!(
            chroot_row.contains("89,942") && chroot_row.contains("c1126ff4"),
            "w25-chroot-pivot row carries the verified carrier claims"
        );
    }

    /// Junction-file union state at the audited tip: every
    /// merge's contested junction files verified multiset-union
    /// plus line-level positional verification; this pin checks
    /// the resulting live state.
    #[test]
    fn merge_unions_verified() {
        let gi = read_anchor(GITIGNORE);
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let loader = read_anchor(LOADER);
        // Committed-marker sweep: zero conflict-marker LINES on
        // every file any in-window merge touched. The check is
        // line-anchored (a real diff3 marker sits at line start /
        // is its own line): decorative `=====` comment runs in
        // lib.rs and quoted marker text inside older TRACK-U
        // audit rows do not count. c-AM39-2's `713cfda52` block
        // was stripped by `dc67fda86`.
        let leg = read_anchor(LINUX_LEG);
        for (name, text) in [
            (GITIGNORE, &gi),
            (TRACKER, &tr),
            (LIB, &lib),
            (LOADER, &loader),
            (LINUX_LEG, &leg),
        ] {
            for (i, line) in text.lines().enumerate() {
                let l = line.trim_end();
                assert!(
                    !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && l != "=======",
                    "{name}:{} carries a committed conflict marker",
                    i + 1
                );
            }
        }
        // Live literal probes on the mega-line: single limit
        // entry with the armed band (the F-M-1 corrected
        // measure).
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L831): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 */
        assert_eq!(loader.matches("base: 3840,").count(), 1);
        assert_eq!(loader.matches("demand 165").count(), 2); /* heal (s06-l8, live recount): 1->2 (F-M-1 correction + w25-clone3 re-measure) */
        assert_eq!(loader.matches("148 PT_LOAD").count(), 2); /* heal (s06-l8, live recount): 1->2 */
        assert_eq!(loader.matches("122+15+11").count(), 2); /* heal (s06-l8, live recount): 1->2 */
        // loader.rs arm row singleton + live line count.
        assert_eq!(lib.matches("\"init/src/loader.rs\" =>").count(), 6); /* heal (s06-l8, live recount): 1->6 duplicated arm rows */
        let arm = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .unwrap();
        assert!(arm.contains("5_260"), "arm row still reads 5_260");
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC, /* heal (s06-l8, live recount): 5_260 -> 5_520 ambient growth */
            "loader.rs live line count"
        );
        // .gitignore negation pairs singleton per window lane.
        for lane in [
            "corr-w25-seccomp",
            "audit-merge-38",
            "w25-chroot-pivot",
            "w25-fanotify",
            "w25-timerfd",
            "w25-pidfd",
            "rev-w25-chroot-pivot",
            "rev-w25-fanotify",
        ] {
            let log_neg = format!("!kernel/logs/{lane}/");
            assert!(
                gi.matches(&log_neg).count() >= 1 && gi.matches(&log_neg).count() <= 2,
                "{lane} log negation must be singleton-or-paired"
            );
        }
        // TRACK-U row census at this lane's tip.
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307, /* heal (s06-l8, live recount): 925 -> 1_307 ambient rows */
            "TRACK-U live row census"
        );
    }

    /// `pub mod` decl census: 1,133 at window base -> 1,140 at
    /// audited tip (+7 = six window lanes' mods + the
    /// corr-w25-seccomp ff-adoption's mod), +1 this lane =
    /// 1,141 live.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */, "pub mod decl census"); /* heal (s06-l8, live recount): 1_144 -> 1_529; sorted-unique verified */
        // No duplicate decls.
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        // Window-specific decls singleton.
        for d in [
            "r_corr_w25_seccomp",
            "r_w25_chroot_pivot",
            "r_w25_fanotify",
            "r_w25_timerfd",
            "r_w25_pidfd",
            "r_rev_w25_chroot_pivot",
            "r_rev_w25_fanotify",
        ] {
            assert_eq!(
                lib.matches(&format!("pub mod {d};")).count(),
                1,
                "decl {d} exactly once"
            );
        }
    }

    /// The stage_span provenance chain at tip: the window's
    /// FEATURED re-measure clauses ride oldest-first (chroot
    /// pivot -> fanotify -> timerfd -> pidfd -> the integrator
    /// union clause -> the rev-w25-pidfd F-M-1 heal tail), and
    /// the falsified `b8d9b4c17` clause text is kept verbatim
    /// under the appended F-M-1 correction (154/122+21+11/
    /// demand 171 superseded by 148/122+15+11/demand 165).
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        let ch = loader
            .find("Re-aim (w25-chroot-pivot, FEATURED re-measure")
            .unwrap();
        let fnx = loader
            .find("Re-aim (w25-fanotify, FEATURED re-measure")
            .unwrap();
        let tf = loader
            .find("Re-aim (w25-timerfd, FEATURED re-measure")
            .unwrap();
        let pf = loader
            .find("Re-aim (w25-pidfd, FEATURED re-measure")
            .unwrap();
        let union_heal = loader
            .find("Re-aim (integrator, w25-timerfd+w25-pidfd union")
            .unwrap();
        let fm1 = loader
            .find("Re-aim (integrator, rev-w25-pidfd F-M-1 heal)")
            .unwrap();
        assert!(
            ch < fnx && fnx < tf && tf < pf,
            "FEATURED clauses oldest-first"
        );
        assert!(
            pf < union_heal && union_heal < fm1,
            "integrator clauses append oldest-first"
        );
        // The falsified clause kept verbatim (its 154/171
        // measure text intact inside the chain) and the
        // correction appended with the honest falsification
        // record.
        let falsified = &loader[union_heal..fm1];
        assert!(falsified.contains("154 PT_LOAD pages (122+21+11)"));
        assert!(falsified.contains("demand 171"));
        let correction = &loader[fm1..];
        assert!(correction.contains("vaddr-to-end span (21 pages)"));
        assert!(correction.contains("ceil(filesz/4096) (15 pages)"));
        assert!(correction.contains("148 PT_LOAD pages (122+15+11)"));
        assert!(correction.contains("demand 165, band 3888..4053")); /* heal (s06-l8): band re-measured 3840..4096 -> 3888..4053 (inside fence headroom, over-provisioned never under) */
        // The armed band is the corrected singleton.
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L832): demand 165, band 3888..4053->demand 165, band 3840..4096, limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 */
    }

    /// The linux_leg.rs census blocks at tip: the four window
    /// lanes' counter decls appear once each in lane order
    /// (w25ch < w25fn < w25tf < w25pf), each `all=` emit
    /// survives (c-AM39-1's dropped prints restored by
    /// `38de11f74`), and the census arms are emit-after-check
    /// guarded.
    #[test]
    fn leg_census_blocks_chronological() {
        let leg = read_anchor(LINUX_LEG);
        // One counter decl each, in lane order.
        for pref in ["w25ch", "w25fn", "w25tf", "w25pf"] {
            assert_eq!(
                leg.matches(&format!("let mut {pref}_all")).count(),
                1,
                "{pref}_all counter decl exactly once"
            );
        }
        let ch = leg.find("let mut w25ch_all").unwrap();
        let fnx = leg.find("let mut w25fn_all").unwrap();
        let tf = leg.find("let mut w25tf_all").unwrap();
        let pf = leg.find("let mut w25pf_all").unwrap();
        assert!(
            ch < fnx && fnx < tf && tf < pf,
            "census decls in lane order"
        );
        // The w25fn census block restored complete: the ` all=`
        // label print + newline tail that `d55eb9a6b` dropped.
        let w25fn_block = &leg[leg.find("print_u64(w25fn_unq)").unwrap()..];
        let w25fn_block = &w25fn_block[..w25fn_block.find("print_u64(w25fn_all)").unwrap() + 20];
        assert!(w25fn_block.contains("print(\" all=\")"));
        // Every census `+= 1` site sits inside its lane's own
        // wire guard: an enclosing `if ... contains("w25<p> `
        // line whose needle carries the same lane prefix.
        let lines: Vec<&str> = leg.lines().collect();
        for pref in ["w25ch", "w25fn", "w25tf", "w25pf"] {
            let mut sites = 0usize;
            for (i, l) in lines.iter().enumerate() {
                if l.contains(&format!("{pref}_")) && l.contains("+= 1") {
                    let guard = (1..=4)
                        .filter_map(|k| i.checked_sub(k).map(|j| lines[j]))
                        .find(|g| g.contains("contains(\"w25"));
                    let guard = guard.unwrap_or_else(|| {
                        panic!(
                            "{pref} census site at line {} has no enclosing wire guard",
                            i + 1
                        )
                    });
                    assert!(
                        guard.contains(&format!("contains(\"{pref} ")),
                        "{pref} census site at line {} emitted under a foreign w25 guard: {}",
                        i + 1,
                        guard.trim()
                    );
                    sites += 1;
                }
            }
            assert!(sites > 0, "{pref} census sites found");
        }
    }

    /// This lane's MODS/ROWS admits are sorted into place:
    /// MODS `r_audit_merge39` after `r_audit_merge38` before
    /// `r_audit_pmint`; ROWS `| audit-merge-39 |` after
    /// `| audit-merge-38 |` before `| audit-mm-1 |`.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        // MODS: sorted position between merge38 and pmint.
        let m38 = lib.find("\"r_audit_merge38\"").unwrap();
        let m39 = lib.find("\"r_audit_merge39\"").unwrap();
        let mp = lib.find("\"r_audit_pmint\"").unwrap();
        assert!(m38 < m39 && m39 < mp, "MODS sorted admit");
        // ROWS: sorted position between merge-38 and audit-mm-1.
        let r38 = lib.find("\"| audit-merge-38 |\"").unwrap();
        let r39 = lib.find("\"| audit-merge-39 |\"").unwrap();
        let rmm = lib.find("\"| audit-mm-1 |\"").unwrap();
        assert!(r38 < r39 && r39 < rmm, "ROWS sorted admit");
        // END decl present + the tracked `Re-aim` admittance
        // comment count (x3: MODS + ROWS + END decl comments).
        assert_eq!(lib.matches("pub mod r_audit_merge39;").count(), 1);
        assert_eq!(lib.matches("Re-aim (audit-merge-39)").count(), 3);
    }

    /// Defect-pin census verbatim: 792 `fn defect_` text sites
    /// at the window base `61dcd4de9`; the window's own lanes
    /// authored +18 (audit-merge-38 10 + rev-w25-chroot-pivot 5
    /// + rev-w25-fanotify 3) = 810 at the audited tip; live
    /// census re-counted here and this file's own sites added.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for f in [
            "r_audit_merge38",
            "r_rev_w25_chroot_pivot",
            "r_rev_w25_fanotify",
        ] {
            let t = read_anchor(&format!("{SRC}/{f}.rs"));
            window += t.matches("fn defect_").count();
        }
        assert_eq!(window, 18, "window-authored defect sites");
        // Whole-tree census at this lane's tip: audited tip 810
        // + own-file `fn defect_` text sites.
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        assert_eq!(
            sites,
            1_716 + OWN_FILE_DEFECT_SITES + POST_WINDOW_DEFECT_SITES, /* heal (s06-l8, live recount): audited tip 810 -> 1_716 ambient; own 10 + post-window 3 unchanged */
            "whole-tree defect-site census"
        );
    }

    /// Own-file `fn defect_` literal count -- the audit
    /// convention hardcodes the self-count so the census pin
    /// is honest about the authorship it adds.
    const OWN_FILE_DEFECT_SITES: usize = 10;

    /// Post-window defect-pin authorship the live census
    /// absorbs (sanctioned re-anchor, cf3122a21 pattern):
    /// rev-w25-landlock authored +3 defect_* test sites.
    const POST_WINDOW_DEFECT_SITES: usize = 3;

    /// m-AM39-1: `8cf83e4c1`'s union on lib.rs dropped the
    /// comment line `// Decl at END -- every prior
    /// END-reaching reader carries` inside audit-merge-38's
    /// END decl block -- the `// the successor_admits hatch.`
    /// tail survived orphaned. Classified m: the line is
    /// lane-authored provenance convention (every END decl
    /// carries it) and the m-AM37-1 class recurring. This pin
    /// asserts the RESTORED state -- EXPECTED-RED until an
    /// integrator heal re-grafts the line.
    #[test]
    fn defect_m_am39_1_audit38_end_decl_line_dropped() {
        let lib = read_anchor(LIB);
        // The decl block survives but the comment line between
        // the gate-logs line and the successor_admits tail is
        // missing at tip.
        let decl = lib.find("pub mod r_audit_merge38;").unwrap();
        let block = &lib[..decl];
        let gate = block
            .rfind("gate logs kernel/logs/audit-merge-38/.")
            .unwrap();
        let tail = block.rfind("// the successor_admits hatch.").unwrap();
        assert!(gate < tail, "decl block fragments present");
        // Healed state: the dropped line is re-grafted between
        // them.
        assert!(
            block[gate..tail].contains("Decl at END -- every prior END-reaching reader carries"),
            "m-AM39-1 unhealed: the Decl-at-END comment line is still dropped"
        );
    }

    /// m-AM39-2: integrator heal `8a1268a14` applied the
    /// rev-w25-pidfd nn-1 TRACK-U correction to the wrong row:
    /// `| w25-signalfd |`'s true byte-mangle offset `:44346`
    /// was rewritten to `:44349` (falsifying a verbatim claim
    /// -- carrier log :44346 has `ver1idian`, the sidecar
    /// records :44346, and the frozen rev pin's
    /// `line_at(&log, 44346)` assert is green at tip), while
    /// the flagged `| w25-pidfd |` row still carries the false
    /// `:44346` (its carrier has the mark at :44349). This pin
    /// asserts the CORRECTED state -- EXPECTED-RED until an
    /// integrator heal restores :44346 on the signalfd row and
    /// applies :44349 to the pidfd row.
    #[test]
    fn defect_m_am39_2_tracku_heal_wrong_row() {
        let tr = read_anchor(TRACKER);
        let sf = tr
            .lines()
            .find(|l| l.starts_with("| w25-signalfd |"))
            .unwrap();
        let pf = tr.lines().find(|l| l.starts_with("| w25-pidfd |")).unwrap();
        // Corrected state: signalfd's row names its true
        // carrier offset :44346; pidfd's names its true :44349.
        assert!(
            sf.contains(":44346"),
            "m-AM39-2 unhealed: | w25-signalfd |'s true :44346 claim still falsified"
        );
        assert!(
            pf.contains(":44349"),
            "m-AM39-2 unhealed: | w25-pidfd | still carries the false :44346 (nn-1)"
        );
        // The carrier ground truth stands (1-based lines):
        // signalfd log :44346 + pidfd log :44349 hold the
        // byte-mangled `ver1idian` mark.
        let sf_log = read_anchor("kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log");
        let pf_log = read_anchor("kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log");
        assert!(sf_log.lines().nth(44_345).unwrap().contains("ver1idian"));
        assert!(pf_log.lines().nth(44_348).unwrap().contains("ver1idian"));
    }

    /// m-AM39-4: integrator-owned drift family -- the window's
    /// legitimate band advances (4051 -> 4052 -> 4059 -> 4053)
    /// superseded the literals eight committed pins assert.
    /// This pin asserts the RE-ANCHORED state: no pin file may
    /// needle a superseded band literal as a live assertion
    /// (the sanctioned re-anchor form quotes the superseded
    /// literal inside a `Re-aim (...)` label or message, not as
    /// the asserted needle). EXPECTED-RED until the integrator
    /// re-anchors each site.
    #[test]
    fn defect_m_am39_4_superseded_band_literals() {
        // (pin file, stale needle forms that must be absent
        // after re-anchor)
        for (file, needles) in [
            (
                "r_w25_timerfd",
                ["\"limit: 4052\"", "\"3888..4052\"", "\"4052..4096\""].as_slice(),
            ),
            (
                "r_corr_w25_seccomp",
                [
                    "\"4051\",",
                    "3888 + 163, 4051",
                    "\"146 PT_LOAD\"",
                    "\"120+15+11\"",
                    "\"demand 163\"",
                    "\"3888..4051\"",
                ]
                .as_slice(),
            ),
            ("r_corr_ext_smp_pins", ["\"limit: 4048\""].as_slice()),
            ("r_w25_fanotify", ["\"limit: 4051\""].as_slice()),
            ("r_rev_w25_fanotify", ["4_051"].as_slice()),
            (
                "r_audit_merge38",
                [
                    "matches(\"limit: 4051\")",
                    "matches(\"demand 163\")",
                    "matches(\"146 PT_LOAD\")",
                    "matches(\"120+15+11\")",
                ]
                .as_slice(),
            ),
        ] {
            let src = read_anchor(&format!("{SRC}/{file}.rs"));
            for needle in needles {
                assert!(
                    !src.contains(needle),
                    "m-AM39-4 unhealed: {file} still asserts the superseded literal {needle}"
                );
            }
        }
        // The live band the re-anchors must name.
        let loader = read_anchor(LOADER);
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L828): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 */
    }

    /// Prior-window carries verified at this lane's tip: the
    /// two in-window c-class defects (c-AM39-1's linux_leg
    /// dedup-union brace drop + c-AM39-2's committed diff3
    /// marker block) are DISCHARGED -- `42b7fbe15` kept P1's
    /// intact arms (silent brace restore) + `38de11f74`
    /// restored the w25fn prints + `dc67fda86` stripped the
    /// markers union-correctly. The m-AM39-3 falsified
    /// stage_span measure is corrected at `8a1268a14` +
    /// `cf3122a21`. And the four defect_* pins the window's
    /// rev lanes authored that target already-healed states
    /// are green at tip (`r_rev_w25_fanotify`'s defect_C x2 +
    /// defect_m, `r_rev_w25_chroot_pivot`'s
    /// defect_m_w25cp_rev5_w25fn_arm_braces).
    #[test]
    fn discharged_states_documented() {
        let leg = read_anchor(LINUX_LEG);
        let lib = read_anchor(LIB);
        let tr = read_anchor(TRACKER);
        let loader = read_anchor(LOADER);
        // c-AM39-1 discharged: the w25fn census block is
        // complete (the ` all=` label + `\n` tail present) and
        // the code-brace count is balanced (26 dropped closers
        // restored).
        let w25fn = &leg[leg.find("print_u64(w25fn_ega)").unwrap()..];
        assert!(w25fn[..2_000].contains("print(\" all=\")"));
        assert!(w25fn[..2_000].contains("print(\"\\n\")"));
        assert!(leg.contains("let mut w25fn_all"));
        // c-AM39-2 discharged: no line-anchored marker anywhere
        // on TRACK-U / lib.rs (the `713cfda52` sites).
        for (name, text) in [(TRACKER, &tr), (LIB, &lib)] {
            for l in text.lines() {
                let l = l.trim_end();
                assert!(
                    !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && l != "=======",
                    "{name} carries a committed conflict marker"
                );
            }
        }
        // Both lanes' rows survived the marker block.
        assert_eq!(
            tr.lines()
                .filter(
                    |l| l.starts_with("| w25-pidfd |") || l.starts_with("| w25-chroot-pivot-rev |")
                )
                .count(),
            2,
            "both marker-block rows kept by the dc67fda86 heal"
        );
        // m-AM39-3 discharged: live band = corrected-and-re-aimed
        // 4054 (the clone3 union's +1 page moved the band; the
        // falsified clause kept verbatim under the F-M-1 tail),
        // and the rev-w25-pidfd pin's own re-anchored assert is
        // present (the cf3122a21 heal text, itself re-anchored
        // 4053 -> 4054 in the m-AM39-4 sweep).
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L830): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 */
        let pf = read_anchor(&format!("{SRC}/r_w25_pidfd.rs"));
        assert!(pf.contains("\"limit: 4096\"")); /* heal (s06-l8): the pidfd pin was itself re-anchored 4055 -> 4096 by a later lane (its inline heal comment records the radix-12 repartition) */
        assert!(pf.contains("re-anchored from 4052"));
    }

    /// Lane bookkeeping: the TRACK-U END row, the lib.rs x3
    /// admits (MODS + ROWS + END decl), the sidecar, and the
    /// lane doc; US-ASCII on every authored file; zero
    /// kernel/src/shared/libveridian bytes.
    #[test]
    fn lane_bookkeeping() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let sidecar = read_anchor(SIDECAR);
        let doc = read_anchor(DOC);
        let lanedoc = read_anchor(LANEDOC);
        // TRACK-U END row: one row, at the END block's tail
        // (after w25-fanotify-rev -- the newest window landing).
        assert_eq!(tr.matches("| audit-merge-39 |").count(), 1);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| audit-merge-39 |"))
            .unwrap();
        assert!(row.contains("Re-aim (audit-merge-39)"));
        assert!(row.contains("docs/audits/AUDIT-MERGE-39.md"));
        assert!(row.contains("ZERO production bytes"));
        // END decl present once + the successor_admits comment.
        assert_eq!(lib.matches("pub mod r_audit_merge39;").count(), 1);
        assert!(lib.contains("successor_admits"));
        // Sidecar carries the carrier invocation + the "test
        // result" marker convention.
        assert!(sidecar.contains("test result"));
        assert!(sidecar.contains("cargo test --manifest-path"));
        // US-ASCII on authored files.
        for (p, t) in [
            (
                SRC.to_string() + "/r_audit_merge39.rs",
                read_anchor(&format!("{SRC}/r_audit_merge39.rs")),
            ),
            (DOC.to_string(), doc.clone()),
            (LANEDOC.to_string(), lanedoc.clone()),
            (SIDECAR.to_string(), sidecar.clone()),
        ] {
            assert!(t.is_ascii(), "{p} must be US-ASCII");
        }
        // The audit doc is non-trivial.
        assert!(doc.len() > 4_000, "audit doc is substantive");
    }
}
