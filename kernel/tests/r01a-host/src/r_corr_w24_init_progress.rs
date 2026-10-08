//! CORRECTIVE leg -- lane `corr-w24-init-progress` closing the
//! three findings of the hostile review `rev-w24-init-progress`
//! (verdict REVISE -- 0c/1M/1m/1n, report
//! `docs/reviews/REVIEW-W24-INIT-PROGRESS.md`). The
//! `defect_*_w24ip_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum).
//!
//! F-W24IP-REV-1 (M) -- the merged tip did not compile
//! vmm_smoke: inside linux_leg.rs's `if park_bound` block,
//! third-reset-bound's dump read `uart_rx.w24_park_state()` and
//! the six `w1x_script_off` locals bare while init-progress's
//! dump read them through `park.uart_rx.*` -- `park` holds `&mut`
//! on all seven locals, live through `park.uart_rx.rx_claimed()`.
//! FIXED in-tree: every read in the bound block now goes through
//! `park.` (`park.uart_rx.w24_park_state()`, `*park.w1x_script_off`)
//! -- the same values under the same live borrows; the union
//! compiles (`cargo check -p vmm_smoke --target
//! x86_64-unknown-none`, both feature variants PASS; the
//! reborrow itself landed with corr-w24-cpuhp-online's merge
//! fusion, carried by this tip).
//!
//! F-W24IP-REV-2 (m) -- the lane's scope claims were falsified by
//! its own bytes: sidecar header `(vmm_smoke only; zero
//! kernel/src/shared/init/tools bytes)` vs the `init/src/
//! loader.rs` bullet three lines later, the TRACK-U impl row's
//! zero-init claims cell vs its own re-aim cell, and the lane
//! doc omitting the loader delta entirely. FIXED: every scope
//! surface now names the loader delta in the scope line itself
//! -- sidecar header `(vmm_smoke + init/src/loader.rs
//! stage_span re-aim; zero kernel/src/shared/tools bytes)`, the
//! lane doc's diagnostics section retitled to name
//! `init/src/loader.rs` `stage_span` with the delta bullet, and
//! the TRACK-U impl row's claims cell names the re-aim.
//!
//! F-W24IP-REV-3 (n) -- the re-aim comment cited "the loader's
//! own denial line on the merged tip" naming demand 129, but no
//! committed log carries `[loader] staging demand` for this
//! lane. FIXED: the impl sidecar now carries the committed
//! provenance -- `staging demand` re-measured on the built ELFs
//! (112 PT_LOAD pages + 16 stack + 1 DDENV = 129 on the feat
//! union; 113 + 16 + 1 = 130 on the patched union), and this
//! lane re-measured the committed tree live: the runner's exact
//! rustflags produce 113 PT_LOAD pages -> staging demand 130 ==
//! capacity of `limit: 4018` (recorded in the sidecar).
//!
//! Closures (re-derived live, not just grepped):
//!  F-W24IP-REV-1 (M) -- the bound block re-parsed: `park`'s
//!      `&mut` borrow set proven at construction and struct
//!      field level, every dump read asserted `park.`-prefixed,
//!      and the defect pin's own bare-use predicate re-run on
//!      the region.
//!  F-W24IP-REV-2 (m) -- the lane's real init delta re-derived
//!      from `git diff` (init/src/loader.rs IS in
//!      base..impl-tip), then every claims surface asserted to
//!      name it with the falsified phrase gone.
//!  F-W24IP-REV-3 (n) -- `staging demand` + the counted pages
//!      present in the committed record, and the loader's denial
//!      machinery (`[loader] staging demand` print + spec
//!      ledger) re-anchored verbatim in source.
//!
//! Corr doc `docs/tracku/CORR_W24_INIT_PROGRESS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-init-progress.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_init_progress.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-INIT-PROGRESS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_INIT_PROGRESS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-init-progress.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_INIT_PROGRESS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-init-progress.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w24-init-progress";
    /// The impl lane's own base -- lane delta = base..impl tip.
    const IMPL_BASE: &str = "8be51e6b5c1ad8477ea5ee01978940a271e09cf3";
    /// The impl lane tip (merge second parent).
    const IMPL_TIP: &str = "f53e1a7f4d339c5de00f09dd667e1710b1947a80";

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

    /// `git show <base>:<path>` -- the base commit's bytes for a
    /// repo-relative path.
    fn git_show(base: &str, path: &str) -> String {
        let spec = format!("{base}:{path}");
        let out = Command::new("git")
            .args(["show", spec.as_str()])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a>..<b> -- <paths...>`.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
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

    /// `git diff --name-only <base>..HEAD -- <paths...>` for this
    /// lane's own delta.
    fn lane_diff_names(base: &str, paths: &[&str]) -> Vec<String> {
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

    /// Count bare (non-`.`-prefixed, non-word-continued)
    /// occurrences of `tok` in `region` -- the same predicate
    /// shape the frozen defect pin applies.
    fn bare_use_count(region: &str, tok: &str) -> usize {
        let bytes = region.as_bytes();
        region
            .match_indices(tok)
            .filter(|(i, _)| {
                if *i == 0 {
                    return true;
                }
                let prev = bytes[i - 1];
                prev != b'.' && !(prev.is_ascii_alphanumeric() || prev == b'_')
            })
            .count()
    }

    // === F-W24IP-REV-1: the bound block reads through park ===

    /// Re-derived: `park` mutably borrows all seven locals the
    /// pre-fix dump read bare -- `uart_rx`, `w13_script_queued`,
    /// `w13/w14/w15/w17r/w20/w21_script_off`, `w20_scq` -- at
    /// construction (ahead of `if park_bound`), typed `&'a mut`
    /// on the W15Park fields, live through the block's last
    /// `park.` use. Inside the bound region every dump read now
    /// goes through `park.` verbatim (the w24 park dump's
    /// `park.uart_rx.w24_park_state()` + six `*park.w1x_*`
    /// derefs, and init-progress's `park.uart_rx.*` getters), so
    /// the defect predicate -- zero bare uses of the borrowed
    /// locals before the last `park.` -- holds by construction.
    /// The union compiles; both dumps print the same live values.
    #[test]
    fn corr_rev1_bound_block_reborrowed() {
        let leg = read_anchor(LEG_RS);
        // The borrow set is real: W15Park's fields are `&'a mut`
        // over exactly the locals the pre-fix dump read bare.
        for needle in [
            "uart_rx: &'a mut uart16550::Uart16550",
            "script_queued: &'a mut bool",
            "w13_script_off: &'a mut usize",
            "w14_script_off: &'a mut usize",
            "w15_script_off: &'a mut usize",
            "w17_script_off: &'a mut usize",
            "w20_script_off: &'a mut usize",
            "w21_script_off: &'a mut usize",
            "w20_scq: &'a mut u64",
        ] {
            assert!(leg.contains(needle), "W15Park lost field {needle}");
        }
        // Construction precedes the bound block and binds the
        // same locals mutably (w17r local -> w17 field).
        let cons = leg
            .find("let mut park = W15Park {")
            .expect("park construction");
        let bound = leg.find("if park_bound {").expect("bound block");
        assert!(cons < bound, "park built after the bound block");
        for needle in [
            "uart_rx: &mut uart_rx",
            "script_queued: &mut w13_script_queued",
            "w13_script_off: &mut w13_script_off",
            "w14_script_off: &mut w14_script_off",
            "w15_script_off: &mut w15_script_off",
            "w17_script_off: &mut w17r_script_off",
            "w20_script_off: &mut w20_script_off",
            "w20_scq: &mut w20_scq",
            "w21_script_off: &mut w21_script_off",
        ] {
            assert!(
                leg[cons..bound].contains(needle),
                "park construction lost {needle}"
            );
        }
        // Inside the bound region (block start .. the task
        // census), the dumps read through `park.` -- the same
        // values under the same live borrows.
        let rel_end = leg[bound..]
            .find("w16_task_census(&gmap, vcpu_cptr)")
            .expect("census site");
        let region = &leg[bound..bound + rel_end];
        for needle in [
            "park.uart_rx.w24_park_state()",
            "*park.w13_script_off",
            "*park.w14_script_off",
            "*park.w15_script_off",
            "*park.w20_script_off",
            "*park.w21_script_off",
            "*park.w17_script_off",
            "park.uart_rx.ier()",
            "park.uart_rx.rdai_hold()",
            "park.uart_rx.wire_pending()",
            "park.uart_rx.rbr_full()",
            "park.uart_rx.overruns()",
            "park.uart_rx.irq_edges()",
            "park.uart_rx.rx_claimed()",
        ] {
            assert!(
                region.contains(needle),
                "bound block lost park-scoped read {needle}"
            );
        }
        // The defect predicate itself, re-run: zero bare uses of
        // the borrowed locals before the last `park.` use.
        let last_park = region
            .rfind("park.")
            .map(|i| i + "park.".len())
            .expect("a park. use in the bound block");
        let before = &region[..last_park];
        for tok in [
            "uart_rx",
            "w13_script_off",
            "w14_script_off",
            "w15_script_off",
            "w17_script_off",
            "w17r_script_off",
            "w20_script_off",
            "w21_script_off",
            "w13_script_queued",
            "w20_scq",
        ] {
            assert_eq!(
                bare_use_count(before, tok),
                0,
                "bound block reads `{tok}` bare while `park` holds \
                 it mutably borrowed"
            );
        }
        // The last `park.` use is the claimed getter -- the
        // borrow stays live through the whole block, which is
        // exactly why the bare reads could not coexist.
        assert!(
            region[last_park..].contains("rx_claimed()"),
            "rx_claimed is no longer the borrow's last use"
        );
    }

    // === F-W24IP-REV-2: every scope surface names loader ===

    /// Re-derived: the impl lane DID touch init -- `git diff`
    /// base..tip names `init/src/loader.rs` -- so a "zero init
    /// bytes" claim was false on its face. Now every claims
    /// surface names the loader delta in the scope line itself:
    /// the sidecar's LANE ADDITIONS header, the lane doc's
    /// diagnostics section, and the TRACK-U impl row's claims
    /// cell; and the falsified `zero kernel/src/shared/init`
    /// phrase is gone from all three.
    #[test]
    fn corr_rev2_scope_surfaces_name_loader() {
        // First re-derive why the claim was false: the lane's
        // real delta carries init/src/loader.rs.
        let init_delta = diff_names(IMPL_BASE, IMPL_TIP, &["init/"]);
        assert_eq!(
            init_delta,
            vec!["init/src/loader.rs".to_string()],
            "the impl lane's init delta drifted: {init_delta:?}"
        );
        // Sidecar: the scope header names the loader delta and
        // the zero-init phrasing is gone file-wide.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("zero kernel/src/shared/init"),
            "sidecar still claims zero init bytes"
        );
        assert!(
            side.contains("init/src/loader.rs stage_span re-aim"),
            "sidecar scope line omits the loader delta"
        );
        // Lane doc: names the loader delta; zero-init phrasing
        // gone file-wide.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("zero kernel/src/shared/init"),
            "lane doc still claims zero init bytes"
        );
        assert!(
            doc.contains("stage_span") && doc.contains("loader.rs"),
            "lane doc still omits the loader delta"
        );
        // TRACK-U impl row: claims cell names the re-aim; the
        // falsified phrase is gone from the row.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-init-progress");
        assert!(
            !row.contains("zero kernel/src/shared/init"),
            "TRACK-U impl row still claims zero init bytes"
        );
        assert!(
            row.contains("loader.rs") || row.contains("stage_span"),
            "TRACK-U impl row omits the loader delta"
        );
    }

    // === F-W24IP-REV-3: committed staging-demand provenance ===

    /// Re-derived: the committed record now names the
    /// measurement -- the impl sidecar carries `staging demand`
    /// with the counted pages (112 PT_LOAD + 16 stack + 1 DDENV
    /// = 129 feat-union; 113 + 16 + 1 = 130 patched union,
    /// re-measured live on this tree with the runner's exact
    /// rustflags), and the lane doc carries it too. The loader's
    /// own denial machinery is re-anchored verbatim in source
    /// (`[loader] staging demand ` print + `stage_demand` +
    /// `exceeds declared span`), and the re-aim ledger still
    /// reads 129 -> 130 -> `limit: 4018`.
    #[test]
    fn corr_rev3_demand_provenance_committed() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "staging demand",
            "112 PT_LOAD",
            "129",
            "113 PT_LOAD",
            "130",
            "limit: 4096",
        ] {
            assert!(
                side.contains(needle),
                "sidecar lost staging-demand provenance {needle}"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["staging demand", "stage_span", "limit` 4014 -> 4017"] {
            assert!(
                doc.contains(needle),
                "lane doc lost staging-demand provenance {needle}"
            );
        }
        // The machinery the citation names is real in committed
        // source: the denial line print + the demand pass + the
        // re-aim ledger.
        let ld = read_anchor(LOADER_RS);
        for needle in [
            "[loader] staging demand ",
            "exceeds declared span",
            "stage_demand",
            "demand: 129",
            "129 + 1 = demand 130",
            "limit: 4018",
        ] {
            assert!(ld.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L920): limit: 4018->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    // === defect pins + addendum ===

    /// All three `defect_*_w24ip_rev*` pins are present verbatim
    /// in the frozen review file, all three finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24ip_rev1_bound_block_borrow_conflict",
            "defect_m_w24ip_rev2_scope_claim_names_loader",
            "defect_n_w24ip_rev3_demand_provenance_committed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W24IP-REV-1", "F-W24IP-REV-2", "F-W24IP-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w24-init-progress)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
    /// `vmm_smoke/src` bytes (the F-1 reborrow itself landed on
    /// the base via corr-w24-cpuhp-online's fusion -- this lane
    /// touches records + pins only); the frozen review pin file
    /// carries zero bytes; and the review doc's pre-addendum
    /// text is byte-identical to base (append-only).
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = lane_diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = lane_diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let head_doc = read_anchor(REVIEW_DOC);
        let base_doc = git_show(&base, REVIEW_DOC);
        assert!(
            head_doc.starts_with(base_doc.as_str()),
            "the review doc's findings were edited (addendum must be append-only)"
        );
        assert!(
            head_doc.len() > base_doc.len(),
            "the corrective addendum is missing"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, the corrected lane doc/sidecar,
    /// and this lane's sidecar. No .gitignore negation this
    /// lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-init-progress |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-init-progress |"));
        assert!(
            tracker_row(&ledger, "w24-init-progress").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_init_progress;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_init_progress;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_init_progress\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-init-progress |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24IP-REV-1", "F-W24IP-REV-2", "F-W24IP-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
