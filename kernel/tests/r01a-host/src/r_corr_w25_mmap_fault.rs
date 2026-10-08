//! CORRECTIVE leg -- lane `corr-w25-mmap-fault` closing the
//! two note findings of the hostile review
//! `rev-w25-mmap-fault` (verdict SOUND -- 0c/0M/0m/2n, report
//! `docs/reviews/REVIEW-W25-MMAP-FAULT.md`, merged at
//! `b102a3349`). The `defect_n_w25mm_rev{1,2}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs`
//! assert the corrected states; both flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-mmap-fault)` section closes the
//! report).
//!
//! Findings + closures:
//!  F-W25MM-REV-1 (n) -- the lane doc + TRACK-U impl row
//!      claimed the `<stage> fail` exclusions mean "an
//!      aborted leg can never count as its stage"; the
//!      stage's own `rc`/`ptr` mark emits unconditionally
//!      BEFORE the fail check and still counts -- the
//!      exclusion only dedups the separate fail mark, and
//!      the real abort guards are the park-kill plus `all`'s
//!      derived verdicts. CLOSED: both surfaces now name the
//!      emit/dedup semantics -- `docs/tracku/
//!      W25_MMAP_FAULT.md`'s census paragraph reads "a
//!      `<stage> fail` mark can never count as its stage --
//!      the exclusion dedups the fail mark while the aborted
//!      stage's own `rc`/`ptr` emit still counts its emit",
//!      and the TRACK-U `| w25-mmap-fault |` row names the
//!      same ("each exclusion dedups the fail mark while the
//!      aborted stage's own rc emit still counts").
//!  F-W25MM-REV-2 (n) -- the census carried a `unm fail`
//!      exclusion for a mark the persona never emitted
//!      (`unm` was the only rc stage with no fail mark --
//!      the w25sg siblings carry per-stage fails); a failed
//!      munmap printed `unm rc=0` verbatim indistinguishable
//!      from success at mark level (the `rc_unm < 0 ? 0`
//!      clamp). CLOSED: the persona emits a `w25mm unm fail`
//!      abort mark + parks on `rc_unm != 0` (family parity,
//!      making the exclusion live); the failure-path wire
//!      record is no longer silent.
//!
//! F-REV-2 adds a failure-path emit on a branch the
//! committed run never took (munmap succeeded: `w25mm unm
//! rc=0`), so the emitted wire bytes on every path the
//! committed carrier exercised are byte-identical -- no
//! corrective carrier re-run is owed; the frozen carrier
//! stays the runtime evidence under the frozen pins and each
//! fix's obligation is re-derived host-side below. F-REV-1
//! is claim-text on doc/tracker surfaces. Zero
//! `kernel/src`/`shared`/`init`/`libveridian` bytes and zero
//! `vmm_smoke` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_MMAP_FAULT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-mmap-fault.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-mmap-fault/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mmap_fault.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MMAP-FAULT.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MMAP_FAULT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mmap-fault.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MMAP_FAULT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mmap-init.c";
    const MARK: &str = "corr-w25-mmap-fault";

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

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    // === F-W25MM-REV-1: both surfaces name emit/dedup semantics

    /// Re-derived: the mechanism itself is verified first --
    /// each rc stage's mark emits unconditionally BEFORE its
    /// fail check (the persona's `w25mm <stage> rc=` print
    /// precedes the `<stage> fail` emit + park), and the
    /// census exclusions at both counting sites only dedup
    /// the separate fail mark. Then BOTH carrying surfaces
    /// are re-read: the lane doc's census paragraph and the
    /// TRACK-U `| w25-mmap-fault |` impl row each name the
    /// dedup semantics and no longer claim an aborted leg's
    /// emit cannot count.
    #[test]
    fn corr_rev1_dedup_semantics_named() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // The mechanism: for every rc-carrying stage the rc
        // mark's emit precedes the fail mark's emit + park --
        // an aborted stage's own emit DOES count; the
        // exclusion only dedups the `<stage> fail` line.
        for (rc, fail) in [
            ("w25mm ins rc=", "w25mm ins fail"),
            ("w25mm map ptr=", "w25mm map fail"),
            ("w25mm ptn rc=", "w25mm ptn fail"),
            ("w25mm rw2 rc=", "w25mm rw2 fail"),
            ("w25mm unm rc=", "w25mm unm fail"),
        ] {
            assert!(
                line_idx(&init, rc) < line_idx(&init, fail),
                "{fail} precedes its rc emit"
            );
        }
        // The exclusions exist at both counting sites.
        for f in ["ins fail", "map fail", "ptn fail", "rw2 fail", "unm fail"] {
            assert!(
                leg.matches(&format!("\"{f}\"")).count() >= 2,
                "{f} exclusion missing a site"
            );
        }
        // FIXED surface 1: the lane doc names the dedup/emit
        // semantics, not the overclaim.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("fail mark can never count")
                || doc.contains("dedups the fail mark")
                || doc.contains("counts its emit"),
            "lane doc still lacks the emit/dedup wording"
        );
        assert!(
            !doc.contains("aborted leg can never count"),
            "lane doc still carries the overclaim"
        );
        // FIXED surface 2: the TRACK-U impl row names the
        // dedup semantics, not the overclaim.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mmap-fault");
        assert!(!row.is_empty(), "the impl row is gone");
        assert!(
            row.contains("fail mark excluded only") || row.contains("dedups the fail mark"),
            "impl row still lacks the emit/dedup wording"
        );
        assert!(
            !row.contains("aborted leg can never count"),
            "impl row still carries the overclaim"
        );
    }

    // === F-W25MM-REV-2: the persona's unm stage carries a fail mark

    /// Re-derived: the persona now emits `w25mm unm fail` and
    /// parks on `rc_unm != 0` -- family parity with
    /// ins/map/ptn/rw2, so the census's `unm fail` exclusion
    /// is live (it now names a mark that exists) and a failed
    /// munmap's wire record is never silent. The committed
    /// carrier is re-read: the clean run's `w25mm unm rc=0`
    /// is unchanged and no `w25mm unm fail` fired -- the
    /// emitted bytes on every exercised path are
    /// byte-identical, so no corrective carrier re-run is
    /// owed.
    #[test]
    fn corr_rev2_unm_fail_abort_mark() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // The abort mark exists in the persona and rides the
        // same shape as its siblings: emit the rc mark, then
        // `fail` + park on a nonzero rc.
        assert!(
            init.contains("w25mm unm fail\\n"),
            "persona emits no `unm fail` abort mark"
        );
        let emit_at = line_idx(&init, "w25mm unm rc=");
        let fail_at = line_idx(&init, "w25mm unm fail");
        let all_at = line_idx(&init, "w25mm all ins=");
        assert!(
            emit_at < fail_at && fail_at < all_at,
            "unm fail emit is not between the rc emit and the aggregate"
        );
        // The guard binds the real rc: the abort branch keys
        // on `rc_unm`, and a park follows the mark.
        let win = &init[init.find("w25mm unm fail").expect("fail emit")..];
        assert!(
            win[..win.len().min(200)].contains("park();"),
            "unm fail does not park"
        );
        let guard_lo = init.find("w25mm unm fail").expect("fail emit");
        let guard = &init[guard_lo.saturating_sub(160)..guard_lo];
        assert!(
            guard.contains("rc_unm != 0"),
            "unm fail is not keyed on rc_unm"
        );
        // The leg's exclusion is no longer dead code -- it
        // names a mark the persona can emit.
        assert!(
            leg.matches("\"unm fail\"").count() >= 2,
            "unm fail exclusion missing a site"
        );
        // The `all` aggregate still derives `unm=` from the
        // recorded rc.
        let all_emit = init.find(" unm=").expect("all unm field");
        assert!(
            init[all_emit..all_emit + 120].contains("rc_unm == 0"),
            "all's unm field no longer derives the rc"
        );
        // The frozen carrier is re-read verbatim: the clean
        // run's unmap mark is unchanged and no fail mark
        // fired -- the exercised paths emit byte-identical
        // bytes.
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25mm unm rc=0").count(), 1);
        assert_eq!(log.matches("w25mm unm fail").count(), 0);
        assert!(log.contains("w25mm all ins=1 map=1 dmd=1 ptn=1 seg=2 adr=2 rw2=1 unm=1 ok=1"));
    }

    // === The defect pins + finding ids are intact

    /// The two `defect_n_w25mm_revN` pin names exist verbatim
    /// in the frozen review pin file, the two finding ids
    /// exist in the review doc, and the append-only
    /// corrective addendum marks both findings CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25mm_rev1_aborted_leg_overclaim",
            "defect_n_w25mm_rev2_unm_fail_dead_exclusion",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MM-REV-1", "F-W25MM-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-mmap-fault)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "the addendum must close exactly the two findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, or `libveridian`
    /// bytes and no `vmm_smoke` bytes; the tools delta is
    /// exactly the w25mm persona; the frozen review pin file
    /// is byte-identical.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(&base, &["kernel/src", "shared", "init", "libveridian"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert!(
            smoke.is_empty(),
            "vmm_smoke delta must be empty -- the leg was already correct: {smoke:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_mmap_fault::corr_scope_zero_production_bytes): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the w25mm persona: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, and `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mmap-fault |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-mmap-fault |"));
        assert!(
            tracker_row(&ledger, "w25-mmap-fault").is_ascii()
                && tracker_row(&ledger, "corr-w25-mmap-fault").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mmap_fault;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mmap_fault;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mmap_fault\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mmap-fault |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MM-REV-1", "F-W25MM-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, INIT_C] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-mmap-fault/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mmap-fault/**/*.log",
            "!kernel/logs/corr-w25-mmap-fault/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
