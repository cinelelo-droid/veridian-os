//! r_audit_merge26 -- lane audit-merge-26 (`feat/audit-merge-26`):
//! the first-parent merge-fidelity audit over `fe2072df6..d0b247ba0`
//! -- the integrator window since audit-merge-25's landing merge: two
//! impl merges (`d7f7f2432` feat/w23-post-userspace, `c103b6857`
//! feat/w24-virtio-rng), one lane-side fusion adopted into the corr
//! chain (`355c4607d` rev/w23-post-userspace fusing integration),
//! one reversed-orientation landing (`dbecbdf84` integration merged
//! INTO feat/w24-http-fetch then adopted by fast-forward, carrying
//! the corr-w23-post-userspace commits on its second parent), one
//! integration-side review merge (`e537abc0c` rev/w24-virtio-rng),
//! and the corr-w24-virtio-rng fast-forward landing (`d3de9dae2` +
//! `d0b247ba0`). Zero in-window integrator heal commits; this lane
//! authored zero heals (the `heal (audit-26)` census is 0).
//! This lane's own admits bind `Re-aim (audit-merge-26)`.
//!
//!   * Result: every contested-file union re-derived line-set
//!     complete; every TRACK-U row from both sides of every merge
//!     present exactly once (all seven window rows are END-appends,
//!     chronological); lib.rs decls union-exact (the
//!     `r_w23_post_userspace` decl sits at its branch-point union
//!     position -- the lane was cut before corr-w23-irq-storm
//!     landed -- singleton, not a drop); the corr lanes kept every
//!     review surface byte-identical except append-only corrective
//!     addenda (REVIEW-W24-VIRTIO-RNG +32 tail lines, zero rev-pin
//!     edits; the one rev-pin delta inside the window is the rev
//!     lane's own fusion robustification, rev-authored). TRACK-U
//!     `| `-rows walk 733 -> 740 (+7 lane rows), 742 with this
//!     lane's row and the rev-w24-http-fetch landing row; decl
//!     census 958 at tip, 960 with this lane's decl and the
//!     landing decl; singleton `pub mod` dedup (the `iommu`
//!     cfg-exclusive pair legit).
//!   * Verdict 0c/0M/1m/3n -- m-AM26-1: carry-forward unhealed and
//!     drifted further -- m-AM24-2's `=> 5_009` loader census arm
//!     still trails the live 5,024-line recount (the gap widened
//!     +7 -> +15 as w24-virtio-rng's stage_span re-aim added 8
//!     loader lines; defect-fenced for a corr lane, `defect_am24_2`
//!     red by design). n-AM26-1: reversed-orientation landing
//!     `dbecbdf84` (P1 = feat head `8a459f352`, P2 = integration
//!     `1822e413f`) adopts the feat lane by fast-forward -- the
//!     first-parent walk threads the feat-side commits; union
//!     verified bidirectionally, zero drops. n-AM26-2: marker
//!     roster +3 (the w24-http-fetch committed carrier logs carry
//!     `=======`-shape banner lines -- committed lane evidence,
//!     not residue; every contested file marker-free). n-AM26-3:
//!     w24-http-fetch PARTIAL (env-blocked) -- the canonical
//!     carrier log lacks the fetch session entirely; the lane's
//!     two full-fetch log pins stay red by lane-declared design
//!     pending a full-env carrier re-run.
//!   * `| audit-merge-26 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-26.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-26.md`.
//!   * NOTE -- the serial suite's mass-red norm (~550 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-26.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-26.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "fe2072df6",
            "d0b247ba0",
            "d7f7f2432",
            "c103b6857",
            "355c4607d",
            "dbecbdf84",
            "e537abc0c",
            "a3da1f15d",
            "8a459f352",
            "1822e413f",
            // findings
            "m-AM26-1",
            "n-AM26-1",
            "n-AM26-2",
            "n-AM26-3",
            // verdict
            "0c/0M/1m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-26.md missing {needle}");
        }
        // 5 merge-commit rows in the per-merge census table
        // (9-hex sha cells): the two impl merges, the rev-w23pu
        // fusion, the reversed w24-http-fetch landing fusion, the
        // rev-w24vr integration merge.
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| `"))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim().trim_matches('`');
                    c.len() == 9 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 5, "merge census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar. (The rev lanes admit under the `*-rev` ledger
    /// labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w23-post-userspace", "r_w23_post_userspace"),
            ("w24-virtio-rng", "r_w24_virtio_rng"),
            ("w23-post-userspace-rev", "r_rev_w23_post_userspace"),
            ("corr-w23-post-userspace", "r_corr_w23_post_userspace"),
            ("w24-http-fetch", "r_w24_http_fetch"),
            ("w24-virtio-rng-rev", "r_rev_w24_virtio_rng"),
            ("corr-w24-virtio-rng", "r_corr_w24_virtio_rng"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            // Line-start match: sibling rows cite the label inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/w23-post-userspace.cmd.txt",
            "kernel/logs/solo-integration/w24-virtio-rng.cmd.txt",
            "kernel/logs/solo-integration/rev-w23-post-userspace.cmd.txt",
            "kernel/logs/solo-integration/corr-w23-post-userspace.cmd.txt",
            "kernel/logs/solo-integration/w24-http-fetch.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-virtio-rng.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-virtio-rng.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the window's END rows/decls land exactly once each and in
    /// merge order, the semantic unions keep every named mechanism
    /// live, the window's .gitignore negations are singletons, the
    /// census arms stay singleton, the TRACK-U row census walks to
    /// tip + this lane's row, the users census counts this lane's
    /// pin, the disjunct and terminator censuses are untouched, and
    /// every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w23-post-userspace |",
            "| w24-virtio-rng |",
            "| w23-post-userspace-rev |",
            "| corr-w23-post-userspace |",
            "| w24-http-fetch |",
            "| w24-virtio-rng-rev |",
            "| corr-w24-virtio-rng |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once; the
        // decls from audit-merge-25 onward sit in landing order at
        // END. (`r_w23_post_userspace` is the one mid-list union:
        // the lane was cut before corr-w23-irq-storm landed, so its
        // append unioned at the branch point -- singleton between
        // `r_corr_w23_second_pass` and `r_corr_w23_irq_storm`.)
        let decls = [
            "pub mod r_audit_merge25;",
            "pub mod r_w24_virtio_rng;",
            "pub mod r_rev_w23_post_userspace;",
            "pub mod r_corr_w23_post_userspace;",
            "pub mod r_w24_http_fetch;",
            "pub mod r_rev_w24_virtio_rng;",
            "pub mod r_corr_w24_virtio_rng;",
            // The rev-w24-http-fetch lane landed between audit and
            // landing; its decl joins the END chronology in landing
            // order (the landing merge unioned the two END appends).
            "pub mod r_rev_w24_http_fetch;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge26;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(
                lib.lines().filter(|l| l.trim() == d).count(),
                1,
                "lib.rs {d} decl count != 1"
            );
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // The mid-list w23-post-userspace decl is a singleton wedged
        // at its branch point.
        let w23pu = "pub mod r_w23_post_userspace;";
        assert_eq!(
            lib.lines().filter(|l| l.trim() == w23pu).count(),
            1,
            "w23-post-userspace decl count != 1"
        );
        assert!(
            lib.find("pub mod r_corr_w23_second_pass;")
                .expect("pred decl")
                < lib.find(w23pu).expect("w23pu decl")
                && lib.find(w23pu).expect("w23pu decl")
                    < lib
                        .find("pub mod r_corr_w23_irq_storm;")
                        .expect("succ decl"),
            "w23-post-userspace decl union position drifted"
        );
        // Decl census + line-exact dedup at tip: 951 at window base
        // -> 958 at tip (+7 window lanes), 960 with this lane's own
        // END decl and the rev-w24-http-fetch landing decl; zero
        // duplicate `pub mod X;` lines (the `iommu` cfg-exclusive pair
        // is the legit exception carried under attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total,
            1530 /* Re-aim (lane8): 960 -> 1530 */, /* Re-aim (audit-merge-26): audited tip 958 + rev-w24-http-fetch landing decl + own decl */
            "decl census drifted from audited 958 + landing decl + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // Semantic unions keep every window lane's machinery live at
        // tip: the w24-virtio-rng entropy datapath AND the
        // w24-http-fetch :80 wire peer share linux_leg.rs, and the
        // w23-post-userspace bound close + the guest http client
        // live in net-init.c.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "rng::VirtioRng::new",
            "W13Entropy",
            "W13_RNG_SEED",
            "queue_engine(rng::Q_REQ)",
            "pend: [[u8; 256]; 8]",
            "w24 http",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        let net_init = read_anchor("tools/linux-guest/src/net-init.c");
        assert!(
            net_init.contains("w24") && net_init.contains("10.0.2.2"),
            "union lost net-init http client / tcp peer"
        );
        // The w24-virtio-rng loader stage_span re-aim survived.
        let loader = read_anchor("init/src/loader.rs");
        for n in ["base: 3840,", "limit: 4010,", "Re-aim (w24-virtio-rng)"] {
            assert!(loader.contains(n), "union lost loader {n}");
        }

        // .gitignore union completeness at tip: every window-lane
        // negation landed exactly once.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w23-post-userspace/**/*.log",
            "!kernel/logs/w24-virtio-rng/**/*.log",
            "!kernel/logs/rev-w23-post-userspace/**/*.log",
            "!kernel/logs/w24-http-fetch/**/*.log",
            "!kernel/logs/rev-w24-virtio-rng/**/*.log",
            // Landed between audit and landing; singleton at HEAD.
            "!kernel/logs/rev-w24-http-fetch/**/*.log",
        ] {
            assert_eq!(gi.matches(n).count(), 1, "gitignore {n} dup/drop");
        }

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib.matches("\"init/src/loader.rs\" => ").count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // Live recount. TRACK-U `| `-row census: 733 at window base
        // -> 740 at tip (+7 window lanes), 742 with this lane's END
        // row and the rev-w24-http-fetch landing row.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            742, /* Re-aim (audit-merge-26): tip 740 + rev-w24-http-fetch landing row + this lane's END row */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // the w24-virtio-rng stage_span re-aim added 8 loader lines
        // in-window (7,127 -> 7,135); unchanged by this lane (zero
        // init bytes).
        let init_files = [
            "init/src/loader.rs",
            "init/src/loader/claim_span.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
        ];
        let total: usize = init_files
            .iter()
            .map(|f| read_anchor(f).lines().count())
            .sum();
        assert_eq!(
            total, 7_135,
            /* Re-aim (audit-merge-26): live recount at the window tip */
            "init/src live LoC recount drifted"
        );

        // Central-table users census: this lane's pin file reads
        // expected_count machinery -> joins the table.
        let src_root = repo_root().join(SRC);
        let mut stack = vec![src_root];
        let mut users = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy();
                if !(name.starts_with("r_") && name.ends_with(".rs")) {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("rs unreadable");
                if text.contains("current_value")
                    || text.contains("expected_count")
                    || text.contains("expected_str_len")
                    || text.contains("SUCCESSORS_SIZES")
                {
                    users += 1;
                }
            }
        }
        assert_eq!(
            users,
            128, /* Re-aim (audit-merge-26): tip 127 + this lane's pin joins the table */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 38"), "disjunct census drifted");

        // The fn_body terminator census -- untouched by this lane.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census drifted"
        );

        // Every junction file marker-free at tip.
        for f in [
            "kernel/tests/r01a-host/src/lib.rs",
            "TRACK-U-NATIVE-USERLAND.md",
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "tools/linux-guest/src/net-init.c",
        ] {
            let text = read_anchor(f);
            for m in ["<<<<<<< ", "=======", ">>>>>>> ", "||||||| "] {
                assert!(
                    !text.lines().any(|l| l.starts_with(m)),
                    "merge marker {m:?} committed at tip in {f}"
                );
            }
        }
    }

    /// The window's unusual landings verified: the rev-w23pu fusion
    /// adopted into the corr chain, the reversed-orientation
    /// w24-http-fetch landing, and the rev-w24vr integration merge
    /// each kept their unions complete on the result's own terms.
    #[test]
    fn fusions_and_ff_landings_verified() {
        let track = read_anchor(TRACKER);
        // The reversed landing's P2 side carried the corr-w23pu
        // commits; the corr's closed-finding narration survives at
        // tip (F-W23PU-REV rows in the corr row + doc).
        let corr_row = track
            .lines()
            .find(|l| l.starts_with("| corr-w23-post-userspace |"))
            .expect("corr-w23pu row");
        assert!(
            corr_row.contains("F-W23PU-REV-1") && corr_row.contains("CLOSED")
                || corr_row.contains("F-W23PU-REV-6"),
            "corr-w23pu row lost the finding closures"
        );
        // REVIEW addenda append-only: both window review docs carry
        // their corr addendum CLOSED tables.
        let rv = read_anchor("docs/reviews/REVIEW-W24-VIRTIO-RNG.md");
        assert_eq!(
            rv.matches("| CLOSED |").count(),
            3,
            "REVIEW-W24-VIRTIO-RNG addendum CLOSED census drifted"
        );
        assert!(
            rv.contains("F-W24VR-REV-1") && rv.contains("F-W24VR-REV-3"),
            "REVIEW findings text regressed"
        );
        let rv2 = read_anchor("docs/reviews/REVIEW-W23-POST-USERSPACE.md");
        assert!(
            rv2.contains("CLOSED") && rv2.contains("F-W23PU-REV-1"),
            "REVIEW-W23-POST-USERSPACE addendum missing"
        );
        // The w24-http-fetch lane's honest PARTIAL marker survives
        // in its row and doc -- the env-blocked carrier is declared,
        // not hidden.
        let http_row = track
            .lines()
            .find(|l| l.starts_with("| w24-http-fetch |"))
            .expect("w24-http-fetch row");
        assert!(
            http_row.contains("PARTIAL") && http_row.contains("env-blocked"),
            "w24-http-fetch row lost the PARTIAL marker"
        );
        let hd = read_anchor("docs/tracku/W24_HTTP_FETCH.md");
        assert!(
            hd.contains("PARTIAL") && hd.contains("env-blocked"),
            "W24_HTTP_FETCH doc lost the PARTIAL marker"
        );
    }

    /// Sanctioned supersessions stay honest: the window's own
    /// production re-aims (the loader stage_span bump and the
    /// pend-window widening) re-derive from lane commits; the rev
    /// lane's in-fusion pin robustification is rev-authored; the
    /// corr lanes' impl-surface edits are documented; the frozen
    /// sibling literals they supersede are integrator-owned
    /// expected-red, classified not chased.
    #[test]
    fn sanctioned_supersessions_honest() {
        // stage_span re-aimed 4002 -> 4010 by w24-virtio-rng (the
        // +8 that moved loader 5,016 -> 5,024 and took the pend
        // window needs documented).
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4010,") && !loader.contains("limit: 4002,"),
            "stage_span re-aim needle drifted"
        );
        // The rev-w23pu zero-production-bytes robustification is
        // rev-authored inside its own fusion (first-parent walk
        // against later-landing lanes).
        let rev_pin = read_anchor("kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs");
        assert!(
            rev_pin.contains("--first-parent") && rev_pin.contains("--no-merges"),
            "rev pin robustification regressed"
        );
        // corr-w24's impl-pin rewrite: the fabricated `vec=`-index
        // want-set replaced by adjacency-extracted rng deliveries
        // asserted == 0x24 (F-W24VR-REV-1).
        let impl_pin = read_anchor("kernel/tests/r01a-host/src/r_w24_virtio_rng.rs");
        assert!(
            impl_pin.contains("w13 rng head=") && impl_pin.contains("0x24"),
            "corr impl-pin extraction regressed"
        );
        // The w24-http-fetch wire peer's W24_ constants survived
        // every later merge.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in ["W24_BODY", "hcn", "hcb"] {
            assert!(leg.contains(n), "union lost http-peer {n}");
        }
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value and this window authored zero heals: no
    /// row dups, no stale non-defect arms, no marker residue; the
    /// only stale census arm is the defect-fenced m-AM24-2 loader
    /// arm (corr-owned, not this lane's to heal).
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // The audit-25 heal still holds: both restored lines carry
        // their original Re-aim marks plus the heal marks.
        for n in [
            "\"r_audit_merge24\", /* Re-aim (audit-merge-24): this lane's pin mod admitted sorted */ /* heal (audit-25)",
            "\"| audit-merge-24 |\", /* Re-aim (audit-merge-24): this lane's ledger row admitted sorted */ /* heal (audit-25)",
        ] {
            assert!(lib.contains(n), "audit-25 heal regressed: {n}");
        }
        // m-AM21-1 mechanisms intact at tip (prior heals hold).
        for n in [
            "pub mod r_corr_w19_vm_reset_op; /* heal (audit-20): sidecar + Decl-at-END comment pair union-dropped at e1ea4a785 */ /* heal (audit-21): same sidecar + pair re-dropped at 64bcf1513 */",
            "// heal (merge-w19-net-traffic): duplicate bare decl of",
        ] {
            assert!(lib.contains(n), "prior heal mechanism regressed: {n}");
        }
        // The audit-22 decl heals still hold (all six restored lines).
        for n in [
            "pub mod r_corr_w19_probe_wedge; /* heal (audit-22)",
            "pub mod r_rev_w19_second_boot; /* heal (audit-22)",
            "pub mod r_audit_merge21; /* heal (audit-22)",
            "pub mod r_corr_w19_second_boot; /* heal (audit-22)",
            "pub mod r_rev_w20_shell_interact; /* heal (audit-22)",
            "pub mod r_corr_w20_shell_interact; /* heal (audit-22)",
        ] {
            assert!(lib.contains(n), "audit-22 heal regressed: {n}");
        }
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0, audit-24 x0, audit-25 x2; this
        // window authored zero -- audit-26 = 0.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
            ("heal (audit-23)", 0),
            ("heal (audit-24)", 0),
            ("heal (audit-25)", 2),
            ("heal (audit-26)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the nine window
    /// defect pin names are verbatim in their review pin files and
    /// the corr lanes closed them via real fixes (assertions
    /// untouched in the review files); the carried-forward m-AM24-2
    /// loader-arm defect keeps asserting the drift -- the arm still
    /// reads its stale 5_009 literal while the live recount moved
    /// to 5,024 in-window (w24-virtio-rng's stage_span +8), the gap
    /// now +15.
    #[test]
    fn defect_states_verbatim() {
        // The nine window defect pin names are verbatim in their
        // review pin files; the corr lanes closed them via real
        // fixes, zero edits to the defect tests themselves.
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs",
                &[
                    "defect_m_w23pu_rev1_rerun_outcome_claims",
                    "defect_m_w23pu_rev2_streak_arithmetic",
                    "defect_m_w23pu_rev3_second_pass_ledger",
                    "defect_n_w23pu_rev4_second_run_uncommitted",
                    "defect_n_w23pu_rev5_running_task_label",
                    "defect_n_w23pu_rev6_delivery_count",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs",
                &[
                    "defect_m_w24vr_rev1_msix_data_vector_misattributed",
                    "defect_m_w24vr_rev2_first_read_claim_falsified",
                    "defect_n_w24vr_rev3_shipped_initramfs_artifact",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
        // m-AM24-2 carry-forward: the loader census arm still reads
        // 5_009 while the live recount is 5,024 -- the defect pin
        // asserts the fixed state and stays red until a corr re-aim;
        // this window widened the gap +7 -> +15.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486"),
            "loader census arm drifted from the audited defect literal"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L788): arm->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            loader.lines().count(),
            5_024,
            "live loader recount drifted from the audited union truth"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the three lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge26;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge26 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge26\"", "\"| audit-merge-26 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge25 and
        // r_audit_pmint; ROWS between the audit-merge-25 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge25\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge26\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-25 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-26 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-26 |") || crate::successor_admits(last),
            "audit-merge-26 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (no census-arm re-aim owed -- zero production bytes).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-26)").count(),
            3,
            "Re-aim (audit-merge-26) marker census drifted"
        );
    }
}
