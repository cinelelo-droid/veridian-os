//! CORRECTIVE leg -- lane `corr-w24-boot-gen3` closing the
//! three findings of the hostile review `rev-w24-boot-gen3`
//! (verdict REVISE -- 0c/0M/1m/2n, report
//! `docs/reviews/REVIEW-W24-BOOT-GEN3.md`). The
//! `defect_*_w24bg3_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_boot_gen3.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). All three
//! findings are record/pin-strength class -- a bound that
//! under-asserts its claim, a missing committed run header,
//! and an evidence enumeration that read as directly-observed
//! -- so they close on the impl lane's own surfaces (the impl
//! pin file, the missing `.cmd.txt`, the lane doc, and the
//! lane's TRACK-U row); the mechanism was never in doubt (the
//! review re-derived every substantive claim verbatim sound
//! and all three refutation targets survive).
//!
//!  F-W24BG3-REV-1 (m) -- the impl pin's
//!      `carrier_gen3_completes_init` asserted `conprobe done`
//!      `>= 3` while the lane doc and the pin's own docstring
//!      claim the init probe pass on EVERY generation (the
//!      carrier carries exactly 4): a carrier missing gen-3's
//!      own pass stayed green. The bound now reads `>= 4`.
//!  F-W24BG3-REV-2 (n) -- `carrier-release.gen2-write-bound.
//!      log` was the only one of four carriers with no
//!      committed `.cmd.txt` run header. The record is now
//!      committed beside it with `iter1_log_sha256` equal to
//!      the live artifact hash and un-derivable fields marked
//!      `unrecorded`.
//!  F-W24BG3-REV-3 (n) -- the lane doc + TRACK-U row
//!      enumerated `exec /bin/sh` among gen-3's observed
//!      userspace evidence where no contiguous exec/sh line
//!      exists in the carrier for any generation. Both
//!      surfaces now name the transitive evidence class
//!      (the staged stream was consumed in full and `reboot
//!      -f` executed).
//!
//! No corrective carrier re-run is owed: every byte the
//! findings cite is already on the four committed carriers
//! (`kernel/logs/w24-boot-gen3/`), so those carriers stay the
//! runtime evidence under the frozen pins and each
//! correction's obligation is re-derived host-side below.
//! Zero kernel/src/shared/init/libveridian/tools/vmm_smoke
//! bytes.
//!
//! Corr doc `docs/tracku/CORR_W24_BOOT_GEN3.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-boot-gen3.cmd.txt`;
//! gate logs `kernel/logs/corr-w24-boot-gen3/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_boot_gen3.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_boot_gen3.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_boot_gen3.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-BOOT-GEN3.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_BOOT_GEN3.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-boot-gen3.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_BOOT_GEN3.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-boot-gen3.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log";
    const WB_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.log";
    const WB_CMD: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.cmd.txt";
    const MARK: &str = "corr-w24-boot-gen3";

    /// Line-numbered (0-based) matches of `needle` in `src`.
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// COM1 byte stream: every `[guest]` payload concatenated.
    fn com1_stream(log: &str) -> String {
        let mut s = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                s.push_str(&l[i + 8..]);
                s.push('\n');
            }
        }
        s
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

    /// The TRACK-U row text for `label` (single-line rows).
    fn tracku_row<'a>(tracker: &'a str, label: &str) -> &'a str {
        tracker.lines().find(|l| l.starts_with(label)).unwrap_or("")
    }

    // === F-W24BG3-REV-1: the conprobe bound covers every
    //     generation ===

    /// Re-derived on the frozen canonical carrier: the com1
    /// stream carries exactly FOUR `conprobe done` prints, one
    /// per generation, and the fourth sits inside gen-3's own
    /// window (after `w17r reset commit n=3`). The corrected
    /// impl pin asserts `>= 4` -- a carrier missing gen-3's
    /// own pass now fails it.
    #[test]
    fn corr_rev1_conprobe_bound_covers_all_generations() {
        // Carrier re-derivation: four probe passes exist and
        // the fourth is gen-3's own.
        let log = read_anchor(LOG);
        let com1 = com1_stream(&log);
        assert_eq!(
            com1.matches("conprobe done").count(),
            4,
            "canonical conprobe census drifted"
        );
        let commit3 = *line_hits(&log, "w17r reset commit n=3")
            .last()
            .expect("commit 3 print missing");
        let gen3_hits = line_hits(&log, "w21 conprobe done")
            .into_iter()
            .filter(|&i| i > commit3)
            .count();
        assert_eq!(gen3_hits, 1, "gen-3's own conprobe print missing");
        // FIXED surface: the impl pin's bound covers all four
        // generations; the under-asserting `>= 3` is gone.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("conprobe done\").count() >= 4")
                || pin.contains("conprobe done\").count() == 4"),
            "impl pin still under-asserts `conprobe done`"
        );
        assert!(
            !pin.contains("conprobe done\").count() >= 3"),
            "the under-asserting >= 3 bound survives"
        );
    }

    // === F-W24BG3-REV-2: the write-bound record verifies the
    //     committed log ===

    /// Re-derived live: `sha256sum` of the committed
    /// `carrier-release.gen2-write-bound.log` equals the
    /// `iter1_log_sha256=` field of the newly committed
    /// `.cmd.txt` -- the artifact is cross-verifiable the same
    /// way the other three carriers are. The record's
    /// terminal-marker + exit fields agree with the log's own
    /// last line (`exiting; teardown via SYS_PROCESS_EXIT`),
    /// the reconstruction is attributed to this lane, and the
    /// fields that cannot be re-derived are honestly marked
    /// `unrecorded` rather than fabricated.
    #[test]
    fn corr_rev2_write_bound_record_verifies_log() {
        // Carrier re-anchor: the committed log itself.
        let wb = read_anchor(WB_LOG);
        assert_eq!(wb.lines().count(), 855_726, "write-bound carrier drifted");
        // Re-derive the committed artifact's sha256 live.
        let out = Command::new("sha256sum")
            .arg(repo_root().join(WB_LOG))
            .output()
            .expect("sha256sum of committed log");
        let stdout = String::from_utf8(out.stdout).expect("sha256sum utf8");
        let live_sha = stdout.split_whitespace().next().expect("sha field");
        // FIXED surface: a committed run header whose recorded
        // sha256 equals the live artifact hash.
        let cmd = read_anchor(WB_CMD);
        let recorded = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .expect("no iter1_log_sha256 field");
        assert_eq!(
            recorded,
            &format!("iter1_log_sha256={live_sha}"),
            "the committed .cmd.txt does not verify the committed .log"
        );
        // The run-header facts agree with the log's terminal
        // state: clean teardown via SYS_PROCESS_EXIT means the
        // iteration exited rc=0, i.e. terminal marker observed.
        assert!(
            wb.lines()
                .next_back()
                .is_some_and(|l| l.contains("SYS_PROCESS_EXIT")),
            "write-bound log no longer ends in clean teardown"
        );
        assert!(
            cmd.contains("iter1_terminal_marker=observed")
                && cmd.contains("marker_misses=0")
                && cmd.contains("exit_status=0"),
            "the record's terminal/exit fields disagree with the log"
        );
        // Honest reconstruction: un-derivable fields are marked
        // and the record is attributed to this lane.
        assert!(
            cmd.contains("unrecorded"),
            "un-derivable fields are not marked"
        );
        assert!(
            cmd.contains("corr-w24-boot-gen3"),
            "the reconstruction is not attributed"
        );
    }

    // === F-W24BG3-REV-3: `exec /bin/sh` scoped to its real
    //     evidence class ===

    /// Re-derived on the frozen canonical carrier: no
    /// contiguous `exec /bin/sh`/`/bin/sh:` line exists inside
    /// gen-3's window (or anywhere -- the only literal
    /// `/bin/sh` line is gen-0's `can't access` error), so the
    /// shell's presence is transitively proven: the staged
    /// readback stream was consumed in full (`w24 m fed
    /// gen=3`, `w24 s17 fed gen=3`) and the guest executed
    /// `reboot -f` (the second `reboot: Restarting system`
    /// printk inside gen-3's window). The corrected lane doc
    /// + TRACK-U row name that class.
    #[test]
    fn corr_rev3_exec_sh_evidence_class_named() {
        // Carrier re-derivation: no contiguous exec/sh marker
        // exists inside gen-3's window; the transitive proof
        // markers do.
        let log = read_anchor(LOG);
        let commit3 = *line_hits(&log, "w17r reset commit n=3")
            .last()
            .expect("commit 3");
        let gen3 = log
            .lines()
            .skip(commit3 + 1)
            .filter(|l| l.contains("[guest] "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !gen3.contains("exec /bin/sh") && !gen3.contains("/bin/sh:"),
            "a contiguous gen-3 exec/sh marker appeared -- revisit the scope note"
        );
        for needle in ["w24 m fed gen=3", "w24 s17 fed gen=3"] {
            assert!(
                line_hits(&log, needle).into_iter().any(|i| i > commit3),
                "transitive proof marker missing inside gen-3's window: {needle}"
            );
        }
        let reboots = line_hits(&log, "reboot: Restarting system");
        assert_eq!(reboots.len(), 2, "reboot printk census drifted");
        assert!(
            reboots[1] > commit3,
            "the second reboot printk is not gen-3's own"
        );
        // FIXED surfaces: the lane doc names the evidence
        // class, and the TRACK-U row no longer presents the
        // shell bare.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("transitively") || doc.contains("transitive"),
            "lane doc still lists `exec /bin/sh` without naming \
             the transitive evidence class"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-boot-gen3 |");
        assert!(
            !row.contains("exec /bin/sh") || row.contains("transitiv"),
            "TRACK-U row still enumerates `exec /bin/sh` as \
             observed evidence without scoping"
        );
    }

    // === defect pins + addendum ===

    /// The three `defect_*_w24bg3_rev*` pins are present
    /// verbatim in the frozen review file, the three finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24bg3_rev1_conprobe_bound_underpins",
            "defect_n_w24bg3_rev2_write_bound_cmdtxt_missing",
            "defect_n_w24bg3_rev3_exec_sh_evidence_unscoped",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W24BG3-REV-1", "F-W24BG3-REV-2", "F-W24BG3-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        // The review doc's addendum is append-only at END --
        // the LAST marked section closes exactly the three
        // findings.
        let addendum = doc
            .rsplit("## Corrective addendum (corr-w24-boot-gen3)")
            .next()
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === scope ===

    /// The lane closes the findings on the impl lane's own
    /// record surfaces: the lane's delta vs the integration
    /// base carries zero `kernel/src`/`shared`/`init`/
    /// `libveridian`/`tools`/`vmm_smoke/src` bytes, and the
    /// frozen review pin file is zero-diff.
    #[test]
    fn corr_scope_is_records_domain() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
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
    /// doc, the corrected lane doc/sidecar, the authored
    /// write-bound `.cmd.txt`, this lane's sidecar, and the
    /// corrected TRACK-U row.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-boot-gen3 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-boot-gen3 |"));
        assert!(
            tracku_row(&ledger, "| w24-boot-gen3 |").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_boot_gen3;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_boot_gen3;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_boot_gen3\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-boot-gen3 |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24BG3-REV-1", "F-W24BG3-REV-2", "F-W24BG3-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The gate logs land under
        // kernel/logs/corr-w24-boot-gen3/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w24-boot-gen3/**/*.log",
            "!kernel/logs/corr-w24-boot-gen3/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            WB_CMD,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
