//! Lane `rev/door-3-l1-1` (r_rev_door_3_l1_1): independent hostile
//! REVIEW of the merged `corr/door-3-l1` corrective (squash
//! `47414f00` `door-3-l1: ×1` + census-collapse merge `5bd6e5b6` on
//! `hoplite/parion-f1e092d0`) — the L-D3R-1 closure that moved the
//! sentinel ruling into `ProcTable::record`, added the pack-mount
//! sixth halt arm, and armed a `const _: ()` proof over the BUDGET
//! pull's staged words. Review lane — zero production bytes; the
//! pins bind the verified-sound mechanisms AND the one surviving
//! latent at current truth.
//! Report `docs/audits/REV-DOOR3-L1-1.md`; commit `rev-door-3-l1-1: ×N`.
//!
//! Verdict REVISE — 0c/0M/0m/1L/3n:
//!   * funnel coverage COMPLETE — `ProcRow` mints exactly once
//!     (`record`), `mark_exited`/`mark_killed` touch state only, the
//!     door and the pack replay are the only `record` callers, and
//!     init's `record_proc` writes seeds, not rows.
//!   * ruling-set parity EXACT — `name_field_pull_safe` rules the
//!     same {bare DONE, bare ERR, lapse band} set over the same four
//!     words, applied post-strip to the published field (strictly
//!     stronger than a raw-field check).
//!   * BUDGET sweep covers the staged set TODAY (verified 1:1) — but
//!     L-D3L1-1: the proof re-derives `arm_budget`'s word list in
//!     another file; staging-list drift escapes it. Defect pin fails
//!     on the current tree by design.
//!     Re-aim (door-3-l2): L-D3L1-1 CLOSED — `arm_budget` stages from
//!     the shared `budget_totals_words`/`budget_row_words` enumerators
//!     the proof sweeps; the defect pin now asserts the fix shape.
//!   * mount's sixth arm is the only sound radius — a row skip would
//!     shift every later pid (the divergence the replay exists to
//!     prevent) and strand a live domain with no KILL handle.

#[cfg(test)]
mod tests {
    use crate::proc_table::ProcTable;
    use crate::source_pins::read_anchor;
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{
        budget_row_words, budget_totals_words, program_band, MAX_SPAWNED_PROGRAMS,
        PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
    };
    use crate::syscall_abi::is_lapse_word;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-door-3-l1-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/REV-DOOR3-L1-1.md";
    const PT: &str = "pm/src/proc_table.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const PACK: &str = "pm/src/pack.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const DELEG: &str = "init/src/pm_delegation.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let a = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[a + sig.len()..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
        ]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
        .map(|i| a + sig.len() + i)
        .unwrap_or(src.len());
        &src[a..end]
    }

    /// V1 — funnel coverage: `ProcRow` mints exactly once (inside
    /// `record`), the `mark_*` sweep/kill writers touch `state`/
    /// `exit_status` only, and the proc-row producers are exactly the
    /// door's `spawn_named` leg and the pack seed replay — init's
    /// `record_proc` writes seeds, never rows.
    #[test]
    fn funnel_covers_every_name_producer() {
        let pt = read_anchor(PT);
        // `= ProcRow {` (a construction, not the struct decl or the
        // `Self`-shaped EMPTY const) appears exactly once — inside
        // `record`.
        assert_eq!(
            pt.matches("= ProcRow {").count(),
            1,
            "a second ProcRow mint site appeared — funnel coverage re-audit"
        );
        // No write to a row's name field anywhere in the file.
        assert!(
            !pt.contains(".name ="),
            "a row's name field is assigned outside the record mint"
        );
        // The mutable table handle is taken exactly at the three
        // declared writers — record, mark_exited, mark_killed — and
        // nowhere else in the tree (reads go through `addr_of!`).
        assert_eq!(
            pt.matches("addr_of_mut!(PROC_TABLE)").count(),
            3,
            "a fourth PROC_TABLE writer appeared — funnel coverage re-audit"
        );
        // mark_* must not touch the name field — their write set is
        // state/exit_status only.
        for f in ["fn mark_exited(", "fn mark_killed("] {
            let body = fn_body(&pt, f);
            assert!(
                !body.contains(".name ="),
                "{f} gained a name-field write — a sentinel path outside record"
            );
        }
        // Producer census: exactly one record call in the door and
        // one in the pack replay; the init-side seed recorder never
        // touches proc_table directly.
        assert_eq!(
            read_anchor(DOOR).matches("proc_table::record(").count(),
            1,
            "a second door-side proc-row producer appeared"
        );
        assert_eq!(
            read_anchor(PACK).matches("proc_table::record(").count(),
            1,
            "pack replay producers drifted"
        );
        assert!(
            !read_anchor(DELEG).contains("proc_table::record("),
            "init's record_proc must write seeds, never rows"
        );
        // The mutable handle appears in no other pm/init file
        // (spawn_door reads the `PROC_TABLE_MAX` const — reads only).
        for f in [
            "pm/src/pack.rs",
            "pm/src/spawn_door.rs",
            "pm/src/pm_loader.rs",
            "pm/src/main.rs",
            "init/src/pm_delegation.rs",
        ] {
            assert!(
                !read_anchor(f).contains("addr_of_mut!(PROC_TABLE)"),
                "{f} mutates PROC_TABLE outside the record funnel"
            );
        }
    }

    /// V2 — ruling parity: the funnel's refused set is byte-identical
    /// (mod the loop variable) to `decode_name`'s sentinel class, and
    /// it is applied to the PACKED post-strip field — the bytes the
    /// pull actually publishes. `w.elf` must refuse although its raw
    /// seed field never held a bare sentinel.
    #[test]
    fn ruling_parity_post_strip_application() {
        let pt = read_anchor(PT);
        let door = read_anchor(DOOR);
        assert!(
            flat(&pt)
                .contains("word==sc::SPAWN_OP_DONE||word==sc::SPAWN_OP_ERR||is_lapse_word(word)"),
            "funnel's refused set drifted from the derived constants"
        );
        assert!(
            flat(&door).contains("w==sc::SPAWN_OP_DONE||w==sc::SPAWN_OP_ERR||is_lapse_word(w)"),
            "decode_name's sentinel ruling changed — parity re-audit"
        );
        // Application order: `.elf` strip BEFORE the guard — the
        // ruling runs on the published bytes.
        let rec = pt.find("pub fn record(").expect("record gone");
        let body = &pt[rec..];
        let strip = body.find("strip_suffix(\".elf\")").expect("strip gone");
        let guard = body
            .find("name_field_pull_safe(&field)")
            .expect("guard gone");
        let pid = body.find("let pid = self.next_pid;").expect("pid gone");
        assert!(
            strip < guard && guard < pid,
            "guard must run after the .elf strip and before pid assignment"
        );
        // The strict-stronger half: `w.elf`'s raw field is clean yet
        // the published field is a bare 0x77 — refused.
        let mut t = ProcTable::new();
        // Re-aim (pm-internals-r1-corr): record takes the F-PMINT-2
        // provenance flag.
        assert_eq!(t.record("w.elf", 500, true), 0);
        assert_eq!(t.record("x.elf", 500, true), 0);
        assert_eq!(t.len(), 0, "strip-created sentinels minted rows");
    }

    /// V2b — the behavioral matrix: the refused class is exactly
    /// `len ≡ 1 (mod 8)` names ending `w`/`x` plus lapse-shaped
    /// fields (unreachable from `&str` — UTF-8 bytes ≤ 0xF4 can't
    /// reach `LAPSE_BAND_FLOOR`), and every control records with pid
    /// continuity (refusals burn no pid).
    #[test]
    fn sentinel_matrix_and_regression() {
        let mut t = ProcTable::new();
        for bad in [
            "w",
            "x",
            "registryw",
            "registryx",
            "abcdefghw",
            "abcdefghijklmnopx",
        ] {
            assert_eq!(
                t.record(bad, 500, true),
                0,
                "{bad}: sentinel-class name minted a row"
            );
        }
        assert_eq!(t.len(), 0);
        // `p` is bare SPAWN_OP_HELLO (0x70) — a REQUEST op, not a
        // pull sentinel: decode_name's ruling admits it, so must the
        // funnel. `xw` packs 0x7778 — not a bare sentinel.
        for (i, good) in [
            "p",
            "xw",
            "registry",
            "vmm_smoke",
            "hello.elf",
            "vfs_server.elf",
            "shell",
            "e1000",
            "assistant",
        ]
        .iter()
        .enumerate()
        {
            let pid = t.record(good, 500, true);
            assert_eq!(
                pid,
                (i + 1) as u64,
                "{good}: legit name refused or pid burned by prior refusals"
            );
        }
    }

    /// V4 — Re-aim (door-3-l2): post-fix the swept set and the
    /// staged set are the SAME list. `arm_budget` writes the stream
    /// through exactly two `self.words[self.len] = ` sites fed by the
    /// shared const-fn enumerators `budget_totals_words` /
    /// `budget_row_words`, and `anchor_base`/`band_tid` are staged by
    /// neither. Any staging outside the enumerators trips this pin.
    #[test]
    fn staged_set_equals_swept_set_today() {
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        assert_eq!(
            arm.matches("self.words[self.len] = ").count(),
            2,
            "arm_budget gained a third staging site — sweep coverage re-audit"
        );
        for needle in [
            "spawn_pool::budget_totals_words(pool.live() as u64)",
            "spawn_pool::budget_row_words(i as u64, pool.is_used(i))",
        ] {
            assert!(
                arm.contains(needle),
                "arm_budget lost shared enumerator {needle}"
            );
        }
        for absent in ["anchor_base", "band_tid", ".tids"] {
            assert!(
                !arm.contains(absent),
                "arm_budget stages {absent} — outside the enumerator's swept set"
            );
        }
        // The enumerators' output is byte-identical to the pre-fix
        // staged literals at every reachable input, and every word is
        // sentinel-free (the same ruling the const block applies).
        let sentinel = |w: u64| w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w);
        for l in 0..=MAX_SPAWNED_PROGRAMS as u64 {
            assert_eq!(
                budget_totals_words(l),
                [
                    MAX_SPAWNED_PROGRAMS as u64,
                    l,
                    PROGRAM_BAND_STRIDE,
                    SPAWNED_STAGE_SLOTS,
                    SPAWN_POOL_BASE,
                    SPAWN_POOL_LIMIT,
                ],
                "totals enumerator drifted from the staged literals"
            );
            for w in budget_totals_words(l) {
                assert!(!sentinel(w), "totals word {w} sentinel-shaped at live {l}");
            }
        }
        for i in 0..MAX_SPAWNED_PROGRAMS as u64 {
            let b = program_band(i);
            for used in [false, true] {
                assert_eq!(
                    budget_row_words(i, used),
                    [
                        i,
                        used as u64,
                        b.cnode_slot,
                        b.tcb_slot,
                        b.stage_span.base,
                        b.stage_span.limit,
                    ],
                    "row enumerator drifted from the staged literals"
                );
                for w in budget_row_words(i, used) {
                    assert!(!sentinel(w), "band {i} word {w} sentinel-shaped");
                }
            }
        }
    }

    /// L-D3L1-1 DEFECT PIN — Re-aim (door-3-l2): CLOSED. The fix
    /// landed as the asserted shape: `arm_budget` stages both rows
    /// from `spawn_pool`'s pub const-fn enumerators
    /// (`budget_totals_words`/`budget_row_words`) and the
    /// `const _: ()` proof sweeps those same fns — one list consumed
    /// by both sides, so a word added to a row shape fails the build
    /// if sentinel-shaped instead of escaping the sweep. This pin now
    /// fails if either side stops consuming the shared enumerators or
    /// the proof drops a sweep call.
    #[test]
    fn defect_budget_proof_unhooked_from_staging() {
        let door = read_anchor(DOOR);
        let pool = read_anchor(POOL);
        for needle in [
            "pub const fn budget_totals_words(",
            "pub const fn budget_row_words(",
        ] {
            assert!(pool.contains(needle), "spawn_pool missing {needle}");
        }
        let arm = fn_body(&door, "fn arm_budget(");
        for needle in [
            "spawn_pool::budget_totals_words(",
            "spawn_pool::budget_row_words(",
        ] {
            assert!(
                arm.contains(needle),
                "L-D3L1-1 reopened: arm_budget dropped {needle} — staging \
                 no longer consumes the enumerator the proof sweeps"
            );
        }
        let proof = pool.find("const _: () = {").expect("const proof gone");
        let proof_body = &pool[proof..];
        for needle in ["budget_totals_words(l)", "budget_row_words(i, u == 1)"] {
            assert!(
                proof_body.contains(needle),
                "L-D3L1-1 reopened: const proof dropped the {needle} sweep — \
                 the enumerator is no longer checked at build time"
            );
        }
    }

    /// V5 — the mount's sixth arm is the only sound radius: the seed
    /// loop never skips a row (`continue` would shift every later pid
    /// and strand a live domain with no KILL handle), the refusal arm
    /// halts, and the arm census matches the central table's
    /// `census:fatal_pm_pack = 6`.
    #[test]
    fn mount_arm_halts_never_skips() {
        let pack = read_anchor(PACK);
        let mount = fn_body(&pack, "fn mount(");
        assert_eq!(
            mount.matches("FATAL:").count().to_string(),
            crate::current_value("census:fatal_pm_pack"),
            "mount fatal-arm census drifted from the central table"
        );
        assert_eq!(
            mount.matches("halt()").count(),
            6,
            "mount must halt on all six failure arms"
        );
        // The seed replay loop contains the refusal arm and no skip:
        // an unrecordable row halts, it is never dropped silently.
        let seeds = mount.find("for i in 0..n_proc").expect("seed loop gone");
        let loop_body = &mount[seeds..];
        assert!(
            loop_body.contains("if proc_table::record(name, band_base, false) == 0 {") // Re-aim (pm-internals-r1-corr): F-PMINT-2 provenance arg
                && loop_body.contains("unrecordable")
                && loop_body.contains("halt();")
                && !loop_body.contains("continue"),
            "seed replay must halt on an unrecordable row — never skip it"
        );
    }

    /// V3 — the non-name row words can never be sentinel-shaped:
    /// `pid ≤ PROC_TABLE_MAX` and word 1 is `state | exit_status<<32`
    /// with `state ∈ 1..=4` and `exit_status` masked to the low 32 at
    /// BOTH mark sites, so word1 ≤ `0xFFFFFFFF_00000004` — never
    /// `0x77`/`0x78`, never ≥ `LAPSE_BAND_FLOOR`.
    #[test]
    fn row_words_0_and_1_bounded() {
        let pt = read_anchor(PT);
        assert!(
            pt.contains("pub const PROC_TABLE_MAX: usize = 20;"),
            "PROC_TABLE_MAX moved — pid bound re-check"
        );
        assert!(
            pt.contains("row.state | (row.exit_status << 32)"),
            "row word-1 packing changed — lapse-collision re-check"
        );
        assert_eq!(
            pt.matches("word & 0xFFFF_FFFF").count(),
            2,
            "a mark_* site dropped the low-32 status mask"
        );
        // Arithmetic bound at the extremes.
        let sentinel = |w: u64| w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w);
        for state in 1..=4u64 {
            for code in [0u64, u32::MAX as u64] {
                assert!(
                    !sentinel(state | (code << 32)),
                    "state {state} code {code:#x} packs a sentinel word"
                );
            }
        }
    }

    /// V6 — the re-aimed pins assert post-fix truth: the parent
    /// review's latent pin flipped to the gated shape (it now fails
    /// if the funnel is dropped), the mount census cells re-derived
    /// to 6, and the central-table LoC cells match the live files.
    #[test]
    fn reaimed_pins_assert_fixed_truth() {
        let rev = read_anchor("kernel/tests/r01a-host/src/r_rev_door3_1.rs");
        assert!(
            rev.contains("Re-aim (door-3-l1)")
                && rev.contains("fn name_field_pull_safe")
                && rev.contains("unrecordable"),
            "r_rev_door3_1 latent pin not re-derived to the gated shape"
        );
        for (f, count_form) in [
            (
                "kernel/tests/r01a-host/src/r_pm_domain_r1.rs",
                "halt()\").count() == 6",
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_pm_domain_r1.rs",
                "halt()\").count(), 6",
            ),
        ] {
            let body = read_anchor(f);
            assert!(
                body.contains("FATAL: delegation pack seed row unrecordable — halting")
                    && body.contains(count_form),
                "{f} mount census not re-aimed to six arms"
            );
        }
        // Central-table cells at live truth.
        assert_eq!(
            read_anchor(PT).lines().count(),
            crate::expected_count(PT),
            "proc_table.rs LoC cell stale"
        );
        assert_eq!(
            read_anchor(POOL).lines().count(),
            crate::expected_count(POOL),
            "spawn_pool.rs LoC cell stale"
        );
        assert_eq!(
            crate::current_value("census:fatal_pm_pack"),
            "6",
            "fatal_pm_pack census not re-aimed to 6"
        );
        // The merge's user census absorbed my file's central-table
        // reads — assert the re-aimed count this lane carries.
        // Re-aim (merge rev/door-3-l1-1): uart-rx-r1 landed between
        // branch cut and merge, so the absorbed count is 79.
        // Re-aim (merge rev/uart-rx-r1-1): rev/uart-rx-r1-1 landed too
        // — absorbed count is now 80.
        // Re-aim (door-3-l2): r_door_3_l2 reads expected_count —
        // the re-aimed count is 81.
        // Re-aim (shell-envp-r2): this lane's pin file also reads the
        // central table — absorbed count is now 82.
        // Re-aim (rev-door-3-l2-1): r_rev_door_3_l2_1 reads
        // expected_count — the re-aimed count is 84 (audit-merge-9
        // also landed between branch cut and merge -> 83).
        // Re-aim (rev-shell-envp-r2-1): r_rev_shell_envp_r2_1 reads
        // current_value — absorbed count is now 85.
        // Re-aim (merge shell-ps): r_shell_ps uses successor_admits only —
        // absorbed count unchanged at 85.
        // Re-aim (audit-merge-10): r_audit_merge10 reads expected_count
        // — absorbed count is now 86.
        // Re-aim (audit-pm-internals): r_audit_pmint reads
        // expected_count for the pm/src census — absorbed count 87.
        // Re-aim (pm-internals-r1-corr): r_pmint_r1_corr reads the
        // central table — absorbed count 88.
        // Re-aim (audit-userland-rt): r_audit_userlandrt reads the
        // central table — absorbed count 89.
        // Re-aim (audit-merge-11): r_audit_merge11 reads expected_count
        // — absorbed count is now 90.
        // Re-aim (userland-rt-r1): r_userlandrt_r1_corr reads the
        // central table — absorbed count 91.
        // Re-aim (tcg-smoke-2-r2): r_tcg_smoke2_r1 joins the table —
        // absorbed count 92.
        // Re-aim (audit-merge-12): r_audit_merge12 reads the central
        // table — absorbed count 92.
        // Re-aim (audit-vfs-server): r_audit_vfssrv reads
        // expected_count for the vfs_server census — absorbed
        // count 92.
        // table — absorbed count 93.
        // Re-aim (audit-registry-2): r_audit_registry2 reads
        // expected_count — absorbed count 95.
        // Re-aim (user-elf-args): r_user_elf_args reads the central
        // Re-aim (audit-merge-13): r_audit_merge13 reads
        // expected_count — absorbed count 96 (absorbed: users, 95).
        // Re-aim (corr-probe-death-siblings): r_probe_death_siblings
        // reads successor_admits — absorbed count 96. (absorbed
        // needle kept verbatim: .contains("users, 95"))
        // Re-aim (audit-merge-14): r_audit_merge14 reads
        // expected_count — absorbed count 99. (absorbed
        // needle kept verbatim: .contains("users, 98"))
        assert!(
            read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs").contains("users, 107"), // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101) // Re-aim (merge-w13-guest-oom union): -> 105. (absorbed needle: users, 104)
            "r_audit_merge4 central-table user census not re-aimed"
        ); // absorbed needles: .contains("users, 94") .contains("users, 95") .contains("users, 96") .contains("users, 97") .contains("users, 98")
    }

    /// Report pins: the review doc carries the verdict and findings.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "REVISE",
            "L-D3L1-1",
            "N-D3L1-1",
            "N-D3L1-2",
            "N-D3L1-3",
            "name_field_pull_safe",
            "decode_name",
            "parallel",
            "funnel",
        ] {
            assert!(r.contains(needle), "REV-DOOR3-L1-1.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_door_3_l1_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_door_3_l1_1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_rev_door_3_l1_1\"", "\"| rev-door-3-l1-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-door-3-l1-1 |") || crate::successor_admits(last),
            "rev-door-3-l1-1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
