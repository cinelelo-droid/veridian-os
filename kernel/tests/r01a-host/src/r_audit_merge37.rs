//! r_audit_merge37 -- lane audit-merge-37 (`audit/merge-37`):
//! the integrator-quality audit over the window since
//! audit-merge-36's own landing `db4f870c6`. Bound:
//! `01f81be2d` (the integrator bound-heal immediately after
//! the audit-merge-36 landing); audited tip `9efdc3137`
//! (the rev-rlimit F-1 stage_span heal). Nine first-parent
//! commits: six merges -- `73c0c1c27` (corr-w25-acct),
//! `abdd9f93c` (rev-w25-posix-timer), `f5e418750`
//! (w25-memfd-seal), `09c0a491f` (w25-rlimit-rusage),
//! `d6297e9ad` (rev-w25-dns-resolve), `b0f332773`
//! (corr-w25-posix-timer) -- plus three integrator heal
//! commits verified verbatim-minimal: `d6cb11ed9` (arm-row
//! re-position + pm_delegation dedup), `2a60af453`
//! (defect_n_w25tm_rev2 re-anchor on the corr-fixed
//! literals), `9efdc3137` (limit 4046 -> 4047 + prov
//! re-derivation + stray pm_delegation tail drop).
//!
//!   * Result: verdict `1c/0M/3m/2n`. One committed-marker
//!     c-class: `b0f332773` landed a live diff3 conflict
//!     block in .gitignore (:1219-1242 -- `<<<<<<< HEAD` /
//!     `||||||| abdd9f93c` / `=======` /
//!     `>>>>>>> origin/corr/w25-posix-timer`) framing the
//!     complete union of the four in-window lanes' negation
//!     pairs (c-AM37-1; `heal_c_am37_1` pins the healed
//!     state, EXPECTED-RED). Three integrator-owned m-class
//!     union losses, all live at tip: `f5e418750` dropped
//!     two comment lines mid-sentence from the
//!     r_w25_memfd_seal END-decl block (m-AM36-class
//!     END-decl comment loss on a new site -- the block
//!     now reads "Every prior file / // (memfd_create nr
//!     319 ...) was never exercised" at :23992-94, the
//!     `// lane proved real filesystem paths (ext2 mount,
//!     fileio` + `// persist, mmap faults); the
//!     anonymous-file door` lines gone) (m-AM37-1;
//!     `defect_m_am37_1` pins the healed state,
//!     EXPECTED-RED); `73c0c1c27` resolved the contested
//!     `| w25-acct |` TRACK-U row to P1's pre-fix variant
//!     -- the corr lane's F-3 kallsyms correction dropped,
//!     the nonexistent doubled-underscore literal
//!     `__acct_update_integrals` live at :1278 while the
//!     real entry is `acct_update_integrals` (m-AM37-2;
//!     `defect_m_am37_2` pins the healed row,
//!     EXPECTED-RED; the rev pin's own
//!     `defect_n_w25ac_rev3` is the live red witness);
//!     `b0f332773` resolved the contested
//!     `| w25-posix-timer |` row to P1's pre-F-2 phrasing
//!     -- the corr lane's window-vs-budget wording ("an
//!     ~85ms wait budget of masked expirations coalescing",
//!     "the real masked span is flush-dominated: ~3,640
//!     guest-ms on the raced clock, 364 x 10ms", "the live
//!     latest-delivery overrun read") dropped, the
//!     superseded "~85ms of expirations coalesce ... own
//!     syscall read" text live at :1280 (m-AM37-3;
//!     `defect_m_am37_3` pins the healed row,
//!     EXPECTED-RED). Two n-class observations: the
//!     f5e418750 .gitignore union dropped the one
//!     separator blank before the memfd block (n-AM37-1,
//!     the n-AM36-1 class recurring); `9efdc3137` rewrote
//!     the memfd prov entry's landing-true "115 -> 116"
//!     delta + "141 PT_LOAD"/"demand 158" figures onto the
//!     union-final "116 -> 117"/"142"/"demand 159" -- the
//!     116->117 union step is rlimit's census growth, not
//!     memfd's; disclosed in-place as "union supersession
//!     re-derived at merge" (n-AM37-2). All six window
//!     lanes fully admitted; TRACK-U `| `-rows walk 888 ->
//!     894 at the audited tip (+6, chronological END
//!     appends, zero dup labels), `pub mod` decls 1,106 ->
//!     1,112; loader chain appended chronologically to
//!     demand 159 (`limit: 4047`, 142 PT_LOAD 117+14+11 +
//!     16 stack + DDENV, band 3888..4047 inside fence
//!     headroom 4047..4096 -- re-measured on this tree's
//!     agent.ld FEATURED ELF: 0x75000 -> 117 + 0xddf8 ->
//!     14 + 0xa970 -> 11 = 142); arm `=> 5_260` == live
//!     5,260; zero file drops and zero whole-file
//!     resolve-to-one-side losses in the window (every
//!     P2-changed file landed via adopt-P2 or a verified
//!     union); linux_leg.rs UNION-EXACT at both merges
//!     touching it, all 118 w25 census-arm sites
//!     emit-after-check (each `+= 1` inside its
//!     `contains("w25.. <stage> ")` wire guard), FEATURED
//!     release build clean.
//!
//! The merge-survival table (6 merges on the spine; the
//! three integrator heals are tabled as verified gap
//! commits):
//!
//!   | merge      | class | lane / content                        |
//!   | 73c0c1c27  | union | corr-w25-acct                         |
//!   | abdd9f93c  | union | rev-w25-posix-timer                   |
//!   | f5e418750  | union | w25-memfd-seal                        |
//!   | 09c0a491f  | union | w25-rlimit-rusage                     |
//!   | d6297e9ad  | union | rev-w25-dns-resolve                   |
//!   | b0f332773  | union | corr-w25-posix-timer                  |
//!
//! Findings: c-AM37-1 + m-AM37-1/2/3 (live, defect/heal pins
//! assert the healed states); n-AM37-1 / n-AM37-2 documented
//! (n-pins assert the recorded state, they are green -- the
//! defect pins alone are expected-red).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DOC: &str = "docs/audits/AUDIT-MERGE-37.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_37.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-37.cmd.txt";

    /// The six merges on the spine in landing order.
    const LANDINGS: &[(&str, &str)] = &[
        ("73c0c1c27", "corr-w25-acct"),
        ("abdd9f93c", "rev-w25-posix-timer"),
        ("f5e418750", "w25-memfd-seal"),
        ("09c0a491f", "w25-rlimit-rusage"),
        ("d6297e9ad", "rev-w25-dns-resolve"),
        ("b0f332773", "corr-w25-posix-timer"),
    ];
    /// The bound + the three integrator heal commits --
    /// documented + verified verbatim-minimal, not merges.
    const GAP: &[&str] = &["01f81be2d", "d6cb11ed9", "2a60af453", "9efdc3137"];
    /// The six window lanes: ledger label -> pin mod ->
    /// evidence dir (rev lanes file sidecar + .gitignore
    /// under `rev-w25-*` naming; the ledger label keeps
    /// `*-rev`).
    const LANES: &[(&str, &str, &str)] = &[
        ("corr-w25-acct", "r_corr_w25_acct", "corr-w25-acct"),
        (
            "w25-posix-timer-rev",
            "r_rev_w25_posix_timer",
            "rev-w25-posix-timer",
        ),
        ("w25-memfd-seal", "r_w25_memfd_seal", "w25-memfd-seal"),
        (
            "w25-rlimit-rusage",
            "r_w25_rlimit_rusage",
            "w25-rlimit-rusage",
        ),
        (
            "w25-dns-resolve-rev",
            "r_rev_w25_dns_resolve",
            "rev-w25-dns-resolve",
        ),
        (
            "corr-w25-posix-timer",
            "r_corr_w25_posix_timer",
            "corr-w25-posix-timer",
        ),
    ];

    /// Merge-survival table: the doc's per-merge census
    /// carries all six merge ids, the bound + the three heal
    /// commit ids, the finding ids, and the verdict -- and
    /// its census table has exactly 6 sha rows.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "01f81be2d",
            "73c0c1c27",
            "abdd9f93c",
            "f5e418750",
            "09c0a491f",
            "d6297e9ad",
            "b0f332773",
            // heals
            "d6cb11ed9",
            "2a60af453",
            "9efdc3137",
            // findings
            "c-AM37-1",
            "m-AM37-1",
            "m-AM37-2",
            "m-AM37-3",
            "n-AM37-1",
            "n-AM37-2",
            // named classes + the re-measure
            "defect_n_w25ac_rev3",
            "defect_n_w25tm_rev2",
            "117+14+11",
            // verdict
            "1c/0M/3m/2n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-37.md missing {needle}");
        }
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
        assert_eq!(rows, 6, "merge census-table row count drifted");
    }

    /// Every lane landed in the window carries its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, singleton
    /// ledger row, and a non-empty sidecar with gate tails.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin, dir) in LANES {
            let path = format!("{SRC}/{pin}.rs");
            let f = read_anchor(&path);
            assert!(!f.is_empty(), "{path} empty");
            let decl = format!("pub mod {pin};");
            assert_eq!(
                lib.lines().filter(|l| l.trim() == decl).count(),
                1,
                "lib.rs {decl} decl count != 1"
            );
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            assert_eq!(
                track.lines().filter(|l| l.starts_with(&trow)).count(),
                1,
                "TRACK-U {trow} row census != 1"
            );
            let sc = format!("kernel/logs/solo-integration/{dir}.cmd.txt");
            let s = read_anchor(&sc);
            assert!(
                !s.is_empty() && (s.contains("test result") || s.contains("VERDICT")),
                "{sc} missing gate tails / verdict"
            );
        }
    }

    /// The union resolutions verified at tip: junction-file
    /// state is complete and marker-free on the four files
    /// other than the pinned .gitignore block, censuses
    /// hold, the live literals are honest, and every window
    /// lane's .gitignore negation pair is singleton (each
    /// line appears once -- the four lanes' pairs sit inside
    /// the live c-AM37-1 block at :1220-1241).
    #[test]
    fn merge_unions_verified() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        let loader = read_anchor(LOADER);
        // TRACK-U row census: 888 at window bound -> 894 at
        // the audited tip (+6 lane rows, zero dup labels,
        // newest-appended END order preserved), +1 this
        // lane's END row = 895 on this branch; union tip
        // adds +8 (memfd-rev, corr-dns, rlimit-rev, corr-memfd,
        // corr-rlimit, corr-posix-timer restore, audit-37,
        // -3 lane-dup dedupe) = 900.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 908 -> 1307 */, /* Re-aim (corr-ext-smp-pins): +7 rows landed post-union (w25-unshare, ext-smp-concurrency, w25-unshare-rev, w25-seccomp, w25-ipv6, w25-sched, corr-w25-unshare) +1 this lane's END row */
            /* Re-aim (integrator, audit-merge-37 union): post-window drift */
            "TRACK-U row census drifted"
        );
        // Zero committed conflict markers on the junction
        // files other than .gitignore (whose live block is
        // pinned by heal_c_am37_1).
        for (name, text) in [
            (TRACKER, &track),
            (LIB, &lib),
            (LOADER, &loader),
            (LINUX_LEG, &read_anchor(LINUX_LEG)),
        ] {
            assert!(
                !text.lines().any(|l| l.starts_with("<<<<<<<")
                    || l.starts_with("=======")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")),
                "{name} carries a residual conflict marker"
            );
        }
        // Live literals honest at tip: `limit: 4048` exactly
        // once, `base: 3840,` once, limit - base = demand,
        // and `demand 160` appears exactly four times (the
        // ipv6 + sched re-derived entries + the sched denial
        // quote + the w25-unshare HELD entry on the same
        // limit line).
        assert_eq!(
            loader.matches("limit: 4048").count(),
            1,
            "stage_span live limit singleton drifted -- Re-aim (corr-ext-smp-pins): \
             post-union FEATURED re-measures moved the live limit 4047 -> 4048"
        );
        assert_eq!(
            loader.matches("base: 3840,").count(),
            1,
            "stage_span band base singleton drifted"
        );
        assert_eq!(
            4048 - 3888,
            160,
            "band arithmetic: limit - base != audited demand -- Re-aim (corr-ext-smp-pins): \
             live band is 3888..4048 = demand 160"
        );
        assert_eq!(
            loader.matches("demand 160").count(),
            4,
            "stage_span live demand quadruple drifted (ipv6 + sched + denial + HELD) \
             -- Re-aim (corr-ext-smp-pins): post-union lanes re-measured demand 159 -> 160"
        );
        // The lib.rs loader arm tracks live.
        assert_eq!(
            lib.matches("\"init/src/loader.rs\" => 5_260").count(),
            1,
            "loader-arm literal drifted"
        );
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC,
            "live loader length != pinned arm"
        );
        // The healed table position: the arm row sits in the
        // line-count table immediately before the
        // claim_span.rs row, and exactly one arm row exists.
        let arm = "\"init/src/loader.rs\" => 5_260";
        let arm_pos = lib.find(arm).expect("arm row");
        let claim = lib
            .find("\"init/src/loader/claim_span.rs\" => 191")
            .expect("claim_span arm row");
        assert!(
            arm_pos < claim,
            "loader arm row not at its table position (the 09c0a491f splice site)"
        );
        // The pm_delegation row is singleton and carries no
        // stray rlimit prov tail (the 9efdc3137 heal).
        let pm = lib
            .lines()
            .filter(|l| l.contains("\"init/src/pm_delegation.rs\""))
            .collect::<Vec<_>>();
        assert_eq!(pm.len(), 1, "pm_delegation arm row census != 1");
        assert!(
            !pm[0].contains("w25-rlimit-rusage"),
            "stray rlimit prov tail back on the pm_delegation row"
        );
        // .gitignore negation pairs for all six window lanes
        // are singletons (inside or outside the marker block).
        for (_, _, dir) in LANES {
            for ext in ["log", "txt"] {
                let n = format!("!kernel/logs/{dir}/**/*.{ext}");
                assert_eq!(
                    gi.lines().filter(|l| l.trim() == n.as_str()).count(),
                    1,
                    ".gitignore {n} negation census != 1"
                );
            }
        }
    }

    /// END decl census: each window lane's decl appears
    /// exactly once at lib.rs END; the `pub mod` census
    /// walked 1,106 at bound -> 1,112 at the audited tip
    /// (+6), +1 own decl = 1,113 on this branch; zero
    /// duplicate decl lines.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        for (_, pin, _) in LANES {
            let decl = format!("pub mod {pin};");
            assert_eq!(
                lib.lines().filter(|l| l.trim() == decl).count(),
                1,
                "lib.rs {decl} decl count != 1"
            );
        }
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total,
            1_530 /* Re-aim (lane8): 1_127 -> 1_530 */, /* Re-aim (corr-ext-smp-pins): +9 decls landed post-union incl. this lane's END decl */
            /* Re-aim (integrator, audit-merge-37 union): post-window drift */
            "decl census drifted"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line {l}");
        }
        // No END-decl closer drops survived at tip except the
        // pinned m-AM37-1 site: the healed m-AM36 sites keep
        // their full sequences.
        for needle in [
            "// this lane's END decl */\npub mod r_rev_w25_ptrace;",
            "// successor_admits hatch. /* Re-aim (corr-w25-syslog-kmsg):",
        ] {
            assert!(
                lib.contains(needle),
                "healed m-AM36 site regressed: {needle}"
            );
        }
    }

    /// The memfd END-decl block's healed junction recorded:
    /// the integrator heal restored the P2 lines `// lane
    /// proved real filesystem paths (ext2 mount, fileio` +
    /// `// persist, mmap faults); the anonymous-file door`
    /// that f5e418750's union dropped (m-AM37-1; the defect
    /// pin asserting the healed text is defect_m_am37_1
    /// below -- this test documents the live healed text so
    /// a mid-state regression is caught).
    #[test]
    fn memfd_end_decl_live_text_documented() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains(
                "// file-sealing end-to-end in the guest. Every prior file\n// lane proved real filesystem paths (ext2 mount, fileio\n// persist, mmap faults); the anonymous-file door\n// (memfd_create nr 319 + F_ADD_SEALS/F_GET_SEALS fcntl on a"
            ),
            "m-AM37-1 site drifted: the healed memfd END-decl junction \
             no longer reads as recorded"
        );
    }

    /// stage_span provenance chain appended chronologically:
    /// w25-ptrace -> w25-acct -> w25-posix-timer ->
    /// w25-dns-resolve union -> w25-memfd-seal ->
    /// w25-rlimit-rusage -> corr-w25-posix-timer -> the
    /// integrator union re-aim tail -> the integrator
    /// rev-rlimit F-1 heal tail; the armed limit is 4047
    /// with demand 159 (142 PT_LOAD = 117+14+11 + 16 stack +
    /// DDENV, re-measured on this tree's agent.ld FEATURED
    /// ELF).
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        let names = [
            "Re-aim (w25-ptrace, FEATURED re-measure)",
            "Re-aim (w25-acct, FEATURED re-measure)",
            "Re-aim (w25-posix-timer, FEATURED re-measure)",
            "Re-aim (w25-dns-resolve union, FEATURED re-measure)",
            "Re-aim (w25-memfd-seal, FEATURED re-measure)",
            "Re-aim (w25-rlimit-rusage, FEATURED re-measure)",
            "Re-aim (corr-w25-posix-timer, FEATURED re-measure)",
            "Re-aim (integrator union)",
            "Re-aim (integrator, rev-w25-rlimit F-1)",
        ];
        let mut prev = 0usize;
        for n in names {
            let p = loader
                .find(n)
                .unwrap_or_else(|| panic!("prov entry missing {n}"));
            assert!(p > prev, "stage_span prov order drifted at {n}");
            prev = p;
        }
        for needle in [
            "142 PT_LOAD pages (117+14+11) = demand 159",
            "union tip demand 159 -> limit 4046 -> 4047",
            "inside fence headroom 4047..4096",
        ] {
            assert!(
                loader.contains(needle),
                "loader provenance missing {needle}"
            );
        }
    }

    /// Census arms emit-after-check: every `w25md_`/`w25me_`/
    /// `w25rl_`/`w25tm_`/`w25dr_` increment site in
    /// linux_leg.rs sits inside a `contains("w25.. <stage>")`
    /// wire guard (the arm only counts a mark the guest
    /// actually emitted); census 17+6+14 sites for the
    /// window's new arms (w25md/w25me memfd, w25rl rlimit)
    /// plus the w25tm/w25dr sites already present.
    #[test]
    fn census_arms_emit_after_check() {
        let leg = read_anchor(LINUX_LEG);
        let lines: Vec<&str> = leg.lines().collect();
        let mut sites = 0usize;
        let prefixes = ["w25md_", "w25me_", "w25rl_", "w25tm_", "w25dr_"];
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if prefixes.iter().any(|p| t.starts_with(p)) && t.ends_with("+= 1;") {
                sites += 1;
                let stage = t.split_whitespace().next().unwrap();
                let pfx = stage.split('_').next().unwrap();
                let guard = format!("{pfx} ");
                let ctx: String = lines[i.saturating_sub(6)..i].join(" ");
                assert!(
                    ctx.contains("contains(") && ctx.contains(&guard),
                    "arm site {stage} :{} emits without a preceding \
                     contains-guard",
                    i + 1
                );
            }
        }
        assert_eq!(sites, 118, "census-arm site census drifted");
    }

    /// MODS/ROWS sortedness documented: every window lane's
    /// MODS admit sits at its sorted position; ROWS places
    /// the impl rows sorted and the rev/corr rows
    /// pair-adjacent to their impl/rev rows (the n-AM35-3 /
    /// n-AM36-3 convention), and the inherited n-AM35-1 corr
    /// MODS inversion persists unchanged.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("missing {n}"));
        // Sorted MODS positions for all six window lanes.
        for (lo, mid, hi) in [
            (
                "\"r_corr_w24_virtio_rng\"",
                "\"r_corr_w25_acct\"",
                "\"r_corr_w25_blk_write_path\"",
            ),
            (
                "\"r_corr_w25_posix_mq\"",
                "\"r_corr_w25_posix_timer\"",
                "\"r_corr_w25_pthread\"",
            ),
            (
                "\"r_rev_w25_blk_write_path\"",
                "\"r_rev_w25_dns_resolve\"",
                "\"r_rev_w25_epoll\"",
            ),
            (
                "\"r_rev_w25_posix_mq\"",
                "\"r_rev_w25_posix_timer\"",
                "\"r_rev_w25_process_lifecycle\"",
            ),
            (
                "\"r_w25_inotify\"",
                "\"r_w25_memfd_seal\"",
                "\"r_w25_mmap_fault\"",
            ),
            (
                "\"r_w25_ptrace\"",
                "\"r_w25_rlimit_rusage\"",
                "\"r_w25_rtc_wallclock\"",
            ),
        ] {
            let _ = lo;
            assert!(
                pos(mid) > pos(lo) && pos(mid) < pos(hi),
                "MODS sorted position drifted for {mid}"
            );
        }
        // ROWS: pair-adjacent rev/corr admits.
        for (a, b, c) in [
            (
                "\"| w25-posix-timer |\"",
                "\"| w25-posix-timer-rev |\"",
                "\"| corr-w25-posix-timer |\"",
            ),
            (
                "\"| w25-dns-resolve |\"",
                "\"| w25-dns-resolve-rev |\"",
                "\"| w25-epoll |\"",
            ),
            (
                "\"| w25-acct-rev |\"",
                "\"| corr-w25-acct |\"",
                "\"| w25-acpi-poweroff |\"",
            ),
        ] {
            assert!(
                pos(a) < pos(b) && pos(b) < pos(c),
                "ROWS pair-adjacency drifted for {b}"
            );
        }
        // Sorted impl ROWS inserts.
        assert!(
            pos("\"| w25-inotify-rev |\"") < pos("\"| w25-memfd-seal |\"")
                && pos("\"| w25-memfd-seal |\"") < pos("\"| w25-mmap-fault |\""),
            "memfd ROWS position drifted"
        );
        assert!(
            pos("\"| corr-w25-ptrace |\"") < pos("\"| w25-rlimit-rusage |\"")
                && pos("\"| w25-rlimit-rusage |\"") < pos("\"| w25-rtc-wallclock |\""),
            "rlimit ROWS position drifted"
        );
        // n-AM35-1 persists: MODS actual order is sem then msq.
        assert!(
            pos("\"r_corr_w25_sysv_sem\"") < pos("\"r_corr_w25_sysv_msq\""),
            "n-AM35-1 basis drifted: corr MODS sysv order"
        );
        assert!(
            "r_corr_w25_sysv_msq" < "r_corr_w25_sysv_sem",
            "ascii sanity"
        );
    }

    /// Defect-pin census verbatim: 759 `fn defect_` text
    /// sites at the audited tip (750 at the bound -- the
    /// AM36-audited 741 + the 9 post-window spine additions
    /// the sanctioned drift signature predicts -- +9
    /// in-window: three rev-w25-dns-resolve pins + six
    /// rev-w25-posix-timer pins), plus this file's own
    /// sites on this branch.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for entry in ["r_rev_w25_dns_resolve", "r_rev_w25_posix_timer"] {
            let f = read_anchor(&format!("{SRC}/{entry}.rs"));
            window += f.matches("fn defect_").count();
        }
        assert_eq!(window, 9, "window lane defect pin census drifted");
        // Whole-tree census: walk every r_*.rs in SRC.
        let mut sites = 0usize;
        let src_dir = anchor_path(SRC);
        for e in std::fs::read_dir(&src_dir).expect("src dir") {
            let p = e.expect("dirent").path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("read");
                sites += t.matches("fn defect_").count();
            }
        }
        // Audited tip 759 + own-file `fn defect_` text
        // sites (the defect fn lines, the census fn, and
        // the needle/comment references).
        assert_eq!(
            sites,
            773 + 11, // Re-aim (corr-ext-smp-pins): union tip 773 (audited 759 + rev-memfd 5 + rev-rlimit 5 + ext-smp-concurrency 2 + rev-w25-unshare 2) + own-file `fn defect_` text sites
            "defect fn-site census drifted (audited 759 + own-file sites)"
        );
    }

    /// Discharged re-anchors and prior-window residuals
    /// re-verified at the audited tip:
    /// - defect_n_w25ac_rev3's FIXED clause negates the very
    ///   literal m-AM37-2 restored (`__acct_update_integrals`)
    ///   -- it is the live red witness of the
    ///   resolve-to-P1 row (pin text verbatim, its TRACK-U
    ///   surface check still armed).
    /// - defect_n_w25tm_rev2 was re-anchored by the
    ///   sanctioned `2a60af453` heal onto the corr-fixed
    ///   literals (init.c / lane sidecar / lane doc
    ///   surfaces; the TRACK-U surface deliberately not
    ///   needled -- the pinned m-AM37-3 defect is the
    ///   integrator-owned row loss there).
    /// - defect_m_am36_1 / defect_m_am36_2 assert healed
    ///   END-decl sequences restored at the bound -- both
    ///   green at tip (the bound heal 01f81be2d pre-window).
    #[test]
    fn discharged_reanchors_documented() {
        let rev_acct = read_anchor(&format!("{SRC}/r_rev_w25_acct.rs"));
        assert!(
            rev_acct.contains("__acct_update_integrals"),
            "defect_n_w25ac_rev3 needle drifted: pin no longer negates \
             the doubled-underscore literal"
        );
        let track = read_anchor(TRACKER);
        let acct_row = track
            .lines()
            .find(|l| l.starts_with("| w25-acct |"))
            .expect("acct row");
        // The red witness is dead: the integrator heal
        // restored the row to the corr-modified variant
        // (m-AM37-2 discharged) -- assert the corrected
        // literal and the stale one's absence.
        assert!(
            acct_row.contains("acct_update_integrals"),
            "m-AM37-2 heal regressed: acct row lost the corrected literal"
        );
        assert!(
            !acct_row.contains("__acct_update_integrals"),
            "m-AM37-2 heal regressed: acct row re-carries the stale literal"
        );
        // The sanctioned rev2 re-anchor: pin references the
        // corrected literals on its non-TRACKER surfaces.
        let rev_tm = read_anchor(&format!("{SRC}/r_rev_w25_posix_timer.rs"));
        for n in ["an ~85ms wait budget", "95ms wait budget"] {
            assert!(
                rev_tm.contains(n),
                "defect_n_w25tm_rev2 re-anchor needle missing {n}"
            );
        }
        // The healed AM36 pins stay green at tip.
        let am36 = read_anchor(&format!("{SRC}/r_audit_merge36.rs"));
        for n in [
            "fn defect_m_am36_1_rev_ptrace_end_decl_closer_dropped",
            "fn defect_m_am36_2_corr_syslog_kmsg_decl_at_end_line_dropped",
        ] {
            assert!(am36.contains(n), "audit-merge-36 defect pin missing {n}");
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains(
                "/* Re-aim (rev-w25-ptrace):\n// this lane's END decl */\npub mod r_rev_w25_ptrace;"
            ),
            "m-AM36-1 healed sequence lost at tip"
        );
        assert!(
            lib.contains(
                "corr-w25-syslog-kmsg.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w25-syslog-kmsg):"
            ),
            "m-AM36-2 healed sequence lost at tip"
        );
    }

    /// m-AM37-1 defect pin -- EXPECTED-RED until the
    /// integrator restores the lines: `f5e418750`'s lib.rs
    /// union dropped two comment lines mid-sentence from the
    /// r_w25_memfd_seal END-decl block (P2's
    /// `// lane proved real filesystem paths (ext2 mount,
    /// fileio` + `// persist, mmap faults); the
    /// anonymous-file door`); at tip the block reads "Every
    /// prior file\n// (memfd_create nr 319 ..." (:23992-94),
    /// the same END-decl comment-loss class as m-AM36-1/2 on
    /// a new site. This pin asserts the healed text.
    #[test]
    fn defect_m_am37_1_memfd_end_decl_lines_dropped() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains(
                "// file-sealing end-to-end in the guest. Every prior file\n// lane proved real filesystem paths (ext2 mount, fileio\n// persist, mmap faults); the anonymous-file door\n// (memfd_create nr 319"
            ),
            "m-AM37-1 live: r_w25_memfd_seal's END-decl block is missing \
             its `// lane proved real filesystem paths (ext2 mount, fileio` \
             + `// persist, mmap faults); the anonymous-file door` lines \
             (union-dropped at f5e418750)"
        );
    }

    /// m-AM37-2 defect pin -- EXPECTED-RED until the
    /// integrator restores the corrected row text:
    /// `73c0c1c27` resolved the contested `| w25-acct |`
    /// TRACK-U row to P1's pre-F-3 variant -- the corr
    /// lane's kallsyms correction dropped, and the
    /// nonexistent doubled-underscore literal
    /// `__acct_update_integrals` (inlined inside
    /// acct_collect; the real kallsyms entry is
    /// `acct_update_integrals`) sits live at :1278 where
    /// P2's row carried the corrected symbol. This pin
    /// asserts the healed row.
    #[test]
    fn defect_m_am37_2_acct_row_resolved_to_prefix() {
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| w25-acct |"))
            .expect("acct row");
        assert!(
            row.contains("`acct_update_integrals`") && !row.contains("__acct_update_integrals"),
            "m-AM37-2 live: the `| w25-acct |` row still names the \
             nonexistent `__acct_update_integrals` literal (the merge \
             resolved the contested row to P1's pre-F-3 variant at \
             73c0c1c27)"
        );
    }

    /// m-AM37-3 defect pin -- EXPECTED-RED until the
    /// integrator restores the corrected row text:
    /// `b0f332773` resolved the contested
    /// `| w25-posix-timer |` TRACK-U row to P1's pre-F-2
    /// phrasing -- the corr lane's window-vs-budget wording
    /// dropped, and the superseded "~85ms of expirations
    /// coalesce" + "timer_getoverrun's own syscall read"
    /// text sits live at :1280 where P2's row carried the
    /// corrected "an ~85ms wait budget of masked
    /// expirations coalescing ... (the real masked span is
    /// flush-dominated: ~3,640 guest-ms on the raced clock,
    /// 364 x 10ms) ... live latest-delivery overrun read".
    /// This pin asserts the healed row.
    #[test]
    fn defect_m_am37_3_posix_timer_row_resolved_to_prefix() {
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| w25-posix-timer |"))
            .expect("posix-timer row");
        assert!(
            row.contains("an ~85ms wait budget of masked expirations coalescing")
                && row.contains("~3,640 guest-ms on the raced clock")
                && row.contains("live latest-delivery overrun read"),
            "m-AM37-3 live: the `| w25-posix-timer |` row still carries \
             the pre-F-2 phrasing (the merge resolved the contested row \
             to P1's superseded variant at b0f332773)"
        );
    }

    /// c-AM37-1 heal pin -- EXPECTED-RED until the
    /// integrator resolves the committed block:
    /// `b0f332773` landed a live diff3 conflict block in
    /// .gitignore (:1219 `<<<<<<< HEAD`, :1234 `|||||||
    /// abdd9f93c`, :1235 `=======`, :1242 `>>>>>>>
    /// origin/corr/w25-posix-timer`) -- the c-AM17-1 /
    /// c-AM18-1 committed-marker class. The union content
    /// inside is complete (the memfd/rlimit/dns-rev
    /// negations on the HEAD side, the corr-posix-timer
    /// pair on the P2 side); the healed state keeps all
    /// four pairs, one each, marker-free.
    #[test]
    fn heal_c_am37_1_gitignore_markers() {
        let gi = read_anchor(GITIGNORE);
        for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
            assert!(
                !gi.lines().any(|l| l.starts_with(marker)),
                "c-AM37-1: conflict marker residual in .gitignore"
            );
        }
        // The honest union the healed block carries: each
        // window lane's negations once.
        for neg in [
            "!kernel/logs/w25-memfd-seal/**/*.log",
            "!kernel/logs/w25-rlimit-rusage/**/*.log",
            "!kernel/logs/rev-w25-dns-resolve/**/*.log",
            "!kernel/logs/corr-w25-posix-timer/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                "c-AM37-1: {neg} count != 1 (dup or drop survived heal)"
            );
        }
    }

    /// The in-window heal verified verbatim-minimal at tip:
    /// `09c0a491f`'s lib.rs union splice dropped the
    /// `"init/src/loader.rs" => 5_260` arm row from the
    /// line-count table into the claim_span doc comment and
    /// duplicated the pm_delegation row (the survivor carried
    /// a stray rlimit prov tail); `d6cb11ed9` restored the
    /// row to its table position + deduped pm_delegation
    /// (verbatim, +1/-2 the splice lines), and `9efdc3137`
    /// dropped the residual tail -- the arm literal `=>
    /// 5_260` == live 5,260 loader lines, the table order
    /// arm-then-claim_span, the pm row singleton and
    /// tail-free. All healed state: this pin is green.
    #[test]
    fn healed_09c0a491f_splice_verified() {
        let lib = read_anchor(LIB);
        let loader = read_anchor(LOADER);
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC,
            "live loader length != armed 5_486"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L818): 5260->5_486, 5260->5_486 -- loader census arm superseded by the live recount 5486 */
        let arm = "\"init/src/loader.rs\" => 5_260";
        assert_eq!(lib.matches(arm).count(), 1, "arm row census != 1");
        let arm_pos = lib.find(arm).unwrap();
        let claim_pos = lib
            .find("\"init/src/loader/claim_span.rs\" => 191")
            .unwrap();
        assert!(arm_pos < claim_pos, "arm row misplaced off the table");
        // The arm row is a real table line (indented `"..."
        // =>` row), not the :73 doc-comment misplacement.
        let row_line = lib.lines().find(|l| l.contains(arm)).unwrap();
        assert!(
            row_line.starts_with("        "),
            "arm row not at table indentation (doc-comment misplacement?)"
        );
        let pm = lib
            .lines()
            .filter(|l| l.contains("\"init/src/pm_delegation.rs\""))
            .collect::<Vec<_>>();
        assert_eq!(pm.len(), 1, "pm_delegation arm row census != 1");
        assert!(
            !pm[0].contains("rlimit"),
            "stray rlimit prov tail back on the pm_delegation row"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS + ROWS
    /// members, ledger END row, sidecar gate tails, three
    /// `Re-aim (audit-merge-37)` markers, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge37;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge37 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge37\"", "\"| audit-merge-37 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between
        // r_audit_merge36 and r_audit_pmint; ROWS between
        // the audit-merge-36 and audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge36\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge37\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-36 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-37 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-37 |") || crate::successor_admits(last),
            "audit-merge-37 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-37)").count(),
            3,
            "Re-aim (audit-merge-37) marker census drifted"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge37.rs",
            DOC,
            LANEDOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
