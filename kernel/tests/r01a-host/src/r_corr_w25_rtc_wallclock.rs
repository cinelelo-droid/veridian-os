//! CORRECTIVE leg -- lane `corr-w25-rtc-wallclock` closing the
//! four findings of the hostile review `rev-w25-rtc-wallclock`
//! (verdict REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md`). The
//! `defect_*_w25rtc_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). The findings:
//!
//!  F-W25RTC-REV-1 (m) -- the lane doc claimed reg-A UIP is
//!      "asserted per spec timing" and the impl pin's own
//!      comment called the 8-tick bound "the spec's 2 ms
//!      update-in-progress window", but the impl asserts UIP
//!      only during the last ~244 us warn window
//!      (`sec_ticks >= 32760`), never through the ~1984 us
//!      update-transfer cycle (~2228 us ~= 73 ticks; QEMU's
//!      model uses 73). CLOSED by correcting the claim text to
//!      warn-window-only on all four carrying surfaces (lane
//!      doc, impl pin docstring + comment, TRACK-U impl row,
//!      lib.rs END-decl comment) -- the model is untouched
//!      (the honest warn-window bound stays).
//!  F-W25RTC-REV-2 (n) -- the persona masked
//!      `rtc_read(0x04) & 0x7f` but `emit_wall` printed the
//!      hour bare; under reg-B 24H=0 the PM meridian was
//!      silently dropped (2 PM printed "02"). CLOSED by
//!      capturing bit7 of the hour byte into `w->pm` and
//!      emitting ` AM`/` PM` under the 12h face only -- the
//!      exercised 24h output is byte-identical.
//!  F-W25RTC-REV-3 (n) -- the persona decoded century
//!      `dec(rtc_read(0x32), binary)` per reg-B DM though 0x32
//!      is outside DM's scope (silicon serves it fixed-BCD;
//!      this model serves it verbatim via `self.cmos[]`), so
//!      under DM=binary the print would read year 3226.
//!      CLOSED by decoding the century byte `bcd()`
//!      unconditionally -- the exercised dm=0 output is
//!      byte-identical.
//!  F-W25RTC-REV-4 (n) -- `baseline-staging-denied
//!      .host-smp1-m768.log` had no committed `.cmd.txt` run
//!      header. CLOSED by committing the reconstructed
//!      sibling: `iter1_log_sha256` recomputed live equals the
//!      artifact sha256, un-derivable fields marked
//!      `unrecorded` (the F-W24BG3-REV-2 precedent shape).
//!
//! No corrective carrier re-run is owed: F-1 is a claim-text
//! correction (zero model bytes), F-2/F-3 alter only
//! unexercised persona paths (the evidence runs 24h=1 and
//! dm=0 throughout, so the emitted bytes are identical), and
//! F-4 is provenance bookkeeping -- the committed carriers
//! stay the runtime evidence under the frozen pins, and each
//! fix's obligation is re-derived host-side below. Zero
//! kernel/src/shared/init/libveridian/vmm_smoke bytes; tools
//! delta is exactly the w25-rtc persona.
//!
//! Corr doc `docs/tracku/CORR_W25_RTC_WALLCLOCK.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-rtc-wallclock.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-rtc-wallclock/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_rtc_wallclock.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_RTC_WALLCLOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-rtc-wallclock.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_RTC_WALLCLOCK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-rtc-wallclock.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const PERSONA: &str = "tools/linux-guest/src/w25-rtc-init.c";
    const DENIED: &str = "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.log";
    const DENIED_CMD: &str =
        "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.cmd.txt";
    const MARK: &str = "corr-w25-rtc-wallclock";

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
    /// (`c202a613e`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `457603047`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "2ce68da0b1ac46b3433a648ad0f402cdbab43aa2";
    fn merge_base() -> String {
        "c202a613e2c854e058faff8ae6b45e51c9fa9ccb".to_string()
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

    // === F-W25RTC-REV-1: the UIP claim is warn-window-only ===

    /// Re-derived: the model's bound is the last 8 of 32768
    /// ticks (~244 us -- the spec warn window), while the
    /// spec's full UIP coverage runs through the ~1984 us
    /// update-transfer cycle too (~2228 us ~= 73 ticks). All
    /// four carrying surfaces now state warn-window-only
    /// coverage and the "2 ms" conflation is gone; the model
    /// is untouched (the warn bound stays).
    #[test]
    fn corr_rev1_uip_claim_corrected() {
        // Re-anchor (stays green): the impl bound IS the warn
        // window -- the last 8 of 32768 divider ticks.
        let rtc = read_anchor(RTC_RS);
        for needle in ["const REGA_UIP: u8 = 1 << 7;", "self.sec_ticks >= 32760"] {
            assert!(rtc.contains(needle), "rtc.rs lost {needle}");
        }
        // The arithmetic re-derived live: 8/32768 s = 244.14 us
        // (the warn window), not the ~2.2 ms spec window.
        let warn_us = 8.0f64 / 32768.0 * 1e6;
        assert!(
            (warn_us - 244.14).abs() < 0.01,
            "warn-window arithmetic drifted: {warn_us} us"
        );
        // The four corrected surfaces re-read.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("asserted per spec timing"),
            "lane doc still claims per-spec UIP timing"
        );
        assert!(
            doc.contains("warn window"),
            "lane doc never named the warn window bound"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("2 ms update-in-progress window"),
            "impl pin still conflates the warn window with 2 ms"
        );
        assert!(
            pin.contains("warn window"),
            "impl pin never named the warn window bound"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-rtc-wallclock");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            !row.contains("per spec timing"),
            "impl row still claims per-spec UIP timing"
        );
        assert!(
            row.contains("warn-window"),
            "impl row never named the warn window bound"
        );
        let lib = read_anchor(LIB);
        let decl_at = lib
            .find("pub mod r_w25_rtc_wallclock;")
            .expect("impl END decl");
        let lane_at = lib[..decl_at]
            .rfind("Lane w25-rtc-wallclock")
            .expect("impl END-decl comment block");
        let decl = &lib[lane_at..decl_at];
        assert!(
            !decl.contains("per spec timing"),
            "END-decl comment still claims per-spec UIP timing"
        );
        assert!(
            decl.contains("warn-window"),
            "END-decl comment never named the warn window bound"
        );
    }

    // === F-W25RTC-REV-2: the 12h print qualifies the meridian

    /// Re-derived: the persona keeps the masked decode
    /// `rtc_read(0x04) & 0x7f`, captures the hour byte's bit7
    /// meridian into `w->pm`, and `emit_wall` appends ` AM`/
    /// ` PM` only under the 12h face -- the exercised 24h
    /// output is byte-identical.
    #[test]
    fn corr_rev2_meridian_qualified() {
        let persona = read_anchor(PERSONA);
        // Re-anchor: the masked hour decode is still the
        // calendar path.
        assert!(
            persona.contains("rtc_read(0x04) & 0x7f"),
            "persona hour mask drifted"
        );
        // The meridian is captured off bit7 of the same hour
        // byte and emitted under the 12h face only.
        for needle in [
            "rtc_read(0x04) & 0x80",
            "int pm;",
            "\" PM\"",
            "\" AM\"",
            "if (!h24)",
            "emit_wall(&w0, h24)",
            "emit_wall(&w1, h24)",
        ] {
            assert!(
                persona.contains(needle),
                "persona missing meridian fix {needle}"
            );
        }
    }

    // === F-W25RTC-REV-3: the century byte decodes fixed-BCD ==

    /// Re-derived: the model serves 0x32 verbatim via
    /// `self.cmos[]` (outside DM's scope), and the persona now
    /// decodes the century `bcd()` unconditionally -- the
    /// per-DM decode is gone (the exercised dm=0 output is
    /// byte-identical).
    #[test]
    fn corr_rev3_century_fixed_bcd() {
        let rtc = read_anchor(RTC_RS);
        // Re-anchor: the model serves the century byte verbatim.
        assert!(
            rtc.contains("_ => self.cmos[idx as usize],"),
            "rtc.rs lost the verbatim century serve"
        );
        let persona = read_anchor(PERSONA);
        assert!(
            !persona.contains("dec(rtc_read(0x32), binary)"),
            "persona still decodes century per DM"
        );
        assert!(
            persona.contains("bcd(rtc_read(0x32))"),
            "persona never decoded century fixed-BCD"
        );
    }

    // === F-W25RTC-REV-4: the denied log's run header is
    //     committed ===

    /// Re-derived: the reconstructed `.cmd.txt` sibling is
    /// committed, its `iter1_log_sha256` equals the artifact's
    /// sha256 recomputed live off the committed bytes, and
    /// un-derivable fields are honestly marked `unrecorded`.
    #[test]
    fn corr_rev4_denied_cmdtxt_committed() {
        let cmd_path = anchor_path(DENIED_CMD);
        assert!(cmd_path.exists(), "denied .cmd.txt not committed");
        let cmd = read_anchor(DENIED_CMD);
        // Recompute the artifact sha256 live.
        let out = Command::new("sha256sum")
            .arg(anchor_path(DENIED))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        let sha = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .expect("sha field")
            .to_string();
        assert_eq!(
            sha, "5a388cbd6d25af188c428de7a2e08fcbb42083f5df91b6a8a5142bc0dcd543a1",
            "denied log sha256 drifted"
        );
        assert!(
            cmd.contains(&format!("iter1_log_sha256={sha}")),
            ".cmd.txt never recorded the live sha256"
        );
        // Honest reconstruction: un-derivable fields marked.
        assert!(
            cmd.contains("unrecorded"),
            ".cmd.txt lacks unrecorded markers"
        );
        // The run facts verified off the log bytes are named.
        assert!(
            cmd.contains("staging demand 133 exceeds declared span 3888..4018"),
            ".cmd.txt lost the denial line it documents"
        );
    }

    // === defect pins + addendum ===

    /// The four `defect_*_w25rtc_rev*` pins are present
    /// verbatim in the frozen review file, the four finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w25rtc_rev1_uip_spec_window_claim",
            "defect_n_w25rtc_rev2_persona_12h_meridian",
            "defect_n_w25rtc_rev3_century_dm_decode",
            "defect_n_w25rtc_rev4_denied_cmdtxt_missing",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in [
            "F-W25RTC-REV-1",
            "F-W25RTC-REV-2",
            "F-W25RTC-REV-3",
            "F-W25RTC-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-rtc-wallclock)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke/src`
    /// bytes, `tools` is exactly the w25-rtc persona, and the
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
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        for n in &tools {
            assert_eq!(n, PERSONA, "undeclared tools byte in the lane delta: {n}");
        }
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
    /// doc, and the corrected lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-rtc-wallclock |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-rtc-wallclock |"));
        assert!(
            tracker_row(&ledger, "w25-rtc-wallclock").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_rtc_wallclock;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_rtc_wallclock;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_rtc_wallclock\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-rtc-wallclock |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25RTC-REV-1",
            "F-W25RTC-REV-2",
            "F-W25RTC-REV-3",
            "F-W25RTC-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            PERSONA,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-rtc-wallclock/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-rtc-wallclock/**/*.log",
            "!kernel/logs/corr-w25-rtc-wallclock/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
