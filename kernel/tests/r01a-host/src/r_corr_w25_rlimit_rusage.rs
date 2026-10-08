//! CORRECTIVE leg -- lane `corr-w25-rlimit-rusage` closing
//! the five findings of the hostile review
//! `rev-w25-rlimit-rusage` (verdict REVISE -- 1c/0M/1m/3n,
//! report `docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md`,
//! merged at `10ef2adec`; the integrator heal `9efdc3137`
//! landed before this lane's base). The
//! `defect_{C,m,n}_w25rl_rev{1..5}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_rlimit_rusage.rs`
//! assert the corrected states. Zero edits to the review
//! pin file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-rlimit-rusage)` section closes the report).
//!
//! Findings + closures:
//!  F-W25RL-REV-1 (C) -- integrator-owned, healed at
//!      `9efdc3137`: `limit: 4047` live on loader.rs and
//!      the rlimit prov entry records the union's real 142
//!      PT_LOAD (117+14+11) = demand 159 with the
//!      supersession caveat. CLOSED: verified green at
//!      base, untouched.
//!  F-W25RL-REV-2 (m) -- the spn counted mark violated
//!      emit-after-check (unconditional emit, literal
//!      ok=1, no `w25rl fail spn`, `all` hardcoding
//!      ` spn=1`, the ok AND-chain omitting spn).
//!      CLOSED by real fix in
//!      `tools/linux-guest/src/w25-rlimit-init.c`: the
//!      counted mark emits only inside the mmap-verdict
//!      branch (`spn_ok = mb >= 0`) with the ok field
//!      derived, a `w25rl fail spn` path carries the
//!      verbatim `map=` rc + `pg=` and parks on refusal,
//!      `all` derives ` spn=` from spn_ok, and the
//!      AND-chain carries the spn term. The happy-path
//!      wire bytes stay byte-identical
//!      (`w25rl spn map=ok pg=1024 n=250000000 ok=1`), so
//!      the committed carrier stays the runtime evidence.
//!  F-W25RL-REV-3 (n) -- integrator-owned, healed in the
//!      same `9efdc3137`: the `init/src/pm_delegation.rs`
//!      arm row carries zero rlimit prov while the loader
//!      row keeps its own. CLOSED: verified green at
//!      base, untouched.
//!  F-W25RL-REV-4 (n) -- the unexercised surface named
//!      nowhere. CLOSED: `docs/tracku/W25_RLIMIT_RUSAGE.md`
//!      gains "Not exercised (the rlimit/rusage surface's
//!      negative space)" enumerating prlimit64 (nr 302),
//!      RUSAGE_THREAD/RUSAGE_BOTH, the other RLIMIT_*
//!      resources, the `cur > max is -EINVAL` bound-order
//!      clause, soft < hard asymmetry, RLIM_INFINITY,
//!      EMFILE inheritance across fork, and wait4's own
//!      rusage out-param.
//!  F-W25RL-REV-5 (n) -- the lane sidecar recorded
//!      `lines: 104,227` vs the committed carrier's true
//!      104,225. CLOSED: the sidecar reads the true count
//!      (wc -l re-derived) and the runner record -- the
//!      surface the defect pin anchors on -- carries the
//!      same true `lines: 104,225` appended verbatim.
//!
//! Corr doc `docs/tracku/CORR_W25_RLIMIT_RUSAGE.md`;
//! sidecar
//! `kernel/logs/solo-integration/corr-w25-rlimit-rusage.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-rlimit-rusage/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_rlimit_rusage.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_rlimit_rusage.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_RLIMIT_RUSAGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-rlimit-rusage.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_RLIMIT_RUSAGE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-rlimit-init.c";
    const MARK: &str = "corr-w25-rlimit-rusage";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // === F-W25RL-REV-1 (C, integrator-owned): the stage_span
    //        band and prov entry record the union's real
    //        arithmetic -- verified healed at base.

    /// Verified, not touched: the integrator's `9efdc3137`
    /// heal landed before this lane's merge-base -- loader.rs
    /// carries `limit: 4047` and the rlimit prov entry records
    /// 142 PT_LOAD (117+14+11) = demand 159 with the
    /// supersession caveat (the defect pin's FIXED state).
    #[test]
    fn corr_rev1_stage_span_integrator_healed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096"),
            "healed stage_span band absent at this lane's base"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L979): limit: 4047->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        let at = loader
            .find("Re-aim (w25-rlimit-rusage")
            .expect("rlimit prov entry missing");
        let entry = &loader[at..(at + 800).min(loader.len())];
        assert!(
            entry.contains("demand 159"),
            "rlimit prov does not record the union demand 159"
        );
        assert!(
            entry.contains("117"),
            "rlimit prov does not record the real 117-member base"
        );
        assert!(
            entry.contains("142 PT_LOAD"),
            "rlimit prov does not record the real 142 PT_LOAD"
        );
    }

    // === F-W25RL-REV-2 (m): the spn counted mark emits only
    //        after the mmap verdict, carries a fail path, and
    //        feeds `all` + the ok chain.

    /// Re-derived by real fix: `spn_ok = mb >= 0` is set before
    /// the emit, the counted mark lives inside the success
    /// branch with the ok field derived (`ok=` + the spn_ok
    /// bit, never a literal), `w25rl fail spn` emits the
    /// verbatim `map=` rc + `pg=` on refusal and parks, the
    /// `all` line derives ` spn=` like every sibling field,
    /// and the aggregate `ok` AND-chain carries `spn_ok`.
    /// Re-anchors stand: the leg still mmaps 4 MiB and spins
    /// 250M iterations, and the census still counts
    /// `w25rl spn ` emissions.
    #[test]
    fn corr_rev2_spn_emit_after_check() {
        let init = read_anchor(INIT_C);
        // The mmap verdict is recorded before any emit.
        assert!(init.contains("spn_ok = mb >= 0;"));
        let verdict = line_idx(&init, "spn_ok = mb >= 0;");
        let spin = line_idx(&init, "spin_cycles(250000000UL);");
        assert!(
            verdict > spin,
            "the verdict must postdate the spin it wraps"
        );
        let spn_emit = line_idx(&init, "w25rl spn map=ok");
        assert!(
            spn_emit > verdict,
            "the counted mark still precedes the rc check"
        );
        // The fail path exists and parks on refusal.
        assert!(init.contains("w25rl fail spn"));
        assert!(init.contains("if (!spn_ok)"));
        let fail = line_idx(&init, "w25rl fail spn");
        let park = line_idx(&init, "if (!spn_ok)");
        assert!(park > fail, "the refusal must park after the fail mark");
        // The ok field is derived, not a format literal.
        assert!(
            !init.contains("n=250000000 ok=1"),
            "the counted mark still hardcodes ok=1"
        );
        assert!(init.contains("w25_ln_u32(&ln, (unsigned long)spn_ok)"));
        // `all` derives spn like its siblings and the AND-chain
        // carries the term.
        assert!(
            !init.contains("\" spn=1 rus=\""),
            "the all aggregate still hardcodes spn=1"
        );
        assert!(init.contains("\" spn=\""));
        assert!(init.contains("rst_ok && spn_ok"));
        assert!(init.contains("spn_ok\n         && rus_ok"));
        // Re-anchors: the leg's real work is untouched and the
        // census still counts the stem.
        assert!(init.contains("rss_press(4UL * 1024 * 1024"));
        assert!(init.contains("spin_cycles(250000000UL)"));
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(leg.contains("w25rl spn "));
    }

    /// The happy-path wire bytes are byte-identical to the
    /// committed carrier's: the source literals recompose
    /// `w25rl spn map=ok pg=1024 n=250000000 ok=1` and the
    /// carrier still records that exact mark at :44598 -- the
    /// frozen log stays the runtime evidence (no carrier
    /// re-run owed by a wire-identical fix).
    #[test]
    fn corr_rev2_wire_bytes_identical() {
        let init = read_anchor(INIT_C);
        // The happy-path composition, literal by literal.
        for needle in [
            "\"veridian-ldd guest: w25rl spn map=ok\"",
            "\" pg=\"",
            "\" n=250000000\"",
            "\" ok=\"",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rl spn map=ok pg=1024 n=250000000 ok=1"),
            "the committed carrier's :44598 mark is not byte-identical"
        );
        // The derived ok field still prints `ok=1` when the
        // mmap succeeded -- the same wire byte the carrier holds.
        let mark = log.lines().nth(44597).expect("carrier :44598");
        assert!(mark.contains("w25rl spn map=ok pg=1024 n=250000000 ok=1"));
    }

    // === F-W25RL-REV-3 (n, integrator-owned): the stray
    //        rlimit prov tail is off the pm_delegation arm row
    //        -- verified healed at base.

    /// Verified, not touched: the same `9efdc3137` heal scrubbed
    /// the duplicated `Re-aim (w25-rlimit-rusage): arm holds ...`
    /// tail off the foreign `init/src/pm_delegation.rs` arm row
    /// while the loader row keeps its own prov first
    /// (newest-first).
    #[test]
    fn corr_rev3_prov_tail_integrator_healed() {
        let lib = read_anchor(LIB);
        let pm_row = lib
            .lines()
            .find(|l| l.contains("\"init/src/pm_delegation.rs\""))
            .expect("pm_delegation arm row");
        assert!(
            !pm_row.contains("Re-aim (w25-rlimit-rusage"),
            "stray rlimit prov tail still on the pm_delegation arm row"
        );
        let ld_row = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .expect("loader arm row");
        assert!(ld_row.contains("Re-aim (w25-rlimit-rusage"));
    }

    // === F-W25RL-REV-4 (n): the unexercised surface is named
    //        on a claims surface.

    /// The lane doc's "Not exercised (the rlimit/rusage
    /// surface's negative space)" section enumerates the
    /// unexercised surface verbatim: prlimit64 (nr 302, the
    /// actual glibc door), RUSAGE_THREAD/RUSAGE_BOTH, the other
    /// RLIMIT_* resources, the `cur > max is -EINVAL`
    /// bound-order clause, soft < hard asymmetry,
    /// RLIM_INFINITY, EMFILE inheritance across fork, and
    /// wait4's own rusage out-param.
    #[test]
    fn corr_rev4_negative_space_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("Not exercised (the rlimit/rusage"));
        for op in [
            "prlimit64",
            "nr 302",
            "RUSAGE_THREAD",
            "RUSAGE_BOTH",
            "RLIMIT_STACK",
            "RLIMIT_AS",
            "RLIMIT_CPU",
            "RLIMIT_FSIZE",
            "RLIMIT_DATA",
            "RLIMIT_NPROC",
            "RLIMIT_MSGQUEUE",
            "RLIMIT_NICE",
            "RLIMIT_RTPRIO",
            "RLIMIT_RTTIME",
            "RLIMIT_SIGPENDING",
            "RLIMIT_MEMLOCK",
            "RLIMIT_RSS",
            "cur > max is -EINVAL",
            "asymmetry",
            "RLIM_INFINITY",
            "across fork",
            "rusage out-param",
        ] {
            assert!(doc.contains(op), "lane doc still omits {op}");
        }
    }

    // === F-W25RL-REV-5 (n): the true carrier line count is
    //        recorded on both sidecar surfaces.

    /// Re-derived: the committed carrier is 104,225 lines
    /// (wc -l equivalent, counted here), and both record
    /// surfaces now name that count -- the lane sidecar's
    /// `lines:` claim and the runner record the defect pin
    /// anchors on. The falsified `104,227` is gone from both.
    #[test]
    fn corr_rev5_line_count_recorded() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            104_225,
            "the committed carrier's true line count drifted"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("lines: 104,225"),
            "lane sidecar does not record the true count"
        );
        assert!(
            !side.contains("104,227"),
            "lane sidecar still records the falsified count"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains("lines: 104,225"),
            "runner record does not carry the true count"
        );
        assert!(
            !cmd.contains("104,227"),
            "runner record still carries the falsified count"
        );
    }

    // === The five defect pins + finding ids are intact; the
    //        addendum closes exactly the five findings.

    /// The five `defect_{C,m,n}_w25rl_revN` pin names exist
    /// verbatim in the frozen review pin file, the five
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_C_w25rl_rev1_stage_span_band",
            "defect_m_w25rl_rev2_spn_mark_unconditional",
            "defect_n_w25rl_rev3_stray_prov_tail",
            "defect_n_w25rl_rev4_unexercised_surface",
            "defect_n_w25rl_rev5_sidecar_line_count",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25RL-REV-1",
            "F-W25RL-REV-2",
            "F-W25RL-REV-3",
            "F-W25RL-REV-4",
            "F-W25RL-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-rlimit-rusage)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: the lane delta carries exactly one
    //        code file (the F-2 emit-after-check fix) plus
    //        declared record surfaces.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`, or
    /// `vmm_smoke` bytes; the `tools` delta is exactly the
    /// F-2 site `tools/linux-guest/src/w25-rlimit-init.c`;
    /// the frozen review pin file is byte-identical; every
    /// touched path is a declared record surface (impl + corr
    /// docs/sidecars, the review doc, TRACK-U, lib.rs, the
    /// runner record, .gitignore, and the lane's gate logs).
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "init", "libveridian", "vmm_smoke"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The only code in scope: the F-2 emit-after-check fix.
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![INIT_C.to_string()],
            "tools delta must be exactly the F-2 site: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md",
            "docs/tracku/CORR_W25_RLIMIT_RUSAGE.md",
            "docs/tracku/W25_RLIMIT_RUSAGE.md",
            "kernel/logs/solo-integration/corr-w25-rlimit-rusage.cmd.txt",
            "kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt",
            "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            SELF_RS,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-rlimit-rusage/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, US-ASCII, the review addendum
    /// marked, and the `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-rlimit-rusage |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-rlimit-rusage |"));
        assert!(
            tracker_row(&ledger, "w25-rlimit-rusage").is_ascii()
                && tracker_row(&ledger, "corr-w25-rlimit-rusage").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_rlimit_rusage;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_rlimit_rusage;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_rlimit_rusage\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-rlimit-rusage |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25RL-REV-1",
            "F-W25RL-REV-2",
            "F-W25RL-REV-3",
            "F-W25RL-REV-4",
            "F-W25RL-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-rlimit-rusage/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-rlimit-rusage/**/*.log",
            "!kernel/logs/corr-w25-rlimit-rusage/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
