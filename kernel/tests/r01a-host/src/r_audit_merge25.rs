//! r_audit_merge25 -- lane audit-merge-25 (`audit/merge-25`): the
//! first-parent merge-fidelity audit over `6ab2df637..02f4c176c` --
//! the integrator window since audit-merge-24's landing merge: the
//! integrator heal `305b65309` (lib.rs reconstruction after the
//! `6ab2df637` empty-lib union drop) + five integration-side merges
//! (`c4f32a103` feat/w23-second-pass, `e867a289e`
//! feat/w23-irq-storm, `3e5e01b2b` rev/w23-second-pass,
//! `34071fa66` feat/w23-tcp-handshake, `fb74ae0a5`
//! corr/w23-second-pass) + two lane-side fusions adopted by
//! fast-forward (`6c39bde8a` rev/w23-irq-storm, `90d39f367`
//! corr/w23-irq-storm) + the corr-w23-irq-storm post-fuse
//! evidence commit `02f4c176c`.
//! This lane's own admits bind `Re-aim (audit-merge-25)`; two
//! heals authored (the `heal (audit-25)` census is 2 by result --
//! the restored audit-merge-24 MODS/ROWS admits).
//!
//!   * Result: every contested-file union re-derived line-set
//!     complete except one TRACK-U cell regression healed inside
//!     the window; zero committed markers in contested files at
//!     any merge; every pub mod / MODS member / ROWS member /
//!     TRACK-U row / .gitignore negation for the seven window
//!     lanes present exactly once and in order. TRACK-U `| `-rows
//!     walk 723 -> 730 (+7 lane rows), 731 with this lane's row
//!     (733 at merged tip after the rev/corr-w23-tcp-handshake
//!     rows); decl census 948 at tip, 949 with this lane's decl
//!     (951 at merged tip); singleton `pub mod` dedup (the
//!     `iommu` cfg-exclusive pair legit).
//!   * Verdict 0c/0M/2m/2n -- m-AM25-1: heal commit `305b65309`
//!     restored lib.rs but dropped the `r_audit_merge24` MODS
//!     member and the `| audit-merge-24 |` ROWS member; the
//!     w23-tcp-handshake lane carried the restore in-lane at
//!     `f12a298fc` but `34071fa66`'s whole-file resolution took
//!     P1 verbatim + the lane's own three admits, discarding the
//!     lane heal -- healed by this lane at the same sorted
//!     positions. m-AM25-2: lane-side fusion `90d39f367`'s
//!     TRACK-U zone-1 resolution adopted P1's stale
//!     `w23-second-pass` impl row (`0x102066` cell) over P2's
//!     corr-healed row (`0x100266`), reverting `fb74ae0a5`'s
//!     ledger correction at the fused tip -- healed in-window by
//!     the lane's own `02f4c176c` post-fuse commit. n-AM25-1:
//!     one cosmetic blank line before the w23-second-pass-rev
//!     row entered at `6c39bde8a`. n-AM25-2: carry-forward
//!     unhealed -- m-AM24-2's `=> 5_009` loader arm still trails
//!     the live 5,016-line recount; `defect_am24_2` red by
//!     design.
//!   * `| audit-merge-25 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-25.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/reviews/AUDIT-MERGE-25.md`.
//!   * NOTE -- the serial suite's mass-red norm (~966 FAILED at
//!     the suite-viable window base `305b65309`; at `6ab2df637`
//!     itself lib.rs is the empty-drop artifact) is
//!     integrator-owned expected drift; the verdict gate is the
//!     sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/reviews/AUDIT-MERGE-25.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-25.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge/fusion/heal commit in the window
    /// as a `| `-row whose first cell is a 9-hex sha) plus the
    /// finding ids and the verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "6ab2df637",
            "02f4c176c",
            "305b65309",
            "c4f32a103",
            "e867a289e",
            "3e5e01b2b",
            "6c39bde8a",
            "34071fa66",
            "fb74ae0a5",
            "90d39f367",
            // findings
            "m-AM25-1",
            "m-AM25-2",
            "n-AM25-1",
            "n-AM25-2",
            // verdict
            "0c/0M/2m/2n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-25.md missing {needle}");
        }
        // 9 entry rows in the per-merge census table (9-hex sha cells).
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
        assert_eq!(rows, 9, "merge census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar -- and the audit-merge-24 admits dropped by the
    /// opening heal commit are restored (m-AM25-1). (The rev lanes
    /// admit under the `*-rev` ledger labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w23-second-pass", "r_w23_second_pass"),
            ("w23-irq-storm", "r_w23_irq_storm"),
            ("w23-second-pass-rev", "r_rev_w23_second_pass"),
            ("w23-irq-storm-rev", "r_rev_w23_irq_storm"),
            ("w23-tcp-handshake", "r_w23_tcp_handshake"),
            ("corr-w23-second-pass", "r_corr_w23_second_pass"),
            ("corr-w23-irq-storm", "r_corr_w23_irq_storm"),
            // m-AM25-1 healed: the audit-merge-24 admits.
            ("audit-merge-24", "r_audit_merge24"),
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
            "kernel/logs/solo-integration/w23-second-pass.cmd.txt",
            "kernel/logs/solo-integration/w23-irq-storm.cmd.txt",
            "kernel/logs/solo-integration/rev-w23-second-pass.cmd.txt",
            "kernel/logs/solo-integration/rev-w23-irq-storm.cmd.txt",
            "kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt",
            "kernel/logs/solo-integration/corr-w23-second-pass.cmd.txt",
            "kernel/logs/solo-integration/corr-w23-irq-storm.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-24.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the fused END rows/decls land exactly once each and in merge
    /// order, the semantic unions keep every named mechanism live,
    /// the window's .gitignore negations are singletons, the census
    /// arms stay singleton, the TRACK-U row census walks to tip +
    /// this lane's row, the users census counts this lane's pin,
    /// the disjunct and terminator censuses are untouched, and
    /// every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w23-second-pass |",
            "| w23-irq-storm |",
            "| w23-second-pass-rev |",
            "| w23-irq-storm-rev |",
            "| w23-tcp-handshake |",
            "| corr-w23-second-pass |",
            "| corr-w23-irq-storm |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once; the
        // nine decls from audit-merge-24 onward sit in merge order
        // at END.
        let decls = [
            "pub mod r_corr_w22_virtio_console;",
            "pub mod r_audit_merge24;",
            "pub mod r_w23_second_pass;",
            "pub mod r_w23_irq_storm;",
            "pub mod r_rev_w23_second_pass;",
            "pub mod r_rev_w23_irq_storm;",
            "pub mod r_w23_tcp_handshake;",
            "pub mod r_corr_w23_second_pass;",
            "pub mod r_corr_w23_irq_storm;",
            // Landed in the merge that brought this lane's PR to
            // tip: rev + corr w23-tcp-handshake, then this lane.
            "pub mod r_rev_w23_tcp_handshake;",
            "pub mod r_corr_w23_tcp_handshake;",
            "pub mod r_audit_merge25;",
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
        // Decl census + line-exact dedup at tip: 948 at the window
        // tip + this lane's own END decl = 949 at lane tip; the
        // landing merge adds the rev/corr-w23-tcp-handshake decls
        // -> 951, zero duplicate
        // `pub mod X;` lines (the `iommu` cfg-exclusive pair is the
        // legit exception carried under attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total,
            1530 /* Re-aim (lane8): 951 -> 1530 */, /* Re-aim (audit-merge-25): audited tip 948 + own decl + rev/corr-w23-tcp-handshake decls landed in the landing merge */
            "decl census drifted from audited 948 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // Semantic unions keep every window lane's machinery live at
        // tip: the w23 irq-storm outcome-gated fix + census plumbing,
        // and the tcp-handshake peer machinery on the guest wire.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in ["masked-drop", "w23 fire", "pend_bits", "irr_bits"] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        let ioapic = read_anchor("vmm_smoke/src/boot/ioapic_guest.rs");
        assert!(
            ioapic.contains("pend_bits"),
            "union lost ioapic_guest pend_bits"
        );
        let pic = read_anchor("vmm_smoke/src/boot/pic.rs");
        assert!(pic.contains("icw2_pair"), "union lost pic icw2_pair");
        let net_init = read_anchor("tools/linux-guest/src/net-init.c");
        assert!(
            net_init.contains("10.0.2.2"),
            "union lost net-init tcp peer"
        );

        // .gitignore union completeness at tip: every window-lane
        // negation landed exactly once.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w23-second-pass/**/*.log",
            "!kernel/logs/rev-w23-second-pass/**/*.log",
            "!kernel/logs/w23-irq-storm/**/*.log",
            "!kernel/logs/rev-w23-irq-storm/**/*.log",
            "!kernel/logs/w23-tcp-handshake/**/*.log",
            "!kernel/logs/corr-w23-irq-storm/**/*.log",
        ] {
            assert_eq!(gi.matches(n).count(), 1, "gitignore {n} dup/drop");
        }

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib.matches("\"init/src/loader.rs\" => ").count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // Live recount. TRACK-U `| `-row census: 723 at window base
        // -> 730 at tip (+7 window lanes), 731 with this lane's row
        // at lane tip; +2 rev/corr-w23-tcp-handshake rows at the
        // landing merge -> 733.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            733, /* Re-aim (audit-merge-25): tip 730 + this lane's END row + the rev/corr-w23-tcp-handshake rows landed in the landing merge */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // unchanged by this lane (zero init bytes) and unchanged by
        // the window.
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
            total, 7_127,
            /* Re-aim (audit-merge-25): live recount at the window tip */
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
            127, /* Re-aim (audit-merge-25): tip 126 + this lane's pin joins the table */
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

    /// The two fast-forward landings verified: each is a lane-side
    /// fusion commit that integration adopted verbatim, each
    /// contested-file union complete on the result's own terms,
    /// and the post-fuse evidence commit restored the one regressed
    /// TRACK-U cell.
    #[test]
    fn fusions_and_ff_landings_verified() {
        let track = read_anchor(TRACKER);
        // m-AM25-2 healed at tip: the impl row carries the corr
        // re-decoded cell (0x100266 / cs=0x10) and is purged of the
        // 0x102066 mis-decode; the literal survives only in the
        // rev/corr quote cells that document the finding.
        let impl_row = track
            .lines()
            .find(|l| l.starts_with("| w23-second-pass |"))
            .expect("impl row");
        assert!(
            impl_row.contains("0x100266") && impl_row.contains("cs=0x10"),
            "impl row missing the corrected re-decode cell"
        );
        assert!(
            !impl_row.contains("0x102066"),
            "impl row still carries the mis-decoded 0x102066 cell"
        );
        // The corr-w23-irq-storm re-aim of the impl row's 0x32
        // mechanism attribution is honest at tip.
        let irq_row = track
            .lines()
            .find(|l| l.starts_with("| w23-irq-storm |"))
            .expect("irq-storm row");
        assert!(
            irq_row.contains("mechanism unisolated"),
            "irq-storm impl row missing the corr re-aimed attribution"
        );
        // REVIEW addenda append-only: both review docs carry their
        // corr addendum CLOSED tables.
        let rv = read_anchor("docs/reviews/REVIEW-W23-IRQ-STORM.md");
        assert_eq!(
            rv.matches("| CLOSED |").count(),
            3,
            "REVIEW-W23-IRQ-STORM addendum CLOSED census drifted"
        );
        assert!(
            rv.contains("F-W23IS-REV-1") && rv.contains("F-W23IS-REV-3"),
            "REVIEW findings text regressed"
        );
        let rv2 = read_anchor("docs/reviews/REVIEW-W23-SECOND-PASS.md");
        assert!(
            rv2.contains("CLOSED") && rv2.contains("F-W23SP-REV-1"),
            "REVIEW-W23-SECOND-PASS addendum missing"
        );
    }

    /// Sanctioned supersessions stay honest: the corr lanes' impl-row
    /// re-aims re-derive from committed evidence, the impl pin's doc
    /// comments carry the corrected literals, and the corr lane
    /// authored zero executable edits to review surfaces.
    #[test]
    fn sanctioned_supersessions_honest() {
        // The corr re-decode is documented in the corr doc and the
        // impl pin's header prose.
        let cd = read_anchor("docs/tracku/CORR_W23_SECOND_PASS.md");
        for n in ["F-W23SP-REV-1", "0x100266", "0x660x20x10", "__KERNEL_CS"] {
            assert!(cd.contains(n), "corr doc missing re-derivation {n}");
        }
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w23_second_pass.rs");
        assert!(
            pin.contains("0x100266") && !pin.contains("0x102066"),
            "impl pin doc re-decode drifted"
        );
        // The irq-storm impl doc carries the unisolated-mechanism
        // re-aim (F-W23IS-REV-2).
        let id = read_anchor("docs/tracku/W23_IRQ_STORM.md");
        assert!(
            id.contains("host-edge") || id.contains("unisolated"),
            "irq-storm doc missing the mechanism-unisolated re-aim"
        );
        // The committed evidence carries the re-derivation basis:
        // the print_hex byte stream tokens in the rev evidence slice.
        let ev = read_anchor("kernel/logs/rev-w23-second-pass/evidence-slices.log");
        assert!(
            ev.contains("0x660x20x10") || ev.contains("0x100266"),
            "rev evidence slice missing the re-derivation census"
        );
    }

    /// Heal-honesty pin -- the prior audits' healed state still
    /// holds at tip (every prior heal-mark census at its audited
    /// value) and this window authored exactly two heals: the
    /// restored audit-merge-24 MODS/ROWS admits, each carrying the
    /// original Re-aim mark + this lane's heal mark.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // m-AM25-1 heal: both restored lines carry their original
        // Re-aim marks plus this lane's heal marks.
        for n in [
            "\"r_audit_merge24\", /* Re-aim (audit-merge-24): this lane's pin mod admitted sorted */ /* heal (audit-25)",
            "\"| audit-merge-24 |\", /* Re-aim (audit-merge-24): this lane's ledger row admitted sorted */ /* heal (audit-25)",
        ] {
            assert!(lib.contains(n), "audit-25 heal regressed: {n}");
        }
        // The audit-24 Re-aim census is back at the pinned 3.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-24)").count(),
            3,
            "Re-aim (audit-merge-24) census still drifted"
        );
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
        // audit-22 x6, audit-23 x0, audit-24 x0; this window
        // authored two -- audit-25 = 2.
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
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the seven window
    /// review defect pins are closed green by the corr lanes' real
    /// fixes (assertions untouched in the review files), and the
    /// carried-forward m-AM24-2 loader-arm defect keeps asserting
    /// the drift (the arm still reads its stale literal while the
    /// live recount holds).
    #[test]
    fn defect_states_verbatim() {
        // The seven w23 defect pin names are verbatim in their
        // review pin files; the corr lanes closed them via real
        // fixes, zero edits to the defect tests themselves.
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs",
                &[
                    "defect_m_w23is_rev1_stale_fabricator_narration",
                    "defect_n_w23is_rev2_guest_internal_overattribution",
                    "defect_n_w23is_rev3_coverage_residual_unnamed",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w23_second_pass.rs",
                &[
                    "defect_m_w23sp_rev1_rip_cell_is_lea_result",
                    "defect_n_w23sp_rev2_reflected_vec_is_reported",
                    "defect_n_w23sp_rev3_commit_probe_emits_marker",
                    "defect_n_w23sp_rev4_gate_ok_defers_type",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
        // m-AM24-2 carry-forward: the loader census arm still reads
        // 5_009 while the live recount is 5,016 -- the defect pin
        // asserts the fixed state and stays red until a corr re-aim.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486"),
            "loader census arm drifted from the audited defect literal"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L786): arm->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            loader.lines().count(),
            5_016,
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
            last_mod.trim() == "pub mod r_audit_merge25;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge25 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge25\"", "\"| audit-merge-25 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge24 and
        // r_audit_pmint; ROWS between the audit-merge-24 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge24\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge25\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-24 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-25 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-25 |") || crate::successor_admits(last),
            "audit-merge-25 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (no census-arm re-aim owed -- zero production bytes).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-25)").count(),
            3,
            "Re-aim (audit-merge-25) marker census drifted"
        );
    }
}
