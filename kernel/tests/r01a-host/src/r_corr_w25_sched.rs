//! CORRECTIVE leg -- lane `corr-w25-sched` closing the two
//! findings of the hostile review `rev-w25-sched` (verdict
//! REVISE -- 1c/0M/0m/1n, report
//! `docs/reviews/REVIEW-W25-SCHED.md`). The
//! `defect_*_w25sd_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_sched.rs assert the
//! corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). The
//! findings:
//!
//!  F-W25SD-REV-1 (C, integrator-owned) -- the merged tip's
//!      stage_span band under-provisioned the FEATURED union
//!      ELF by three slots (band 160 vs demand 163): both
//!      the ipv6 and sched prov entries claimed the same
//!      first-LOAD "117 -> 118" delta and neither re-measured
//!      the real merge. CLOSED untouched -- the integrator's
//!      rev-w25-ipv6 F-1 heal on this lane's base already
//!      carries `limit: 4051` and the verbatim union prov
//!      (146 PT_LOAD pages 120+15+11 + 16 stack + DDENV =
//!      demand 163), so the defect pin reads green at merged
//!      truth; verified, no bytes authored.
//!  F-W25SD-REV-2 (n) -- the impl lane's MODS/ROWS admits sat
//!      at admission order (`r_w25_seccomp` /
//!      `| w25-seccomp |` before sched) while the TRACK-U
//!      impl row, the admit arm comments, and the lane
//!      sidecar all claimed sorted inserts. CLOSED by
//!      re-sorting the two seats (`r_w25_sched` between
//!      `r_w25_rtc_wallclock` and `r_w25_seccomp` in MODS;
//!      `| w25-sched |` between `| w25-rtc-wallclock-rev |`
//!      and `| w25-seccomp |` in ROWS): every pre-existing
//!      sorted claim is true again instead of editing the
//!      claims -- the narrowest fix, zero other-lane row
//!      edits (n-AM35-1 class, zero functional impact).
//!
//! No corrective carrier re-run is owed: both findings are
//! record-class (a provenance chain already healed
//! integrator-side, and a two-line admit re-sort in the
//! successor_admits tables) -- no emitted bytes change, so
//! the committed carrier stays the runtime evidence under
//! the frozen pins, and each fix's obligation is re-derived
//! host-side below. Zero kernel/src/shared/init/libveridian/
//! vmm_smoke/tools bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SCHED.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sched.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-sched/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sched.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SCHED.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sched.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sched.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sched.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-sched";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`e84a710c5`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `61dcd4de9`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "935d6f8768acea2b4c9076d9e1ff0af036be9e79";
    fn merge_base() -> String {
        "e84a710c5c596bca54977a6474a09e254f795f92".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = loader
            .lines()
            .position(|l| l.contains("base: 3840"))
            .expect("base: 3840 spec row");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse::<u64>().ok())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    // === F-W25SD-REV-1: the band covers the real union
    //     demand (integrator-healed, verified) ===

    /// Re-derived: the live stage_span band admits the merged
    /// FEATURED union ELF's demand -- `limit: >= 4051` gives
    /// >= 163 slots from `base: 3840`, and the loader's own
    /// provenance chain records the real union numbers (146
    /// PT_LOAD pages 120+15+11 + 16 stack + DDENV = demand
    /// 163). The belt arithmetic is recomputed live: a
    /// 163-page stage fits iff base + 163 <= limit.
    #[test]
    fn corr_rev1_stage_span_band_covers_union_demand() {
        let loader = read_anchor(LOADER_RS);
        let limit = live_stage_span_limit(&loader);
        // The merged-tip union demand, re-derived from the
        // prov chain's own numbers: 146 PT_LOAD pages + 16
        // stack + 1 DDENV.
        let demand = 146u64 + 16 + 1;
        assert_eq!(demand, 163, "union demand arithmetic drifted");
        // The belt (`stage >= spec.stage_span.limit` refuses)
        // admits a 163-page stage iff base + 163 <= limit.
        assert!(
            3888 + demand <= limit,
            "band 3888..{limit} still under-covers union demand {demand} \
             ({} slots)",
            limit - 3888
        );
        // The prov chain records the real union numbers
        // verbatim (the integrator's rev-w25-ipv6 F-1 heal).
        assert!(
            loader.contains("146 PT_LOAD"),
            "union PT_LOAD count unrecorded"
        );
        assert!(loader.contains("demand 163"), "union demand unrecorded");
        assert!(
            loader.contains("120+15+11"),
            "union PT_LOAD split unrecorded"
        );
    }

    // === F-W25SD-REV-2: the admits sit at their sorted
    //     seats, so every sorted-claim surface is true ===

    /// Re-derived: the impl lane's admits sit at the sorted
    /// seats inside the successor_admits tables -- MODS
    /// `r_w25_rtc_wallclock` < `r_w25_sched` < `r_w25_seccomp`
    /// and ROWS `| w25-rtc-wallclock-rev |` < `| w25-sched |`
    /// < `| w25-seccomp |`, each the literal next-entry seat
    /// the lane's own sorted-insert claims name. The claims
    /// themselves are re-read on all three named surfaces
    /// (TRACK-U impl row, the arm comments on the moved
    /// lines, the lane sidecar) and each is now honest --
    /// the bytes sorted `sched < seccomp` everywhere they
    /// claimed to be.
    #[test]
    fn corr_rev2_mods_rows_sorted_admit() {
        let lib = read_anchor(LIB);
        // The admit tables' literal order is the defect's
        // subject: extract the three-entry windows around the
        // sched seats and verify the seats sorted.
        let seq: Vec<&str> = lib
            .lines()
            .map(|l| l.trim())
            .filter(|l| l.starts_with("\"r_w25_") || l.starts_with("\"| w25-"))
            .collect();
        let window = |needle: &str| -> (usize, &str, &str) {
            let at = seq
                .iter()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} absent"));
            (
                at,
                seq[at.saturating_sub(1).min(at)],
                seq.get(at + 1).copied().unwrap_or(""),
            )
        };
        // sched < seccomp is real: the ascii prefix 'c' < 'e'.
        assert!("r_w25_sched" < "r_w25_seccomp");
        assert!("| w25-sched |" < "| w25-seccomp |");
        // MODS: rtc_wallclock < sched < seccomp, adjacent.
        let (m, m_prev, m_next) = window("\"r_w25_sched\"");
        assert!(
            m_prev.contains("\"r_w25_rtc_wallclock\""),
            "MODS predecessor of the sched seat is {m_prev}"
        );
        assert!(
            m_next.contains("\"r_w25_seccomp\""),
            "MODS successor of the sched seat is {m_next}"
        );
        assert!(m > 0, "sched MODS seat not found");
        // ROWS: rtc-wallclock-rev < sched < seccomp, adjacent.
        let (_, r_prev, r_next) = window("\"| w25-sched |\"");
        assert!(
            r_prev.contains("\"| w25-rtc-wallclock-rev |\""),
            "ROWS predecessor of the sched seat is {r_prev}"
        );
        assert!(
            r_next.contains("\"| w25-seccomp |\""),
            "ROWS successor of the sched seat is {r_next}"
        );
        // The TRACK-U impl row's sorted-insert claims name
        // exactly those neighbors -- now true on the bytes.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-sched");
        assert!(row.contains("sorted MODS insert after `r_w25_rtc_wallclock`"));
        assert!(row.contains("sorted ROWS insert after `| w25-rtc-wallclock-rev |`"));
        // The moved lines' own arm comments claim "admitted
        // sorted" -- true on the bytes.
        let moved = seq
            .iter()
            .filter(|l| l.contains("\"r_w25_sched\"") || l.contains("\"| w25-sched |\""))
            .collect::<Vec<_>>();
        for l in moved {
            assert!(l.contains("admitted sorted"), "arm comment drifted: {l}");
        }
        // The lane sidecar's "MODS/ROWS sorted inserts still
        // adjacent-correct" claim is honest again.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("sorted inserts still adjacent-correct"));
    }

    // === defect pins + addendum ===

    /// The two `defect_*_w25sd_rev*` pins are present
    /// verbatim in the frozen review file, the two finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the two findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_C_w25sd_rev1_stage_span_band",
            "defect_n_w25sd_rev2_mods_rows_sorted_admit",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W25SD-REV-1", "F-W25SD-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sched)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "addendum must close exactly the two findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke/src`
    /// /`tools` bytes -- a pure record-surface lane -- and the
    /// frozen review pin file carries zero bytes in the delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "vmm_smoke",
                "tools",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, and the lane surfaces the lane touched.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-sched |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-sched |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sched;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sched;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_sched\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-sched |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25SD-REV-1", "F-W25SD-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        // lib.rs + the ledger carry pre-existing non-ASCII
        // outside this lane's rows -- the authored rows are
        // ASCII.
        assert!(
            tracker_row(&ledger, "corr-w25-sched").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_sched") || l.contains("| corr-w25-sched |"))
        {
            assert!(line.is_ascii(), "non-ASCII corr admit: {line}");
        }
        for needle in ["\"r_w25_sched\"", "\"| w25-sched |\""] {
            let line = lib
                .lines()
                .find(|l| l.trim_start().starts_with(needle))
                .expect("the re-sorted seat line");
            assert!(line.is_ascii(), "non-ASCII re-sorted seat: {line}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-sched/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sched/**/*.log",
            "!kernel/logs/corr-w25-sched/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
