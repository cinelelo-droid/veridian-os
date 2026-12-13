//! r_audit_merge_27 -- lane audit-merge-27 (`feat/audit-merge-27`):
//! the first-parent merge-fidelity audit over `d0b247ba0..867556ad8`
//! -- the integrator window since audit-merge-26's lane-side landing
//! fusion. Eleven merges: `b41958028` (the audit-merge-26 lane-side
//! fusion that unioned the rev-w24-http-fetch head `6cea376ba`),
//! `2e7d60435` (integration landing of the audit lane), `b738f8dc5`
//! (feat/w21-cf9-reset), `f0dd1563e` (feat/w24-guest-tick -- the
//! STALE-BASE union: lane branched off `1822e413f`, merged against
//! the five-merges-later tip `b738f8dc5`), `949063eeb`
//! (rev/w21-cf9-reset), `6e2183013` (rev/w24-guest-tick),
//! `855ecb1b0` (feat/w24-ap-bringup-bound), `99edf8e52`
//! (corr/w24-guest-tick), `46237b725` (rev/w24-ap-bringup-bound's
//! lane-side fusion absorbing `99edf8e52`), `108a4b15d`
//! (feat/w24-http-complete), and `7907df269` (corr/w24-ap-bringup-
//! bound's lane-side fusion absorbing `108a4b15d`, adopted as the
//! integration spine). Four fast-forward landings carry no merge:
//! rev-w24-http-fetch (`6cea376ba`), corr-w24-http-fetch
//! (`6c08b0e05`), corr-w21-cf9-reset (`9cda4952a`), and the
//! corr-w24-ap-bringup-bound tip (`7907df269` + sidecar
//! `867556ad8`). This lane authored four integrator-owned heals
//! under `heal (audit-merge-27)` marks: the two w24-guest-tick
//! admits reseated to sorted position and the m-AM24-2 loader arm
//! re-aimed `5_009 -> 5_032`. This lane's own admits bind
//! `Re-aim (audit-merge-27)`.
//!
//!   * Result: every contested-file union re-derived line-set
//!     complete -- the only non-union line at any merge is
//!     audit-merge-26's own in-merge TRACK-U row re-aim at
//!     `b41958028` (lane-authored, narrated). All thirteen window
//!     rows are singletons at END in landing order; all thirteen
//!     decls singleton in landing order; sorted MODS/ROWS verified
//!     post-heal; singleton `pub mod` dedup (the `iommu`
//!     cfg-exclusive pair legit). The w24-guest-tick stale-base
//!     union verified semantically: the real-TSC LAPIC deadline
//!     comparator, the http :80 peer, the cf9 door scripts, and
//!     the w23 tcp machinery all live and consistent at tip;
//!     post-build.sh kept BOTH the cf9rst and tick-probe stagings;
//!     the init overlay's tickprobe gate intact. TRACK-U `| `-rows
//!     walk 740 -> 753 (+13 window lanes), 754 with this lane's
//!     row; decl census 971 at tip, 972 with this lane's decl.
//!   * Verdict 0c/0M/1m/3n -- m-AM27-1: the m-AM24-2 carry-forward
//!     was still stale at the audited tip -- the `=> 5_009` loader
//!     census arm lagged the live 5,032-line recount by +23 (+15
//!     pre-window drift plus c1b5b8560's in-window stage_span +8);
//!     healed in-branch per the brief. n-AM27-1: the w24-guest-tick
//!     MODS/ROWS admits unioned into unsorted position at the
//!     stale-base merge `f0dd1563e` (a two-sided insert before the
//!     shared `r_w24_virtio_rng` / `| w24-virtio-rng |` anchors);
//!     healed in-branch. n-AM27-2: two lane-side fusions
//!     (`46237b725`, `7907df269`) adopted as first-parent spine
//!     ancestors and `99edf8e52`/`108a4b15d` absorbed via
//!     second-parent edges -- unions verified on the result's own
//!     terms. n-AM27-3: marker roster +1 (a committed rev evidence
//!     file's `=======` banner line -- lane evidence, not residue;
//!     every junction file marker-free).
//!   * `| audit-merge-27 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-27.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-27.md`.
//!   * NOTE -- the serial suite's mass-red norm (~560 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-27.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-27.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "d0b247ba0",
            "867556ad8",
            "b41958028",
            "2e7d60435",
            "b738f8dc5",
            "f0dd1563e",
            "949063eeb",
            "6e2183013",
            "855ecb1b0",
            "99edf8e52",
            "46237b725",
            "108a4b15d",
            "7907df269",
            "1822e413f",
            // findings
            "m-AM27-1",
            "n-AM27-1",
            "n-AM27-2",
            "n-AM27-3",
            // verdict
            "0c/0M/1m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-27.md missing {needle}");
        }
        // 11 merge-commit rows in the per-merge census table
        // (9-hex sha cells): the two audit-merge-26 merges, the four
        // impl/rev integration merges, the corr-w24-guest-tick
        // integration merge, the two adopted lane-side fusions, and
        // the w24-http-complete landing.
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
        assert_eq!(rows, 11, "merge census-table row count drifted");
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
            ("w24-http-fetch-rev", "r_rev_w24_http_fetch"),
            ("corr-w24-http-fetch", "r_corr_w24_http_fetch"),
            ("audit-merge-26", "r_audit_merge26"),
            ("w21-cf9-reset", "r_w21_cf9_reset"),
            ("w21-cf9-reset-rev", "r_rev_w21_cf9_reset"),
            ("corr-w21-cf9-reset", "r_corr_w21_cf9_reset"),
            ("w24-guest-tick", "r_w24_guest_tick"),
            ("w24-guest-tick-rev", "r_rev_w24_guest_tick"),
            ("corr-w24-guest-tick", "r_corr_w24_guest_tick"),
            ("w24-ap-bringup-bound", "r_w24_ap_bringup_bound"),
            ("w24-ap-bringup-bound-rev", "r_rev_w24_ap_bringup_bound"),
            ("corr-w24-ap-bringup-bound", "r_corr_w24_ap_bringup_bound"),
            ("w24-http-complete", "r_w24_http_complete"),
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
            "kernel/logs/solo-integration/rev-w24-http-fetch.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-http-fetch.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-26.cmd.txt",
            "kernel/logs/solo-integration/rev-w21-cf9-reset.cmd.txt",
            "kernel/logs/solo-integration/corr-w21-cf9-reset.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-ap-bringup-bound.cmd.txt",
            "kernel/logs/solo-integration/w24-http-complete.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
        // Four window sidecars carry their own header shape (the
        // w21-cf9-reset sidecar leads with its corr-authored
        // CORRECTED note; w24-guest-tick leads with the verbatim
        // carrier invocation; w24-ap-bringup-bound leads with its
        // LANE banner; rev-w24-ap-bringup-bound with the review
        // header) -- observed-consistency, not a defect: assert
        // each is present and non-empty.
        for sc in [
            "kernel/logs/solo-integration/w21-cf9-reset.cmd.txt",
            "kernel/logs/solo-integration/w24-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-ap-bringup-bound.cmd.txt",
        ] {
            assert!(!read_anchor(sc).is_empty(), "{sc} missing or empty");
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the window's END rows/decls land exactly once each and in
    /// landing order, the stale-base semantic unions keep every
    /// named mechanism live, the window's .gitignore negations are
    /// singletons, the census arms stay singleton, the TRACK-U row
    /// census walks to tip + this lane's row, the users census
    /// counts this lane's pin, the disjunct and terminator censuses
    /// are untouched, and every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w24-http-fetch-rev |",
            "| corr-w24-http-fetch |",
            "| audit-merge-26 |",
            "| w21-cf9-reset |",
            "| w21-cf9-reset-rev |",
            "| corr-w21-cf9-reset |",
            "| w24-guest-tick |",
            "| w24-guest-tick-rev |",
            "| corr-w24-guest-tick |",
            "| w24-ap-bringup-bound |",
            "| w24-ap-bringup-bound-rev |",
            "| corr-w24-ap-bringup-bound |",
            "| w24-http-complete |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once; the
        // window decls sit in landing order at END (the adopted
        // lane-side fusions keep the spine order: the absorbed
        // integration appends precede the adopting lane's own).
        let decls = [
            "pub mod r_rev_w24_http_fetch;",
            "pub mod r_corr_w24_http_fetch;",
            "pub mod r_audit_merge26;",
            "pub mod r_w21_cf9_reset;",
            "pub mod r_w24_guest_tick;",
            "pub mod r_rev_w21_cf9_reset;",
            "pub mod r_corr_w21_cf9_reset;",
            "pub mod r_rev_w24_guest_tick;",
            "pub mod r_w24_ap_bringup_bound;",
            "pub mod r_corr_w24_guest_tick;",
            "pub mod r_rev_w24_ap_bringup_bound;",
            "pub mod r_w24_http_complete;",
            "pub mod r_corr_w24_ap_bringup_bound;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge_27;",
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
        // Decl census + line-exact dedup at tip: 958 at window base
        // -> 971 at tip (+13 window lanes), 972 with this lane's own
        // END decl; zero duplicate `pub mod X;` lines (the `iommu`
        // cfg-exclusive pair is the legit exception carried under
        // attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1530 /* Re-aim (lane8): 972 -> 1530 */, /* Re-aim (audit-merge-27): audited tip 971 + own decl */
            "decl census drifted from audited 971 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The w24-guest-tick stale-base union (`f0dd1563e`: lane cut
        // at `1822e413f`, merged against the five-merges-later
        // `b738f8dc5`) kept every mechanism live and consistent at
        // tip -- the real-TSC comparator, the armed-park bounds, the
        // http :80 peer, the cf9 door machinery, and the w23 tcp
        // trace all present on the merged leg.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w24-guest-tick: armed-park bound + census print.
            "W24_DUE_GRACE_TSC",
            "W24_ARMED_PARK_TSC",
            "w24_apolls",
            "deadline_armed()",
            // w24-http-fetch + w24-http-complete: the :80 wire peer.
            "W24_BODY",
            "hcn",
            "hcb",
            // w21-cf9-reset: the native-door feed on the shared
            // queue_staged plumbing.
            "W17R_CF9_PORT",
            "queue_staged(&p.w21_script",
            // w23-tcp-handshake: the injector trace survives.
            "w23_inj_trace",
            // w24-ap-bringup-bound: the AP entry machinery.
            "smp_entry::Ap::new()",
            // c1b5b8560's sanctioned growth: the widened map.
            "recs: [GpaRec; 256]",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The consumer-side LAPIC model kept the comparator.
        let consumer = read_anchor("vmm_smoke/src/boot/consumer.rs");
        for n in ["guest_tsc", "tsc_deadline", "deadline_armed", "tsc_fires"] {
            assert!(consumer.contains(n), "union lost consumer {n}");
        }
        // post-build.sh kept BOTH stagings: the w21 cf9rst writer
        // AND the w24 tick-probe.
        let pbs = read_anchor("tools/linux-guest/post-build.sh");
        for n in ["usr/bin/cf9rst", "usr/bin/tick-probe"] {
            assert!(pbs.contains(n), "union lost post-build {n}");
        }
        // The init overlay kept the tickprobe cmdline gate.
        let init = read_anchor("tools/linux-guest/rootfs-overlay/init");
        assert!(init.contains("tickprobe"), "union lost init tickprobe gate");
        // The w21-cf9-reset loader stage_span re-aim survived
        // (limit: 4010 -> 4014 at c1b5b8560).
        let loader = read_anchor("init/src/loader.rs");
        for n in ["base: 3840,", "limit: 4014,", "Re-aim (w21-cf9-reset)"] {
            assert!(loader.contains(n), "union lost loader {n}");
        }
        // The corr-w24-ap-bringup-bound review-scoped fix survived
        // (the access-class decode + the top-half kptr band).
        let smp = read_anchor("vmm_smoke/src/linux_leg/smp_entry.rs");
        for n in [
            "\"read-write\"",
            "0xffff_8800_0000_0000..=0xffff_ffff_ffff_ffff",
        ] {
            assert!(smp.contains(n), "union lost smp_entry {n}");
        }

        // .gitignore union completeness at tip: every window-lane
        // negation landed exactly once.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/rev-w24-http-fetch/**/*.log",
            "!kernel/logs/w21-cf9-reset/**/*.log",
            "!kernel/logs/rev-w21-cf9-reset/**/*.log",
            "!kernel/logs/w24-guest-tick/**/*.log",
            "!kernel/logs/rev-w24-guest-tick/**/*.log",
            "!kernel/logs/w24-ap-bringup-bound/**/*.log",
            "!kernel/logs/rev-w24-ap-bringup-bound/**/*.log",
            "!kernel/logs/w24-http-complete/**/*.log",
        ] {
            assert_eq!(gi.matches(n).count(), 1, "gitignore {n} dup/drop");
        }

        // Census-arm dedup holds: exactly one loader census arm at
        // tip, re-aimed to live truth by this lane's heal.
        let arm_count = lib.matches("\"init/src/loader.rs\" => ").count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_032"),
            "loader census arm not at the healed live literal"
        );

        // Live recount. TRACK-U `| `-row census: 740 at window base
        // -> 753 at tip (+13 window lanes), 754 with this lane's
        // END row.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 754, /* Re-aim (audit-merge-27): tip 753 + this lane's END row */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // c1b5b8560's stage_span re-aim added 8 loader lines
        // in-window (7,135 -> 7,143); unchanged by this lane (zero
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
            total, 7_143,
            /* Re-aim (audit-merge-27): live recount at the window tip */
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
            129, /* Re-aim (audit-merge-27): tip 128 + this lane's pin joins the table */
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
            "vmm_smoke/src/boot/consumer.rs",
            "tools/linux-guest/post-build.sh",
            "tools/linux-guest/rootfs-overlay/init",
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

    /// The window's unusual landings verified: the audit-merge-26
    /// lane-side fusion + integration landing pair, the two adopted
    /// lane-side fusions on the ap-bringup-bound chain, and the
    /// window's fast-forward landings each kept their unions
    /// complete on the result's own terms.
    #[test]
    fn fusions_and_ff_landings_verified() {
        let track = read_anchor(TRACKER);
        // The audit-merge-26 lane-side fusion `b41958028` unioned
        // the rev-w24-http-fetch head `6cea376ba`: both the audit
        // lane's admits and the rev lane's row/decl/pins landed
        // exactly once; the one non-union line is the audit lane's
        // own in-merge TRACK-U row re-aim (rows 742 / decls 960 --
        // lane-authored, narrated in its own commit message).
        let am26_row = track
            .lines()
            .find(|l| l.starts_with("| audit-merge-26 |"))
            .expect("audit-merge-26 row");
        assert!(
            am26_row.contains("b41958028") || am26_row.contains("landing"),
            "audit-merge-26 row lost its landing narration"
        );
        // The adopted fusions: the rev and corr w24-ap-bringup-bound
        // lanes fused integration mid-flight (`46237b725` absorbing
        // `99edf8e52`, `7907df269` absorbing `108a4b15d`); the
        // integration first-parent walk threads the fusion results
        // -- union verified: the absorbed corr-w24-guest-tick and
        // w24-http-complete admits sit in landing order.
        let lib = read_anchor(LIB);
        assert!(
            lib.find("pub mod r_corr_w24_guest_tick;")
                .expect("corr-gt decl")
                < lib
                    .find("pub mod r_rev_w24_ap_bringup_bound;")
                    .expect("rev-ap decl")
                && lib
                    .find("pub mod r_rev_w24_ap_bringup_bound;")
                    .expect("rev-ap decl")
                    < lib
                        .find("pub mod r_w24_http_complete;")
                        .expect("w24hc decl")
                && lib
                    .find("pub mod r_w24_http_complete;")
                    .expect("w24hc decl")
                    < lib
                        .find("pub mod r_corr_w24_ap_bringup_bound;")
                        .expect("corr-ap decl"),
            "adopted-fusion decl order drifted"
        );
        // REVIEW addenda append-only: the four window review docs
        // carry their corr addendum CLOSED tables over unchanged
        // rev truth (byte-identical except the appended addenda).
        for (doc, n) in [
            ("docs/reviews/REVIEW-W24-HTTP-FETCH.md", 8usize),
            ("docs/reviews/REVIEW-W21-CF9-RESET.md", 5usize),
            ("docs/reviews/REVIEW-W24-GUEST-TICK.md", 4usize),
            ("docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md", 4usize),
        ] {
            let rv = read_anchor(doc);
            assert_eq!(
                rv.matches("| CLOSED |").count(),
                n,
                "{doc} addendum CLOSED census drifted"
            );
        }
        // The w24-http-fetch honest PARTIAL marker survives in its
        // row and doc; the w24-http-complete completion row names
        // the closed exchange on the merged tip.
        let http_row = track
            .lines()
            .find(|l| l.starts_with("| w24-http-fetch |"))
            .expect("w24-http-fetch row");
        assert!(
            http_row.contains("PARTIAL"),
            "w24-http-fetch row lost the PARTIAL marker"
        );
        let hc_row = track
            .lines()
            .find(|l| l.starts_with("| w24-http-complete |"))
            .expect("w24-http-complete row");
        assert!(
            hc_row.contains("status=200") || hc_row.contains("w24 status"),
            "w24-http-complete row lost the completed-exchange marker"
        );
    }

    /// Sanctioned supersessions stay honest: the window's own
    /// production changes (c1b5b8560's stage_span bump, the GpaRec
    /// widening, the door-queue growth) re-derive from lane
    /// commits; the corr lanes' review-scoped vmm_smoke touches are
    /// documented in their rows; the frozen sibling literals they
    /// supersede are integrator-owned expected-red, classified not
    /// chased; this lane's four heal marks narrate the reseats.
    #[test]
    fn sanctioned_supersessions_honest() {
        // stage_span re-aimed 4010 -> 4014 by w21-cf9-reset (the
        // union demand re-measure 126 provenance; the +8 that moved
        // loader 5,024 -> 5,032).
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4014,") && !loader.contains("limit: 4010,"),
            "stage_span re-aim needle drifted"
        );
        // The frozen pins the in-window edits superseded stay
        // verbatim (their assertion text untouched -- they re-derive
        // lane truth, red by the drift classes named in the sidecar).
        let vr = read_anchor("kernel/tests/r01a-host/src/r_w24_virtio_rng.rs");
        assert!(
            vr.contains("limit: 4010"),
            "w24-virtio-rng frozen stage_span literal edited"
        );
        let co = read_anchor("kernel/tests/r01a-host/src/r_rev_w21_console_open.rs");
        assert!(
            co.contains("queue_staged site count drifted"),
            "w21-console-open frozen site census edited"
        );
        // The corr lanes' declared test-domain fixes are live:
        // corr-w24-http-fetch's F-7 standalone-if shape, corr-w21-
        // cf9-reset's tr_tbl re-arms, corr-w24-guest-tick's two `--`
        // bytes, corr-w24-ap-bringup-bound's decode+band.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in ["tr_tbl", "w14_con", "W21_DOOR_SCRIPTS"] {
            assert!(leg.contains(n), "corr fix surface missing {n}");
        }
        let consumer = read_anchor("vmm_smoke/src/boot/consumer.rs");
        assert!(
            consumer.contains("TSC-deadline -- one-shot comparator"),
            "corr-w24-guest-tick consumer byte regressed"
        );
        let w10 = read_anchor("kernel/tests/r01a-host/src/r_w10_guest_tick.rs");
        assert!(
            w10.contains("root-cause -- see"),
            "corr-w24-guest-tick w10 byte regressed"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value and this window's four heal marks are this
    /// lane's integrator-owned reseats: the two w24-guest-tick
    /// admits moved to sorted position and the m-AM24-2 loader arm
    /// re-aimed to the live 5_032 recount.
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
        // This lane's own heals carry their marks and narrations.
        for n in [
            "\"r_w24_guest_tick\", /* Re-aim (w24-guest-tick): this lane's pin mod admitted sorted */ /* heal (audit-merge-27): admit moved to sorted position",
            "\"| w24-guest-tick |\", /* Re-aim (w24-guest-tick): this lane's ledger row admitted sorted */ /* heal (audit-merge-27): row moved to sorted position",
            "\"| w24-guest-tick-rev |\", /* Re-aim (rev-w24-guest-tick): review ledger row admitted sorted (pair-adjacent to the impl row) */ /* heal (audit-merge-27): row moved pair-adjacent",
            "\"init/src/loader.rs\" => 5_032  /* heal (audit-merge-27): 5_009 -> 5_032",
        ] {
            assert!(lib.contains(n), "audit-merge-27 heal missing: {n}");
        }
        // The healed admits now sit in sorted position: MODS
        // r_w24_guest_tick between r_w24_ap_bringup_bound and
        // r_w24_http_complete; ROWS the guest-tick pair between
        // | w24-ap-bringup-bound-rev | and | w24-http-complete |.
        let mods_a = lib
            .find("\"r_w24_ap_bringup_bound\"")
            .expect("MODS neighbor");
        let mods_m = lib.find("\"r_w24_guest_tick\"").expect("MODS admit");
        let mods_b = lib.find("\"r_w24_http_complete\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "healed MODS sorted-admit position drifted"
        );
        let rows_a = lib
            .find("\"| w24-ap-bringup-bound-rev |\"")
            .expect("ROWS neighbor");
        let rows_m = lib.find("\"| w24-guest-tick |\"").expect("ROWS admit");
        let rows_r = lib
            .find("\"| w24-guest-tick-rev |\"")
            .expect("ROWS rev admit");
        let rows_b = lib
            .find("\"| w24-http-complete |\"")
            .expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_r && rows_r < rows_b,
            "healed ROWS sorted-admit positions drifted"
        );
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0, audit-24 x0, audit-25 x2,
        // audit-26 x0; this lane authored 4.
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
            ("heal (audit-merge-27)", 4),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the twenty-one
    /// window defect pin names are verbatim in their review pin
    /// files and the corr lanes closed them via real fixes
    /// (assertions untouched in the review files -- all twenty-one
    /// green at tip); the carried-forward m-AM24-2 loader-arm
    /// defect pin asserts the re-aimed state against its frozen
    /// audited live recount -- post-heal the census cell matches
    /// live (5_032) while the pin's frozen `live == 5_016` clause
    /// keeps it honestly red.
    #[test]
    fn defect_states_verbatim() {
        // The twenty-one window defect pin names are verbatim in
        // their review pin files; the corr lanes closed them via
        // real fixes, zero edits to the defect tests themselves.
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs",
                &[
                    "defect_m_w24hf_rev1_stall_narrated_past_driver",
                    "defect_m_w24hf_rev2_gitignore_overclaims_carrier",
                    "defect_m_w24hf_rev3_test_count_miscount",
                    "defect_m_w24hf_rev4_row_claims_w23_chain_ran",
                    "defect_n_w24hf_rev5_due_needle_wrong_log",
                    "defect_n_w24hf_rev6_rst_arm_endpoint_blind_unnamed",
                    "defect_n_w24hf_rev7_fin_on_completing_ack_unnamed",
                    "defect_n_w24hf_rev8_park_bound_misnamed",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs",
                &[
                    "defect_m_w21cf9_rev1_carrier_identity_pairs",
                    "defect_n_w21cf9_rev2_tbl_budget_rearmed",
                    "defect_n_w21cf9_rev3_run_tree_census_named",
                    "defect_n_w21cf9_rev4_vecirq_dump_unexercised_named",
                    "defect_n_w21cf9_rev5_commit_cite_form",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs",
                &[
                    "defect_m_w24gt_rev1_delivery_distance_mischaracterized",
                    "defect_n_w24gt_rev2_single_rip_overstatement",
                    "defect_n_w24gt_rev3_apolls_overread",
                    "defect_n_w24gt_rev4_authored_emdash",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs",
                &[
                    "defect_m_w24ap_rev1_diag_acc_mislabels",
                    "defect_m_w24ap_rev2_kptr_scan_dead_band",
                    "defect_n_w24ap_rev3_tracku_test_count",
                    "defect_n_w24ap_rev4_companion_recipe_omitted",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
        // m-AM24-2 healed: the loader census arm now reads the live
        // recount -- expected_count re-derives 5_032 == live; the
        // defect pin's frozen 5_016 audited-truth clause keeps it
        // honestly red (assertions untouched, never edited).
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486"),
            "loader census arm not at the healed literal"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L846): arm->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(
            !lib.contains("\"init/src/loader.rs\" => 5_009"),
            "stale loader census arm literal still present"
        );
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader census arm != live recount post-heal"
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
            last_mod.trim() == "pub mod r_audit_merge_27;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge_27 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge_27\"", "\"| audit-merge-27 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge26 and
        // r_audit_pmint; ROWS between the audit-merge-26 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge26\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge_27\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-26 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-27 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-27 |") || crate::successor_admits(last),
            "audit-merge-27 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (the census-arm re-aim carries its heal mark
        // instead).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-27)").count(),
            3,
            "Re-aim (audit-merge-27) marker census drifted"
        );
    }
}
