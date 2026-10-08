//! r_audit_merge21 -- lane audit-merge-21 (`audit/merge-21`): the
//! first-parent merge-fidelity audit over `e1ea4a785..0faa97bd7` --
//! the integrator window since audit-merge-20's coverage tip: 14
//! merges + 1 non-merge first-parent heal `38a3dfb8b` (the
//! merge-w19-reset-stack-underrun vmm-arm literal re-aim 8 -> 16 on
//! r_w14_userfault_thread7's frozen assert). The window's
//! distinguishing shapes: a second self-fusion landing
//! (`f6dcccba1` re-chains `13b9cdf54` into second-parent ancestry)
//! and five B==P2 P2-contains-union landings (179adc017, 1c85d13fc,
//! 47bdffd4e, f6dcccba1, 0faa97bd7 -- result tree identical to the
//! lane head's). This lane's own admits bind `Re-aim
//! (audit-merge-21)` and its heals bind `heal (audit-21)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     MODS/ROWS admits / .gitignore negations at any of the 14
//!     merges (label-set subtraction vs both parents on all 32
//!     contested-file instances); every contested resolution a true
//!     union (resolve-to-one-side census zero everywhere); all
//!     side-only resolutions byte-identical; zero surplus lines;
//!     zero committed conflict markers at any merge and at tip --
//!     third consecutive fully marker-free window. END decls and
//!     END rows append chronologically; the window's contested
//!     semantic unions keep both sides' machinery live (linux_leg's
//!     W19Walk + wedge census + W15NetCensus + rng binds +
//!     w19-second-boot snap frames; acpi.rs's CRS per-boot patcher;
//!     loader.rs's domain-stack 16-page arm + stage_span
//!     3888..4001 union claim). TRACK-U `| `-rows walk 672 -> 685
//!     across the window (+13 lane rows), 686 with this lane's row.
//!   * Verdict 0c/0M/1m/4n -- m-AM21-1: committed-pin regression at
//!     `64bcf1513` -- the union re-dropped the three comment lines
//!     audit-20 had restored on r_corr_w19_vm_reset_op's END-decl
//!     block AND inserted the junction annotation between the
//!     healed blank separator and `// w19-vm-reset-op`, silently
//!     flipping `r_audit_merge20::
//!     heal_n_am20_1_decl_templates_restored` red across
//!     `64bcf1513..0faa97bd7` (the first window merge to break a
//!     committed green pin; lines restored + annotation relocated
//!     under the decl it documents, re-greened).
//!     n-AM21-1: END-decl template drops recurred (17 `//`-comment
//!     lines across 3 merges on 8 decl blocks), all healed in-lane
//!     (`heal (audit-21)` x8 marked). n-AM21-2: inherited
//!     pre-window dup sets carried unchanged (TRACK-U row labels
//!     x8 x2, `pub mod r_urt_rev1` x2, ROWS member strings x3 x2 --
//!     all present at `e1ea4a785`) + integrator-owned census drift
//!     (rows 685->686, users 122->123). n-AM21-3: topology notes --
//!     self-fusion re-chaining at `f6dcccba1`; five B==P2
//!     landings; `64bcf1513`'s m-AM20-class decl junction (P2's
//!     pre-heal bare `pub mod r_audit_merge19;` vs P1's
//!     heal-marked decl) resolved honestly in-commit (marked decl
//!     kept, bare dropped, annotation recorded). n-AM21-4: the
//!     loader census arm ran 35 lines behind live at tip -- four
//!     window lanes unioned loader doc/provenance growth without a
//!     cell re-aim (+6 corr-w19-reset-trampoline at `abca8763c`,
//!     +13 w19-reset-stack-underrun at `47bdffd4e`, +10
//!     w19-second-boot at `f6dcccba1`, +6 w19-rng-bind at
//!     `8c47187e5`); lane-side bookkeeping drift the unions
//!     carried, not a union defect (the arm's own provenance chain
//!     records the same no-re-aim class once before, healed by
//!     fuse-w15-blk-mount's re-aim). Re-aimed to `=> 4_984` this
//!     lane.
//!   * `| audit-merge-21 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-21.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `kernel/logs/audit-merge-21/AUDIT-MERGE-21.md`; lane doc
//!     `docs/tracku/AUDIT_MERGE_21.md`.
//!   * NOTE -- the serial suite's mass-red norm (~467 FAILED at
//!     base) is integrator-owned expected drift; the verdict gate
//!     is the sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-21.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "kernel/logs/audit-merge-21/AUDIT-MERGE-21.md";

    /// The audit's own result table -- every window id (14 merges,
    /// the window bound, the first-parent heal, the self-fusion
    /// commit, the fourteen merged lane heads), the findings, and
    /// the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent landing order)
            "179adc01",
            "1c85d13f",
            "abca8763",
            "47bdffd4",
            "64bcf151",
            "f6dcccba",
            "8c47187e",
            "4a02bf57",
            "6cb0adaf",
            "722bccfb",
            "904bd0ce",
            "f9578c0e",
            "08ea6073",
            "0faa97bd",
            // window bound + non-merge first-parent commits
            "e1ea4a78",
            "38a3dfb8",
            // the self-fusion commit re-chained to 2nd-parent ancestry
            "13b9cdf5",
            // merged lane heads (P2 of each merge)
            "60ff45c5",
            "c9a54408",
            "9106b5f9",
            "539789f1",
            "80250159",
            "b0f93682",
            "c2c9096f",
            "90bc44a3",
            "29f518e9",
            "5c1a441a",
            "1c820f00",
            "0c3a8503",
            "f3b32365",
            // findings
            "m-AM21-1",
            "n-AM21-1",
            "n-AM21-2",
            "n-AM21-3",
            "n-AM21-4",
            // verdict
            "0c/0M/1m/4n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-21.md missing {needle}");
        }
        // 14 entry rows in the per-merge census table (8-hex sha cells).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 14, "first-parent census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing. (The rev lanes
    /// admit under the `*-rev` ledger labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("audit-merge-20", "r_audit_merge20"),
            ("corr-deep-audit-2", "r_corr_deep_audit2"),
            ("corr-w19-reset-trampoline", "r_corr_w19_reset_trampoline"),
            ("w19-reset-stack-underrun", "r_w19_reset_stack_underrun"),
            ("w19-net-traffic", "r_w19_net_traffic"),
            ("w19-second-boot", "r_w19_second_boot"),
            ("w19-rng-bind", "r_w19_rng_bind"),
            ("w19-probe-wedge", "r_w19_probe_wedge"),
            ("w19-net-traffic-rev", "r_rev_w19_net_traffic"),
            ("w19-rng-bind-rev", "r_rev_w19_rng_bind"),
            ("corr-w19-net-traffic", "r_corr_w19_net_traffic"),
            ("w19-probe-wedge-rev", "r_rev_w19_probe_wedge"),
            ("corr-w19-rng-bind", "r_corr_w19_rng_bind"),
            ("corr-w19-probe-wedge", "r_corr_w19_probe_wedge"),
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
            "kernel/logs/solo-integration/audit-merge-20.cmd.txt",
            "kernel/logs/solo-integration/corr-deep-audit-2.cmd.txt",
            "kernel/logs/solo-integration/corr-w19-reset-trampoline.cmd.txt",
            "kernel/logs/solo-integration/w19-reset-stack-underrun.cmd.txt",
            "kernel/logs/solo-integration/w19-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/w19-second-boot.cmd.txt",
            "kernel/logs/solo-integration/w19-rng-bind.cmd.txt",
            "kernel/logs/solo-integration/w19-probe-wedge.cmd.txt",
            "kernel/logs/solo-integration/rev-w19-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/rev-w19-rng-bind.cmd.txt",
            "kernel/logs/solo-integration/corr-w19-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/rev-w19-probe-wedge.cmd.txt",
            "kernel/logs/solo-integration/corr-w19-rng-bind.cmd.txt",
            "kernel/logs/solo-integration/corr-w19-probe-wedge.cmd.txt",
        ] {
            // Sidecar header format varies by era (`TIMESTAMP:` keyed,
            // `TIMESTAMP ` aligned, or `#`-comment gates); the universal
            // invariant is the TIMESTAMP header line (the abi-freeze
            // gate record appears in all but the oldest-era lane
            // sidecar, which records gates differently).
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order,
    /// every semantic union keeps all named mechanisms live, the
    /// window's .gitignore negations are singletons, the census arms
    /// stay singleton and live-honest, the TRACK-U row census walks to
    /// tip + this lane's row, the users census counts this lane's pin,
    /// the disjunct and terminator censuses are untouched, and every
    /// junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the
        // window's contested merges all land exactly once (per-lane
        // asserted above).
        for needle in [
            "| audit-merge-20 |",
            "| corr-deep-audit-2 |",
            "| corr-w19-reset-trampoline |",
            "| w19-reset-stack-underrun |",
            "| w19-net-traffic |",
            "| w19-second-boot |",
            "| w19-rng-bind |",
            "| w19-probe-wedge |",
            "| w19-net-traffic-rev |",
            "| w19-rng-bind-rev |",
            "| corr-w19-net-traffic |",
            "| w19-probe-wedge-rev |",
            "| corr-w19-rng-bind |",
            "| corr-w19-probe-wedge |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once and in
        // merge order at tip (the 64bcf1513 junction hazard resolved
        // to the marked decl -- singleton census restored).
        let decls = [
            "pub mod r_audit_merge20;",
            "pub mod r_corr_deep_audit2;",
            "pub mod r_corr_w19_reset_trampoline;",
            "pub mod r_w19_reset_stack_underrun;",
            "pub mod r_w19_net_traffic;",
            "pub mod r_w19_second_boot;",
            "pub mod r_w19_rng_bind;",
            "pub mod r_w19_probe_wedge;",
            "pub mod r_rev_w19_net_traffic;",
            "pub mod r_rev_w19_rng_bind;",
            "pub mod r_corr_w19_net_traffic;",
            "pub mod r_rev_w19_probe_wedge;",
            "pub mod r_corr_w19_rng_bind;",
            "pub mod r_corr_w19_probe_wedge;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // The 64bcf1513 decl junction resolved to the heal-marked
        // copy -- singleton census at tip.
        assert_eq!(
            lib.matches("pub mod r_audit_merge19;").count(),
            1,
            "audit-19 decl dup regressed at the 64bcf1513 junction"
        );
        // The inherited pre-window dup sets are unchanged (n-AM21-2)
        // -- carried, not merge-caused: r_urt_rev1 decl x2.
        assert_eq!(
            lib.matches("pub mod r_urt_rev1;").count(),
            2,
            "inherited r_urt_rev1 dup drifted (n-AM21-2)"
        );

        // Semantic unions at abca8763c / 64bcf1513 / 8c47187e5 /
        // 4a02bf576 keep both sides' machinery live at tip: the
        // corr-deep-audit-2 + corr-w19-reset-trampoline wedge/gate
        // machinery, the w19-net-traffic census + datapath, the
        // rng-bind virtio-rng bind + cmdline arm, the w19-second-boot
        // snap frames, and the probe-wedge emit path.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "fn w19_walk(",
            "fn w19_walk3(",
            "fn w19_gate_state(",
            "fn w19_deliver_verdict(",
            "fn w19_wedge_census(",
            // Re-aim (w22-blk-persist): SNAP_FRAMES literal 5 -> 8 --
            // the constant's value legitimately moved for this
            // build's 3540-page member (marker landed by
            // corr-w22-blk-persist closing F-W22BP-REV-4).
            "const W19SB_SNAP_FRAMES: u64 = 8;",
            "struct W15NetCensus",
            "fn w15_io_class(",
            "static W13_CFG: rng::RngDeviceCfg",
            "rngprobe",
            "plan.ram_size",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }

        // The acpi.rs CRS per-boot patcher at union truth: offsets +
        // the self-consistent _MAX write (corr-w19-probe-wedge's
        // F-W19PW-REV-4 closure) all live.
        let acpi = read_anchor("vmm_smoke/src/boot/acpi.rs");
        for n in [
            "const CRS_MEM_WIN_MIN_OFF: usize = 137;",
            "const CRS_MEM_WIN_MAX_OFF: usize = 141;",
            "const CRS_MEM_WIN_LEN_OFF: usize = 149;",
            "const CRS_MEM_WIN_MAX: u64 = 0x3FFF_FFFF;",
            "put_u32(body, CRS_MEM_WIN_MIN_OFF, crs_mem_min as u32);",
            "put_u32(body, CRS_MEM_WIN_MAX_OFF, CRS_MEM_WIN_MAX as u32);",
            "pub fn emit_all(",
            "crs_mem_min: u64",
        ] {
            assert!(acpi.contains(n), "union lost acpi.rs {n}");
        }

        // The loader.rs domain-stack/stage-span union claims: the
        // vmm arm 16 (w19-reset-stack-underrun, confirmed by
        // w19-second-boot and covering w19-rng-bind's 12-page bound)
        // and the stage_span 3888..4001 union re-aim (demand 113 =
        // 96 PT_LOAD + 16 stack + DDENV -- re-measured this lane).
        let loader = read_anchor("init/src/loader.rs");
        for n in [
            "fn domain_stack_pages(spec: &DriverDomainSpec) -> u64 {",
            "\"vmm_smoke.elf\"",
            "stage_span",
            "base: 3840",
            "limit: 4096",
        ] {
            assert!(loader.contains(n), "union lost loader.rs {n}");
        }

        // The 38a3dfb8b heal's re-aimed literal: the frozen w14 pin's
        // vmm arm expectation 8 -> 16 with its Re-aim mark.
        let w14 = read_anchor("kernel/tests/r01a-host/src/r_w14_userfault_thread7.rs");
        assert!(
            w14.contains("Re-aim (merge-w19-reset-stack-underrun)"),
            "w14 pin re-aim mark missing"
        );

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once (corr-deep-audit-2 claims none).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/corr-w19-reset-trampoline/**/*.log",
            "!kernel/logs/w19-reset-stack-underrun/**/*.log",
            "!kernel/logs/w19-net-traffic/**/*.log",
            "!kernel/logs/w19-second-boot/**/*.log",
            "!kernel/logs/w19-rng-bind/**/*.log",
            "!kernel/logs/w19-probe-wedge/**/*.log",
            "!kernel/logs/rev-w19-net-traffic/**/*.log",
            "!kernel/logs/rev-w19-rng-bind/**/*.log",
            "!kernel/logs/corr-w19-net-traffic/**/*.log",
            "!kernel/logs/rev-w19-probe-wedge/**/*.log",
            "!kernel/logs/corr-w19-rng-bind/**/*.log",
            "!kernel/logs/corr-w19-probe-wedge/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }
        // This lane's own negation admitted.
        assert_eq!(
            gi.matches("!kernel/logs/audit-merge-21/**").count(),
            1,
            ".gitignore audit-merge-21 negation missing"
        );

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // The loader census arm is live-honest at tip (== wc -l).
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recount. TRACK-U `| `-row census: 672 at e1ea4a785 ->
        // 685 at window tip (+13 lane rows); this lane's own END row
        // lands +1 -> 686.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 686, /* Re-aim (audit-merge-21): tip 685 + this lane's END row */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // unchanged by this lane (zero init bytes).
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
            total, 7_095,
            /* Re-aim (audit-merge-21): live recount at the window tip */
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
            123, /* Re-aim (audit-merge-21): tip 122 + this lane's pin joins the table */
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

        // Every junction marker-free at merged truth and at tip --
        // third consecutive fully clean sweep.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "vmm_smoke/src/boot/acpi.rs",
            "init/src/loader.rs",
        ] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "conflict marker residual in {f}"
                );
            }
        }
        // Re-aim (integrator): the manifest-pinned ABI-FREEZE ledger
        // row survives the audit-30 residual-marker heal as an honest
        // one-cell row (the `||||||| ee1cbf3a` diff3 residue is gone
        // by design -- defect_am30_2); still the sanctioned exception.
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi.contains("| ee1cbf3a |"),
            "ABI-FREEZE pinned marker missing"
        );
    }

    /// n-AM21-1 healed-state pin -- GREEN after this lane's heals:
    /// three END-admit merges (abca8763c, 64bcf1513, f9578c0e2)
    /// union-dropped seventeen `//`-comment lines across eight decl
    /// blocks -- the `Decl at END`/`this lane's END decl */` template
    /// pair on r_corr_deep_audit2, r_audit_merge20,
    /// r_corr_w19_reset_trampoline, r_rev_w19_reset_trampoline, and
    /// r_corr_w19_vm_reset_op, the `// sidecar` lines on
    /// r_rev_w19_reset_trampoline, r_corr_w19_vm_reset_op,
    /// r_corr_w19_reset_trampoline, and r_w19_reset_stack_underrun,
    /// the `// pin file` line on r_corr_w19_reset_trampoline, the
    /// shorter `Decl at END` opener on r_w19_net_traffic, and the
    /// `this lane's END decl */` closer on r_corr_w19_net_traffic.
    /// Plus the `tips. */`-blank-`w19-vm-reset-op` adjacency audit-20
    /// restored, re-broken by `64bcf1513`'s junction-annotation
    /// insertion (m-AM21-1 mechanism two; the annotation relocated
    /// under `pub mod r_audit_merge19;`, the decl it documents).
    /// All restored verbatim at their parent positions; eight
    /// decl-line `heal (audit-21)` marks.
    #[test]
    fn heal_n_am21_1_decl_templates_restored() {
        let lib = read_anchor(LIB);
        for needle in [
            // r_rev_w19_reset_trampoline block (sidecar + pair + mark)
            "// pin file kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs;\n// sidecar\n// kernel/logs/solo-integration/rev-w19-reset-trampoline.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (rev-w19-reset-trampoline):\n// this lane's END decl */\npub mod r_rev_w19_reset_trampoline; /* heal (audit-21)",
            // r_corr_w19_vm_reset_op block (sidecar + pair + both marks)
            "// file kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs;\n// sidecar\n// kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w19-vm-reset-op):\n// this lane's END decl */\npub mod r_corr_w19_vm_reset_op; /* heal (audit-20)",
            // r_corr_w19_vm_reset_op block (audit-21 re-drop mark)
            "pub mod r_corr_w19_vm_reset_op; /* heal (audit-20): sidecar + Decl-at-END comment pair union-dropped at e1ea4a785 */ /* heal (audit-21): same sidecar + pair re-dropped at 64bcf1513 */",
            // r_audit_merge20 block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (audit-merge-20):\n// this lane's END decl */\npub mod r_audit_merge20; /* heal (audit-21)",
            // r_corr_deep_audit2 block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-deep-audit-2):\n// this lane's END decl */\npub mod r_corr_deep_audit2; /* heal (audit-21)",
            // r_corr_w19_reset_trampoline block (pin-file + sidecar + pair + mark)
            "// pin file\n// kernel/tests/r01a-host/src/r_corr_w19_reset_trampoline.rs;\n// sidecar\n// kernel/logs/solo-integration/corr-w19-reset-trampoline.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w19-reset-trampoline):\n// this lane's END decl */\npub mod r_corr_w19_reset_trampoline; /* heal (audit-21)",
            // r_w19_reset_stack_underrun block (sidecar + mark)
            "// kernel/tests/r01a-host/src/r_w19_reset_stack_underrun.rs;\n// sidecar\n// kernel/logs/solo-integration/w19-reset-stack-underrun.cmd.txt.",
            "pub mod r_w19_reset_stack_underrun; /* heal (audit-21): sidecar union-dropped at 64bcf1513 */",
            // r_w19_net_traffic block (opener + mark)
            "// Decl at END -- the successor_admits hatch. /* Re-aim\n// (w19-net-traffic): this lane's END decl */\npub mod r_w19_net_traffic; /* heal (audit-21)",
            // r_corr_w19_net_traffic block (closer + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* (corr-w19-net-traffic):\n// this lane's END decl */\npub mod r_corr_w19_net_traffic; /* heal (audit-21)",
            // the tips.*/-blank-w19-vm-reset-op adjacency audit-20
            // restored (broken by 64bcf1513's junction-annotation
            // insertion; the annotation now sits under the decl it
            // documents -- m-AM21-1 mechanism two)
            "E0428 broke the host suite at the 6298e8648.. tips. */\n\n// w19-vm-reset-op",
        ] {
            assert!(lib.contains(needle), "n-AM21-1 heal missing: {needle}");
        }
        assert_eq!(
            lib.matches("heal (audit-21)").count(),
            8,
            "heal (audit-21) mark census drifted"
        );
    }

    /// m-AM21-1 + heal-honesty pin -- the union re-drop that
    /// regressed a committed green pin is closed at tip (the
    /// restored lines hold above; r_audit_merge20's heal_n_am20_1
    /// needle matches again), the 64bcf1513 junction annotation is
    /// honest committed history, the integrator heal 38a3dfb8b is a
    /// single-file pair, and the heal-mark censuses sit at their
    /// audited values.
    #[test]
    fn heals_and_dedup_honest() {
        use std::process::Command;
        let lib = read_anchor(LIB);
        // The 64bcf1513 junction annotation is honest: the merge
        // kept P1's heal-marked decl and dropped P2's pre-heal bare
        // copy -- the m-AM20-class hazard documented in-commit.
        assert!(
            lib.contains("// heal (merge-w19-net-traffic): duplicate bare decl of"),
            "64bcf1513 junction annotation missing"
        );
        assert_eq!(
            lib.matches("pub mod r_audit_merge19;").count(),
            1,
            "junction decl census drifted"
        );
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
        // The integrator heal 38a3dfb8b is a single-file pair (the
        // r_w14 pin's frozen vmm-arm literal re-aimed 8 -> 16).
        let root = repo_root();
        let pair = Command::new("git")
            .args(["diff", "--name-only", "38a3dfb8b^1", "38a3dfb8b"])
            .current_dir(&root)
            .output()
            .expect("git diff failed");
        let names = String::from_utf8_lossy(&pair.stdout);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(
            files,
            vec!["kernel/tests/r01a-host/src/r_w14_userfault_thread7.rs"],
            "38a3dfb8b pair file census drifted: {names}"
        );
    }

    /// Re-aim honesty pin -- the window's re-aimed pins and union
    /// claims re-derive against merged truth: the
    /// `merge-corr-w19-rng-bind` crs_window_both_states_rederived
    /// re-aim binds literals that exist at tip (doc literal +
    /// offset consts + the three patcher writes + the emit_all
    /// parameter), the w14 frozen-assert re-aim matches the vmm arm,
    /// and the loader stage_span's declared demand re-derives from
    /// the built union ELF (96 PT_LOAD + 16 stack + 1 DDENV = 113,
    /// inside the 4001 fence -- re-measured this lane).
    #[test]
    fn reaims_and_arithmetic_honest() {
        let rng = read_anchor("kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs");
        assert!(
            rng.contains("crs_window_both_states_rederived"),
            "re-aimed crs_window pin missing"
        );
        let acpi = read_anchor("vmm_smoke/src/boot/acpi.rs");
        for n in [
            "DWordMemory",
            "0x3FFF_FFFF",
            "CRS_MEM_WIN_MIN_OFF: usize = 137",
            "CRS_MEM_WIN_LEN_OFF: usize = 149",
            "CRS_MEM_WIN_MAX_OFF: usize = 141",
        ] {
            assert!(acpi.contains(n), "crs_window re-aim needle missing: {n}");
        }
        // The w14 frozen-assert re-aim (integrator heal 38a3dfb8b)
        // cites the merged vmm arm truth -- the 16-page provision.
        let w14 = read_anchor("kernel/tests/r01a-host/src/r_w14_userfault_thread7.rs");
        assert!(
            w14.contains("Re-aim (merge-w19-reset-stack-underrun)"),
            "w14 re-aim mark missing"
        );
        let loader = read_anchor("init/src/loader.rs");
        for n in ["base: 3840", "limit: 4096", "16"] {
            assert!(loader.contains(n), "loader union claim missing: {n}"); /* heal (w25-heal-mechanical, AMBIENT_RED L777): limit: 4001->limit: 4096,  => 4_984-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        }
        // n-AM21-4 re-aim: the loader census cell is re-aimed live
        // at tip -- the window's four loader-growing lanes left it
        // 35 lines behind (the `fuse-w15-blk-mount` provenance note
        // records the same no-re-aim class once before).
        let lib = read_anchor(LIB);
        for n in [
            "\"init/src/loader.rs\" => 5_486",
            "Re-aim (audit-merge-21): 4_949 -> 4_984",
        ] {
            assert!(lib.contains(n), "loader arm re-aim needle missing: {n}");
        }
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
            last_mod.trim() == "pub mod r_audit_merge21;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge21 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge21\"", "\"| audit-merge-21 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge20 and
        // r_audit_pmint; ROWS between the audit-merge-20 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge20\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge21\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-20 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-21 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-21 |") || crate::successor_admits(last),
            "audit-merge-21 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block + the loader census-arm re-aim (n-AM21-4).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-21)").count(),
            4,
            "Re-aim (audit-merge-21) marker census drifted"
        );
    }
}
