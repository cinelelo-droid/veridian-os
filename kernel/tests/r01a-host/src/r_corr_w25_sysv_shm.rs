//! CORRECTIVE leg -- lane `corr-w25-sysv-shm` closing the
//! six findings of the hostile review `rev-w25-sysv-shm`
//! (verdict REVISE -- 0c/0M/1m/5n, report
//! `docs/reviews/REVIEW-W25-SYSV-SHM.md`, merged at
//! `5f806601d`). The `defect_*_w25ss_rev{1..6}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs` assert
//! the corrected states; all six flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-sysv-shm)` section closes the
//! report).
//!
//! Findings + closures (record-domain only -- the lane
//! delta carries zero code bytes):
//!  F-W25SS-REV-1 (m) -- the `get`/`at` stage marks emit
//!      unconditionally BEFORE their abort checks (init.c
//!      `w25ss get id=` precedes `if (!get_ok)`; `w25ss at
//!      va=` precedes `if (!at_ok)`), so on the advertised
//!      ENOSYS bound the wire would carry both the stage
//!      mark and the `<stage> fail` line and the aborted
//!      leg still counts its stage -- falsifying the doc's
//!      never-counts claim. CLOSED: the lane doc re-scopes
//!      the claim to the fail-mark level (the arm excludes
//!      the `<stage> fail` line itself) and discloses the
//!      get/at emit order; the persona code is unchanged.
//!  F-W25SS-REV-2 (n) -- the doc's chain head claimed
//!      "sixteen census-armed stages plus the uncounted
//!      `init`/`all` bookends" -- init/all ARE armed
//!      counters (w25ss_ini/w25ss_all; ini=/all= fields in
//!      the done print) and 16+2=18 != the enumerated 17.
//!      CLOSED: the doc names all seventeen armed marks.
//!  F-W25SS-REV-3 (n) -- the impl sidecar attributed
//!      :44351's shredded leading byte to interleave before
//!      printk-mute landed; the carrier's own garbled mute
//!      mark (:43179, rc=1) lands ~1172 lines EARLIER.
//!      CLOSED: the sidecar names the post-mute host-side
//!      print-interleave class with the :43179 cite.
//!  F-W25SS-REV-4 (n) -- the sidecar's gcc gate record bound
//!      the unused-helper warnings to a `-fsyntax-only`
//!      invocation that emits zero warnings (no codegen ->
//!      no -Wunused-function). CLOSED: the record binds the
//!      three warnings (w25_nanosleep/w25_execve/w25_dup2,
//!      all in the byte-identical shared w25-proc-uart.h) to
//!      the pack script's real -Os build.
//!  F-W25SS-REV-5 (n) -- the doc's `all` bullet enumerated
//!      "the byte compares" (plural) among the aggregate's
//!      sources; only the parent's b2a feeds a field (a
//!      failed child chk still prints `all ok=1`). CLOSED:
//!      the bullet scopes to the parent's compare and
//!      discloses chk's non-aggregation.
//!  F-W25SS-REV-6 (n) -- the doc's "verbatim carrier record"
//!      block repaired the :44351 mangled byte (`veridian-ldd`
//!      where the carrier carries `ver1idian-ldd`). CLOSED:
//!      the block quotes the carrier bytes verbatim.
//!
//! All six are claim-text corrections on
//! `docs/tracku/W25_SYSV_SHM.md` and
//! `kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`; no
//! corrective carrier re-run is owed (wire bytes unchanged)
//! and the committed carrier stays the runtime evidence
//! under the frozen pins. Zero `kernel/src`/`shared`/`init`/
//! `libveridian`/`vmm_smoke`/`tools` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SYSV_SHM.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sysv-shm.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-sysv-shm/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sysv_shm.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-SHM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SYSV_SHM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sysv-shm.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SHM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvshm-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvshm-initramfs.sh";
    const MARK: &str = "corr-w25-sysv-shm";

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

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`4a61d37da`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `60160baa9`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "a14fc8f53e83f1bfed01f42901b4b6f775208f6e";
    fn merge_base() -> String {
        "4a61d37da835e6e5254714dda4a0b9e60cce97eb".to_string()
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

    // === F-W25SS-REV-1: the claim is re-scoped to the
    //        fail-mark level; the get/at emit order is
    //        disclosed, not hidden.

    /// Re-derived: the persona's get/at stage emits still sit
    /// unconditionally before their abort checks (the code is
    /// unchanged -- the fix is claim scope), frk/cat keep the
    /// honest fail-mark-only shape, the census arm still
    /// excludes the `<stage> fail` line at both scan sites,
    /// and the lane doc's census paragraph no longer claims
    /// an abort is uncountable -- it binds the exclusion to
    /// the fail line and names the get/at emit order.
    #[test]
    fn corr_rev1_claim_scoped_to_fail_marks() {
        let init = read_anchor(INIT_C);
        // The defect mechanism is still present and pinned as
        // such: get emits its stage mark before `!get_ok` gates
        // the fail emit; at likewise.
        assert!(
            line_idx(&init, "veridian-ldd guest: w25ss get id=")
                < line_idx(&init, "veridian-ldd guest: w25ss get fail rc="),
            "get emit order changed -- the defect's re-anchor"
        );
        assert!(
            line_idx(&init, "veridian-ldd guest: w25ss at va=") < line_idx(&init, "w25ss at fail"),
            "at emit order changed -- the defect's re-anchor"
        );
        assert!(init.contains("if (!get_ok)") && init.contains("if (!at_ok)"));
        // The honest stages keep fail-mark-only emit.
        assert!(line_idx(&init, "w25ss frk fail") < line_idx(&init, "w25ss frk rc="));
        assert!(line_idx(&init, "w25sc cat fail") < line_idx(&init, "w25sc cat va="));
        // The census arm still excludes the fail lines at both
        // counting sites.
        let leg = read_anchor(LEG_RS);
        for fail in ["init fail", "get fail", "at fail", "frk fail", "cat fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The doc's corrected claim: the exclusion binds the
        // fail line, and the get/at emit order is disclosed.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("line is excluded from its stage's count"),
            "fail-mark-level claim missing"
        );
        assert!(
            doc.contains("the wire would carry both"),
            "get/at emit-order disclosure missing"
        );
        assert!(
            doc.contains("exclusion binds the fail line itself"),
            "exclusion scope not bound to the fail line"
        );
    }

    // === F-W25SS-REV-2: the doc names the seventeen armed
    //        marks (ini/all are armed counters).

    /// Re-derived: all seventeen marks are census-armed --
    /// the leg carries seventeen counters at two sites each
    /// and the done print fields ini=/all= among the
    /// seventeen; the doc's chain head enumerates every
    /// armed name.
    #[test]
    fn corr_rev2_seventeen_armed_marks_named() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25ss_ini += 1",
            "w25ss_get += 1",
            "w25ss_at += 1",
            "w25ss_frk += 1",
            "w25ss_nt3 += 1",
            "w25ss_b2a += 1",
            "w25ss_rp += 1",
            "w25ss_nt1 += 1",
            "w25ss_dt += 1",
            "w25ss_nt0 += 1",
            "w25ss_rm += 1",
            "w25ss_rmv += 1",
            "w25ss_all += 1",
            "w25sc_cat += 1",
            "w25sc_chk += 1",
            "w25sc_wr += 1",
            "w25sc_cdt += 1",
        ] {
            assert_eq!(
                leg.matches(counter).count(),
                2,
                "{counter} missing a scan site"
            );
        }
        // ini/all ride the armed counters and the done-print
        // fields.
        assert!(leg.contains("w25ss done: ini="));
        let doc = read_anchor(LANE_DOC);
        let head_at = doc.find("seventeen-mark chain").expect("chain head");
        let head = &doc[head_at..doc.len().min(head_at + 600)];
        for armed in [
            "ini", "get", "at", "frk", "nt3", "b2a", "rp", "nt1", "dt", "nt0", "rm", "rmv", "all",
            "cat", "chk", "wr", "cdt",
        ] {
            assert!(
                head.contains(&format!("{armed}/"))
                    || head.contains(&format!("{armed};"))
                    || head.contains(&format!(" {armed}")),
                "armed mark {armed} not named in the chain head"
            );
        }
        assert!(
            head.contains("all seventeen marks\ncensus-armed")
                || head.contains("all seventeen marks census-armed"),
            "the corrected arithmetic is absent"
        );
        assert!(head.contains("w25ss_ini") && head.contains("w25ss_all"));
        // The census recount is still seventeen fields.
        let log = read_anchor(LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25ss done: ini="))
            .expect("census line");
        assert_eq!(done.matches('=').count(), 17, "census field count != 17");
    }

    // === F-W25SS-REV-3: the sidecar attributes the byte loss
    //        to the post-mute class.

    /// Re-derived: the carrier's own garbled printk-mute mark
    /// lands at :43179 with rc=1 (the mute succeeded) ~1172
    /// lines BEFORE the :44351 echo-off shred, and the
    /// sidecar's annotation now names the post-mute
    /// host-side interleave class with the :43179 cite.
    #[test]
    fn corr_rev3_attribution_post_mute() {
        let log = read_anchor(LOG);
        // The chronology itself is the re-anchor: the mute's
        // garbled mark precedes the echo-off loss line.
        let mute = line_idx(&log, "prhintk-omute");
        let loss = line_idx(&log, "ver1idian");
        assert!(mute < loss, "mute/loss ordering drifted");
        assert!(log.contains("prhintk-omute  rc=1w"));
        assert_eq!(loss - mute, 1172, "the loss is not ~1172 lines post-mute");
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("post-mute host-side print interleave"),
            "sidecar does not name the post-mute class"
        );
        assert!(side.contains("43179"), "the mute cite is gone");
        assert!(side.contains("rc=1"), "the mute's rc is gone");
        assert!(side.contains("ver1idian-ldd guest: w25hz echo-off rc=0"));
    }

    // === F-W25SS-REV-4: the gate record binds the warnings
    //        to the compile that emits them.

    /// Re-derived: the sidecar's gcc record keeps the
    /// `-fsyntax-only` invocation but now records zero
    /// warnings for it (no codegen -> no -Wunused-function)
    /// and binds the three named helper warnings to the pack
    /// script's real -Os build.
    #[test]
    fn corr_rev4_gate_record_binds_warnings() {
        let side = read_anchor(LANE_SIDECAR);
        let pack = read_anchor(PACK_SH);
        // The real compile that emits the warning set.
        assert!(pack.contains("-Wall -Wextra"), "pack CFLAGS gone");
        assert!(pack.contains("-Os"), "pack -Os gone");
        assert!(pack.contains("gcc $CFLAGS -o"), "pack compile line gone");
        // The record keeps the checked invocation and binds
        // the warning set to the real build.
        assert!(side.contains("-fsyntax-only"), "gate record gone");
        assert!(
            side.contains("zero warnings"),
            "the record does not bound -fsyntax-only to zero warnings"
        );
        for helper in ["w25_nanosleep", "w25_execve", "w25_dup2"] {
            assert!(side.contains(helper), "record dropped warning {helper}");
        }
        assert!(
            side.contains("pack script's real -Os"),
            "warnings not bound to the real -Os build"
        );
    }

    // === F-W25SS-REV-5: the `all` bullet scopes to the
    //        parent's byte compare.

    /// Re-derived: the persona's `all` aggregate emit still
    /// carries no chk field (the child's verdict feeds no
    /// aggregate field) and the doc's `all` bullet now scopes
    /// the compare claim to the parent's b2a while naming
    /// chk's non-aggregation; the carrier's `all` line stays
    /// verbatim.
    #[test]
    fn corr_rev5_all_scoped_to_parent_compare() {
        let init = read_anchor(INIT_C);
        // Re-anchors: the aggregate emit has no chk field and
        // the child's eq mark is emitted but unaggregated.
        let all_emit = init
            .lines()
            .find(|l| l.contains("w25ss all get="))
            .expect("aggregate emit");
        assert!(!all_emit.contains("chk"), "chk joined the aggregate");
        assert!(init.contains("veridian-ldd guest: w25sc chk eq="));
        // The frozen wire line is unchanged.
        let log = read_anchor(LOG);
        assert!(log.contains("w25ss all get=1 at=1 frk=1 nt3=1 b2a=1"));
        assert!(log.contains("w25sc chk eq=1"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("the parent's b2a byte compare"),
            "the aggregate is not scoped to the parent compare"
        );
        assert!(
            doc.contains("feeds no `all` field"),
            "chk's non-aggregation is not disclosed"
        );
    }

    // === F-W25SS-REV-6: the evidence block quotes the
    //        carrier bytes verbatim.

    /// Re-derived: the carrier's :44351 line carries
    /// `ver1idian-ldd` (the leading byte shredded on the
    /// wire) and the doc's verbatim block now quotes exactly
    /// those bytes.
    #[test]
    fn corr_rev6_quote_is_carrier_verbatim() {
        let log = read_anchor(LOG);
        assert!(log.contains("ver1idian-ldd guest: w25hz echo-off"));
        assert!(!log.contains("veridian-ldd guest: w25hz echo-off"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("[guest] ver1idian-ldd guest: w25hz echo-off rc=0"),
            "the doc does not quote the carrier's bytes verbatim"
        );
    }

    // === The six defect pins + finding ids are intact; the
    //        addendum closes exactly the six findings.

    /// The six `defect_*_w25ss_revN` pin names exist verbatim
    /// in the frozen review pin file, the six finding ids
    /// exist in the review doc, and the append-only
    /// corrective addendum marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25ss_rev1_abort_counts_stage",
            "defect_n_w25ss_rev2_bookends_are_armed",
            "defect_n_w25ss_rev3_echo_off_loss_attribution",
            "defect_n_w25ss_rev4_fsyntax_warnings_misbound",
            "defect_n_w25ss_rev5_all_aggregate_drops_chk",
            "defect_n_w25ss_rev6_echo_off_quote_normalized",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SS-REV-1",
            "F-W25SS-REV-2",
            "F-W25SS-REV-3",
            "F-W25SS-REV-4",
            "F-W25SS-REV-5",
            "F-W25SS-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sysv-shm)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
    }

    // === Scope guard: record surfaces only -- zero code
    //        bytes anywhere in the lane delta.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`,
    /// `vmm_smoke`, or `tools` bytes; the frozen review pin
    /// file is byte-identical; every touched path is a
    /// declared record surface.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "vmm_smoke",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SYSV-SHM.md",
            "docs/tracku/CORR_W25_SYSV_SHM.md",
            "docs/tracku/W25_SYSV_SHM.md",
            "kernel/logs/solo-integration/corr-w25-sysv-shm.cmd.txt",
            "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_sysv_shm.rs",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-sysv-shm/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, US-ASCII, the review addendum marked, and the
    /// `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-sysv-shm |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-sysv-shm |"));
        assert!(
            tracker_row(&ledger, "w25-sysv-shm").is_ascii()
                && tracker_row(&ledger, "corr-w25-sysv-shm").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sysv_shm;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sysv_shm;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_sysv_shm\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-sysv-shm |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SS-REV-1",
            "F-W25SS-REV-2",
            "F-W25SS-REV-3",
            "F-W25SS-REV-4",
            "F-W25SS-REV-5",
            "F-W25SS-REV-6",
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
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-sysv-shm/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sysv-shm/**/*.log",
            "!kernel/logs/corr-w25-sysv-shm/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
