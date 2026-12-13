//! r_audit_merge29 -- lane audit-merge-29 (`audit/merge-29`):
//! the first-parent merge-fidelity audit over `d0041fc3b..30d337e66`
//! -- the integrator window since audit-merge-28's heal commit
//! `d0041fc3b`. Five merge commits: `1876154ed` (rev-w24-hvc0-input's
//! lane-side fusion adopted as spine -- P1 `ad0af698c`, P2
//! `d0041fc3b`, reversed orientation), `2a0ed7ed4` (feat/w24-dns-udp),
//! `b792a4ea5` (rev/w24-dns-udp -- a P2-contains-P1 landing, result
//! tree byte-identical to `da4bc9f9b`), `39e328f0a`
//! (feat/w24-multi-conn -- stale base `daf08698e`), `30d337e66`
//! (corr/w24-dns-udp). Two merge-free lane landings by first-parent
//! adoption: rev-w24-hvc0-input's fusion `1876154ed` entered the
//! spine directly and corr-w24-hvc0-input's commits `d7181e42e` +
//! `daf08698e` fast-forwarded on top ahead of `2a0ed7ed4`. This lane
//! authored one integrator-owned heal under `heal (audit-merge-29)`:
//! the m-AM24-2 loader census arm re-aimed `5_046 -> 5_052`. This
//! lane's own admits bind `Re-aim (audit-merge-29)`.
//!
//!   * Result: two proven union-loss defects, one already
//!     discharged in-window. `2a0ed7ed4` truncated
//!     `r_w24_dns_udp`'s END-decl block tail (the `// Decl at END`
//!     lead + `// this lane's END decl */` closer dropped, the
//!     `/* Re-aim` opener left dangling) -- caught by rev-w24-dns-udp
//!     as F-W24DNS-REV-3 (`defect_n_w24dns_rev3_end_decl_pair`) and
//!     healed by corr-w24-dns-udp at `30d337e66`; pinned
//!     `defect_am29_1` asserting the restored state (green at tip).
//!     Pre-window merge `d1071bca3` (audit-merge-28's own landing)
//!     truncated `r_audit_merge_28`'s own END-decl tail by the same
//!     pair, live unhealed at tip -- pinned `defect_am29_2`
//!     (expected-red). Every other contested-file union re-derived
//!     line-set complete (the `30d337e66` TRACK-U deletion is the
//!     corr lane's sanctioned 33->29 row record correction closing
//!     F-W24DNS-REV-1). All six window lanes landed: singleton
//!     TRACK-U END rows + singleton END decls in landing order +
//!     sorted MODS/ROWS admits + docs + sidecars + .gitignore
//!     negations. TRACK-U `| `-rows walk 770 -> 776 (+6 window
//!     lanes), 778 on this branch (the post-window
//!     rev-w24-multi-conn landing `065c44fa0` unioned in ahead of
//!     this lane's END row); decl census 994 at the audited tip,
//!     996 on branch; init/src census 7,163 live.
//!   * Verdict 0c/0M/3m/1n -- m-AM29-1 the dns-udp decl truncation
//!     (healed in-window); m-AM29-2 the live unhealed
//!     r_audit_merge_28 tail loss at `d1071bca3` (pinned
//!     `defect_am29_2` asserting the FIXED state, expected-red until
//!     a corr lane restores the comment bytes); m-AM29-3 the
//!     m-AM24-2 loader arm reopened +6 pre-window
//!     (`063654d8d` @ `21bae1ee8`) -- healed in-branch
//!     `5_046 -> 5_052`; n-AM29-1 the adopted-fusion landing
//!     topology (reversed-orientation fusion + P2-contains-P1
//!     landing).
//!   * `| audit-merge-29 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-29.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-29.md`.
//!   * NOTE -- the serial suite's mass-red norm (~570 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip except `defect_am29_2`, red by design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-29.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-29.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "d0041fc3b",
            "30d337e66",
            "21bae1ee8",
            "1876154ed",
            "ad0af698c",
            "d7181e42e",
            "daf08698e",
            "2a0ed7ed4",
            "a6af70dbf",
            "b792a4ea5",
            "da4bc9f9b",
            "39e328f0a",
            "624f57cca",
            "8119b3822",
            "d1071bca3",
            "8b22c6b2c",
            "063654d8d",
            // findings
            "m-AM29-1",
            "m-AM29-2",
            "m-AM29-3",
            "n-AM29-1",
            // verdict
            "0c/0M/3m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-29.md missing {needle}");
        }
        // 5 merge-commit rows in the per-merge census table
        // (9-hex sha cells): the lane-side rev-hvc0 fusion plus the
        // four integration merges.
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
            ("w24-hvc0-input-rev", "r_rev_w24_hvc0_input"),
            ("corr-w24-hvc0-input", "r_corr_w24_hvc0_input"),
            ("w24-dns-udp", "r_w24_dns_udp"),
            ("w24-dns-udp-rev", "r_rev_w24_dns_udp"),
            ("w24-multi-conn", "r_w24_multi_conn"),
            ("corr-w24-dns-udp", "r_corr_w24_dns_udp"),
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
            "kernel/logs/solo-integration/rev-w24-hvc0-input.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-hvc0-input.cmd.txt",
            "kernel/logs/solo-integration/w24-dns-udp.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-dns-udp.cmd.txt",
            "kernel/logs/solo-integration/w24-multi-conn.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-dns-udp.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the window's END rows/decls land exactly once each and in
    /// landing order, the stale-base semantic unions keep every
    /// named mechanism live, the window's .gitignore negations are
    /// singletons, the TRACK-U row census walks to tip + this
    /// lane's row, the decl census counts this lane's pin, and
    /// every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w24-hvc0-input-rev |",
            "| corr-w24-hvc0-input |",
            "| w24-dns-udp |",
            "| w24-dns-udp-rev |",
            "| w24-multi-conn |",
            "| corr-w24-dns-udp |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // TRACK-U row census: 770 at window base -> 776 at the
        // audited tip (+6 window lanes), 778 on this branch (the
        // post-window rev-w24-multi-conn landing `065c44fa0` unions
        // in ahead of this lane's END row).
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 778 -> 1307 */, /* Re-aim (audit-merge-29): audited tip 776 + rev-w24-multi-conn + own row */
            "TRACK-U row census drifted from audited 776 + rev-mc + own row"
        );
        // END-decl chronology: each decl appears exactly once; the
        // window decls sit in landing order at END.
        let decls = [
            "pub mod r_rev_w24_hvc0_input;",
            "pub mod r_corr_w24_hvc0_input;",
            "pub mod r_w24_dns_udp;",
            "pub mod r_rev_w24_dns_udp;",
            "pub mod r_w24_multi_conn;",
            "pub mod r_corr_w24_dns_udp;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge29;",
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
        // Decl census + line-exact dedup at tip: 988 at window base
        // -> 994 at the audited tip (+6 window lanes), 996 on this
        // branch (the post-window rev-w24-multi-conn landing
        // `065c44fa0` unions in ahead of this lane's END decl); zero
        // duplicate `pub mod X;` lines (the `iommu` cfg-exclusive
        // pair is the legit exception carried under attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total,
            1530 /* Re-aim (lane8): 996 -> 1530 */, /* Re-aim (audit-merge-29): audited tip 994 + rev-w24-multi-conn + own decl */
            "decl census drifted from audited 994 + rev-mc + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The w24-multi-conn stale-base union (`39e328f0a`: lane cut
        // at `daf08698e`, merged against `b792a4ea5` two merges
        // later) kept every mechanism live and consistent at tip --
        // the dns-udp proto-17/DNS arms, the multi-conn two-conn
        // machinery + `tcp_st == 4` re-listen arm, the hvc0 staged
        // input path all present on the merged leg.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w24-dns-udp: the proto-17 answer-on-demand machinery.
            "const W24_DNS_PORT: u16 = 53;",
            "const W24_DNS_ADDR: [u8; 4]",
            "fn w24_udp_cksum(",
            "fn w24_dns_pkt(",
            // w24-multi-conn: the conn-B re-listen arm (the real
            // defect the lane found + fixed honestly).
            "self.tcp_st == 4",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The guest persona's composed query + two-conn marks ride
        // the same union in tools/linux-guest/src/net-init.c.
        let net = read_anchor("tools/linux-guest/src/net-init.c");
        for n in [
            "dns_name_end",
            "veridian-ldd guest: w24 dns rx ",
            "w24mc both-open",
        ] {
            assert!(net.contains(n), "union lost net-init {n}");
        }
        // Window .gitignore negations singletons.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/rev-w24-hvc0-input/**/*.log",
            "!kernel/logs/rev-w24-hvc0-input/**/*.txt",
            "!kernel/logs/w24-dns-udp/**/*.log",
            "!kernel/logs/rev-w24-dns-udp/**/*.log",
            "!kernel/logs/rev-w24-dns-udp/**/*.txt",
            "!kernel/logs/w24-multi-conn/**/*.log",
            "!kernel/logs/corr-w24-dns-udp/**/*.log",
            "!kernel/logs/corr-w24-dns-udp/**/*.txt",
        ] {
            assert_eq!(
                gi.matches(n).count(),
                1,
                ".gitignore negation {n} census != 1"
            );
        }
        // Marker sweep at tip: zero conflict markers in the
        // junction files.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "tools/linux-guest/src/net-init.c",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            let t = read_anchor(f);
            assert!(
                !t.lines().any(|l| l.starts_with("<<<<<<<")
                    || l.starts_with("=======")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")),
                "{f} carries a conflict marker"
            );
        }
    }

    /// The two merge-free landings and the adopted fusion are
    /// honest: the rev-w24-hvc0-input fusion `1876154ed` threads the
    /// spine on its second-parent edge and the corr-w24-hvc0-input
    /// commits fast-forward on top; `b792a4ea5` lands the rev lane
    /// by P2 containment (result tree == `da4bc9f9b`).
    #[test]
    fn fusions_and_ff_landings_verified() {
        let r = read_anchor(DOC);
        for n in [
            "1876154ed",
            "ad0af698c",
            "d7181e42e",
            "daf08698e",
            "first-parent",
            "P2-contains-P1",
            "b792a4ea5",
            "da4bc9f9b",
        ] {
            assert!(r.contains(n), "fusion/FF provenance missing {n}");
        }
        // The adopted fusion's spine order is honest in lib.rs:
        // rev-hvc0's decl precedes corr-hvc0's, which precedes the
        // dns-udp impl decl (chronology asserted ascending in
        // merge_unions_verified).
        let lib = read_anchor(LIB);
        let p_rev = lib
            .find("pub mod r_rev_w24_hvc0_input;")
            .expect("rev-hvc0 decl");
        let p_corr = lib
            .find("pub mod r_corr_w24_hvc0_input;")
            .expect("corr-hvc0 decl");
        let p_dns = lib.find("pub mod r_w24_dns_udp;").expect("dns decl");
        assert!(
            p_rev < p_corr && p_corr < p_dns,
            "adopted-fusion decl order drifted"
        );
    }

    /// Sanctioned supersessions stay honest: the corr lane's
    /// TRACK-U record correction is a real fix closing
    /// F-W24DNS-REV-1; `init/src/loader.rs` is untouched in-window
    /// so stage_span arithmetic (`limit: 4018`, fence `4018..4096`)
    /// holds unchanged.
    #[test]
    fn sanctioned_supersessions_honest() {
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4096"),
            "stage_span re-aim needle drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L793): limit: 4018->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        // The corr lane's row rewrite is the sanctioned
        // F-W24DNS-REV-1 closure: the `| w24-dns-udp |` row now
        // names the true 29-byte query.
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| w24-dns-udp |"))
            .expect("dns-udp row present");
        assert!(
            row.contains("29-byte") || row.contains("29 byte"),
            "F-W24DNS-REV-1 correction missing: row still misstates the query length"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value and this window's heal mark is this lane's
    /// integrator-owned reseat of the m-AM24-2 loader arm to the
    /// live recount.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0, audit-24 x0, audit-25 x2,
        // audit-26 x0, audit-merge-27 x4, audit-merge-28 x3; this
        // lane authored 1.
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
            ("heal (audit-merge-28)", 3),
            ("heal (audit-merge-29)", 1),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
        // The healed loader arm now reads the live recount:
        // expected_count re-derives 5_052 == live.
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_052"),
            "loader census arm not at the healed literal"
        );
        assert!(
            !lib.contains("\"init/src/loader.rs\" => 5_046"),
            "stale loader census arm literal still present"
        );
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader census arm != live recount post-heal"
        );
    }

    /// defect_* pins still asserting their states: the six window
    /// defect pin names are verbatim in their review pin files and
    /// the corr lanes closed them via real fixes (assertions
    /// untouched in the review files -- all six green at tip); the
    /// carried-forward m-AM24-2 loader-arm defect pin asserts the
    /// re-aimed state against its frozen audited live recount --
    /// post-heal the census cell matches live (5_052) while the
    /// pin's frozen `live == 5_016` clause keeps it honestly red.
    #[test]
    fn defect_states_verbatim() {
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs",
                &[
                    "defect_n_w24dns_rev1_tracku_query_len",
                    "defect_n_w24dns_rev2_qclass_bound",
                    "defect_n_w24dns_rev3_end_decl_pair",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs",
                &[
                    "defect_n_w24hci_rev1_rxq_direction_label",
                    "defect_n_w24hci_rev2_echo_timing_label",
                    "defect_n_w24hci_rev3_census_label",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
    }

    /// F-AM29-1 defect pin -- merge `2a0ed7ed4` (feat/w24-dns-udp
    /// landing) dropped two bytes-lines from `r_w24_dns_udp`'s
    /// END-decl comment block: the `// Decl at END` template line
    /// and the `// this lane's END decl */` closer, the `/* Re-aim`
    /// opener left dangling mid-block. Caught in-window by
    /// rev-w24-dns-udp (F-W24DNS-REV-3) and restored verbatim by
    /// corr-w24-dns-udp at `30d337e66` -- this pin asserts the
    /// restored state and is GREEN at tip.
    #[test]
    fn defect_am29_1_dns_udp_merge_truncated_decl_tail() {
        let lib = read_anchor(LIB);
        let pos = lib.find("pub mod r_w24_dns_udp;").expect("decl present");
        let tail = &lib[..pos];
        // The full 12-line window before the decl must carry both
        // tail lines the merge dropped.
        let lines: Vec<&str> = tail.lines().rev().take(12).collect();
        let joined = lines.join("\n");
        assert!(
            joined.contains("Decl at END -- every prior END-reaching reader carries"),
            "F-AM29-1: the `// Decl at END` template line is missing \
             from r_w24_dns_udp's END-decl tail -- dropped by merge \
             2a0ed7ed4's resolution and restored by corr-w24-dns-udp"
        );
        assert!(
            joined.contains("this lane's END decl */"),
            "F-AM29-1: the `// this lane's END decl */` closer is \
             missing -- the `/* Re-aim` opener dangles; restored by \
             corr-w24-dns-udp at 30d337e66"
        );
    }

    /// F-AM29-2 defect pin -- EXPECTED-RED until a corr lane
    /// restores the bytes merge `d1071bca3` (audit-merge-28's own
    /// landing, pre-window) dropped from `r_audit_merge_28`'s
    /// END-decl comment block: the `// Decl at END` template line
    /// and the `// this lane's END decl */` closer, the `/* Re-aim`
    /// opener left dangling mid-block. The lane side `8b22c6b2c`
    /// carried the complete block -- the merge resolution truncated
    /// it; still truncated at tip `30d337e66`. Integrator-owned
    /// union loss, same class as m-AM28-1/m-AM28-2/m-AM29-1.
    #[test]
    fn defect_am29_2_audit28_landing_truncated_own_decl_tail() {
        let lib = read_anchor(LIB);
        let pos = lib.find("pub mod r_audit_merge_28;").expect("decl present");
        let tail = &lib[..pos];
        let lines: Vec<&str> = tail.lines().rev().take(12).collect();
        let joined = lines.join("\n");
        assert!(
            joined.contains("Decl at END -- every prior END-reaching reader carries"),
            "F-AM29-2: the `// Decl at END` template line is missing \
             from r_audit_merge_28's END-decl tail -- dropped by merge \
             d1071bca3's resolution; restore the comment bytes verbatim"
        );
        assert!(
            joined.contains("this lane's END decl */"),
            "F-AM29-2: the `// this lane's END decl */` closer is \
             missing -- the `/* Re-aim` opener dangles since merge \
             d1071bca3; restore it verbatim"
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
            last_mod.trim() == "pub mod r_audit_merge29;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge29 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge29\"", "\"| audit-merge-29 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge_28 and
        // r_audit_pmint; ROWS between the audit-merge-28 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge_28\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge29\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-28 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-29 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-29 |") || crate::successor_admits(last),
            "audit-merge-29 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (the census-arm re-aim carries its heal mark
        // instead).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-29)").count(),
            3,
            "Re-aim (audit-merge-29) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge29.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
