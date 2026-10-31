//! CORRECTIVE leg -- lane `corr-w25-signal-delivery` closing the
//! six findings of the hostile review `rev-w25-signal-delivery`
//! (verdict SOUND -- 0c/0M/0m/6n, report
//! `docs/reviews/REVIEW-W25-SIGNAL-DELIVERY.md`, merged at
//! `de260a897`). The `defect_n_w25sig_rev{1..6}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs`
//! assert the corrected states; five of them flip green on this
//! tree with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-signal-delivery)` section closes the
//! report).
//!
//! The sixth pin, `defect_n_w25sig_rev1_all_stage_fields_literal`,
//! cannot pass under any tree state: its re-anchors require
//! `init.contains("w25sg all ins=1 snd=1")` and
//! `init.contains(" dlv=1 hdl=1 ret=1 seg=1 ok=")` while the FIXED
//! assert requires `!init.contains("all ins=1 snd=1")` and
//! `!init.contains("dlv=1 hdl=1 ret=1 seg=1")` -- each re-anchor
//! literally contains the forbidden substring, so the four
//! conditions are mutually exclusive. The finding's semantic
//! obligation -- no compile-time `=1` stage literals in the
//! aggregate -- is met by real change below and re-derived in
//! `corr_rev1_all_stage_fields_derived`; the pin-shape
//! contradiction is integrator-owned (the review file is frozen).
//!
//! Findings + closures:
//!  F-W25SIG-REV-1 (n) -- `w25sg all` printed its six stage
//!      fields as compile-time `=1` literals inside a chain
//!      whose sibling fields are measured. CLOSED: every stage
//!      field is derived from recorded state (install+mask rcs
//!      -> ins, the sender's ack byte -> snd, handler entries ->
//!      dlv, the latched payload -> hdl, the unblock rc -> ret,
//!      the fatal decode -> seg); the persona must also capture
//!      the sender's ack rc so `snd` is derivable. Emitted bytes
//!      stay byte-identical to the frozen carrier's line.
//!  F-W25SIG-REV-2 (n) -- `w25sg ret`'s `rc=` binds the
//!      rt_sigprocmask(SIG_UNBLOCK) rc (`rc_unb`), not the resume
//!      the mark names; the doc never labeled the provenance.
//!      CLOSED: every `w25sg ret rc=` mention in the lane doc
//!      names the unblock procmask within a short window.
//!  F-W25SIG-REV-3 (n) -- the doc's hush sentence enumerated
//!      "(printk-mute / echo-off / mounts) emit" while the
//!      carrier carries only echo-off + mounts (the mute emit is
//!      gated on the /proc/sys/kernel/printk open, which fails
//!      in-guest). CLOSED: the enumeration is gone; every
//!      `printk-mute` mention names the conditional.
//!  F-W25SIG-REV-4 (n) -- the TRACK-U `| w25-signal-delivery |`
//!      row's scope cell omitted the `.gitignore` negations
//!      every w25 sibling row names. CLOSED: the row names them
//!      (`!kernel/logs/w25-signal-delivery/**/*.{log,txt}`).
//!  F-W25SIG-REV-5 (n) -- latent prefix collision: the `w25sg
//!      ins ` census needle would count a `w25sg ins fail` abort
//!      line as an install mark. CLOSED: both counting arms keep
//!      the needle but exclude `ins fail`; the persona's abort
//!      emit is unchanged.
//!  F-W25SIG-REV-6 (n) -- the impl pin never asserted the doc's
//!      verbatim `w25sg reap rc=46 st=00000000` chain element.
//!      CLOSED: the impl pin needles the mark and the
//!      snd < reap < dlv wire-order links.
//!
//! F-REV-1 alters only which counters feed the aggregate's
//! printed fields (the emitted wire bytes are byte-identical),
//! F-REV-5 narrows a test-domain census arm
//! (`vmm_smoke/src/linux_leg.rs`), F-REV-6 strengthens the impl
//! pin's needle list, F-REV-2/F-REV-3/F-REV-4 are claim-text --
//! no corrective carrier re-run is owed: the committed carrier
//! stays the runtime evidence under the frozen pins and each
//! fix's obligation is re-derived host-side below. Zero
//! `kernel/src`/`shared`/`init`/`libveridian` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SIGNAL_DELIVERY.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-signal-delivery.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-signal-delivery/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_signal_delivery.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_signal_delivery.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SIGNAL-DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SIGNAL_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-signal-delivery.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNAL_DELIVERY.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sig-init.c";
    const MARK: &str = "corr-w25-signal-delivery";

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

    /// `name=` in a `k=v` wire line as u64 hex-or-dec.
    fn field_hex(line: &str, key: &str) -> u64 {
        let at = line.find(key).unwrap_or_else(|| panic!("{key} absent"));
        let s = &line[at + key.len()..];
        let end = s.find([' ', ']']).unwrap_or(s.len());
        let tok = &s[..end];
        if let Some(h) = tok.strip_prefix("0x") {
            u64::from_str_radix(h, 16).expect("hex field")
        } else if tok.chars().all(|c| c.is_ascii_hexdigit()) && tok.len() == 8 {
            u64::from_str_radix(tok, 16).expect("8-hex field")
        } else {
            tok.parse().expect("dec field")
        }
    }

    // === F-W25SIG-REV-1: the all-line's stage fields are derived

    /// Re-derived: the persona's aggregate emit builds every
    /// stage field from recorded state -- install+mask rcs ->
    /// `ins`, the sender's ack byte -> `snd`, handler entries ->
    /// `dlv`, the latched payload verdict -> `hdl`, the unblock
    /// rc -> `ret`, the fatal decode -> `seg`. A skipped or
    /// repeated stage changes the printed number; no `=1` is a
    /// compile-time constant. The emitted wire shape is
    /// byte-identical to the frozen carrier's line (this run's
    /// every field is 1). NOTE the twin defect pin's
    /// re-anchors needle the removed literal on this surface --
    /// they contradict its own FIXED assert; the semantic
    /// obligation is what this test pins.
    #[test]
    fn corr_rev1_all_stage_fields_derived() {
        let init = read_anchor(INIT_C);
        // No compile-time `=1` stage chains remain.
        for gone in ["all ins=1 snd=1", "dlv=1 hdl=1 ret=1 seg=1"] {
            assert!(!init.contains(gone), "literal stage chain present: {gone}");
        }
        // The emit feeds each field a derived count.
        let at = init.find("w25sg all ins=").expect("aggregate emit");
        let emit = &init[at..init.len().min(at + 1400)];
        for (field, operand) in [
            ("ins", "(rc_act == 0 && rc_blk == 0)"),
            ("snd", "(rc_ack == 1)"),
            ("dlv", "(w25sg_hit > 0)"),
            ("hdl", "(unsigned long)w25sg_ok"),
            ("ret", "(rc_unb == 0)"),
            ("seg", "(unsigned long)ok_seg"),
        ] {
            assert!(
                emit.contains(operand),
                "aggregate emit's `{field}` operand not derived ({operand} absent)"
            );
        }
        // `snd` became derivable: the sender's ack byte is now
        // captured before the parent's go-write.
        assert!(
            init.contains("rc_ack = w25_read(ack[0]"),
            "the sender's ack rc is never recorded"
        );
        // `ok=` still binds the real chain verdict.
        let ok_at = init.rfind("w25sg_ok == 1 && ok_seg").expect("ok formula");
        let ok = &init[ok_at.saturating_sub(200)..];
        assert!(ok.contains("w25_ln_u32(&ln, (unsigned long)ok)"));
        // The frozen carrier's verbatim line is unchanged.
        let log = read_anchor(LOG);
        assert!(log.contains("w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1"));
    }

    // === F-W25SIG-REV-2: ret rc= provenance labeled

    /// Re-derived: `w25sg ret rc=` binds the unblock
    /// rt_sigprocmask's return code (`rc_unb`); rt_sigreturn
    /// yields no user-visible rc. The field still binds the
    /// same variable -- the correction is doc-side provenance
    /// at every mention of the mark.
    #[test]
    fn corr_rev2_ret_rc_provenance_labeled() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("rc_unb = w25_rt_sigprocmask(W25_SIG_UNBLOCK"),
            "unblock callsite gone -- the field's binding changed"
        );
        let doc = read_anchor(LANE_DOC);
        let mut at = 0usize;
        let mut hits = 0usize;
        while let Some(p) = doc[at..].find("w25sg ret rc=") {
            let s = at + p;
            let lo = s.saturating_sub(200);
            let hi = (s + 200).min(doc.len());
            let win = &doc[lo..hi];
            assert!(
                win.contains("unblock") || win.contains("procmask") || win.contains("unb"),
                "`w25sg ret rc=` mention at byte {s} names no provenance"
            );
            hits += 1;
            at = s + 1;
        }
        assert!(hits >= 3, "the doc's ret-rc mentions shrank");
        let log = read_anchor(LOG);
        assert!(log.contains("w25sg ret rc=0 hit=1 hok=1"));
    }

    // === F-W25SIG-REV-3: the printk-mute mark named conditional

    /// Re-derived: the persona's `w25sz printk-mute` emit stays
    /// gated on the /proc/sys/kernel/printk open succeeding,
    /// the carrier still carries only `echo-off` + `mounts=`,
    /// and the doc no longer enumerates the three marks as
    /// emitted -- every `printk-mute` mention names the
    /// conditional.
    #[test]
    fn corr_rev3_printk_mute_conditional_named() {
        let init = read_anchor(INIT_C);
        let emit = init.find("w25sz printk-mute").expect("mute emit gone");
        let gate = &init[emit.saturating_sub(400)..emit];
        assert!(
            gate.contains("fd >= 0"),
            "mute emit no longer gated on the open"
        );
        let log = read_anchor(LOG);
        assert!(log.contains("w25sz echo-off"));
        assert!(log.contains("w25sz mounts="));
        assert!(!log.contains("w25sz printk-mute"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("printk-mute / echo-off / mounts)"),
            "the emitted-marks enumeration is still in the doc"
        );
        let mut at = 0usize;
        let mut hits = 0usize;
        while let Some(p) = doc[at..].find("printk-mute") {
            let s = at + p;
            let lo = s.saturating_sub(200);
            let hi = (s + 200).min(doc.len());
            let win = &doc[lo..hi];
            let mut named = false;
            for q in [
                "conditional",
                "absent",
                "did not",
                "only when",
                "open fail",
                "fails",
                "not present",
                "skipped",
            ] {
                named |= win.contains(q);
            }
            assert!(
                named,
                "printk-mute mention at byte {s} names no conditional"
            );
            hits += 1;
            at = s + 1;
        }
        assert!(hits >= 1, "the doc lost its printk-mute mention entirely");
    }

    // === F-W25SIG-REV-4: the tracker row names the negations

    /// Re-derived: the `| w25-signal-delivery |` impl row now
    /// names `.gitignore`, and the negations it names are the
    /// real committed rules.
    #[test]
    fn corr_rev4_tracker_names_gitignore() {
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-signal-delivery");
        assert!(!row.is_empty(), "the impl row is gone");
        assert!(row.contains("gitignore"), "row still omits .gitignore");
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-signal-delivery/**/*.log",
            "!kernel/logs/w25-signal-delivery/**/*.txt",
        ] {
            assert!(gi.contains(n), ".gitignore missing {n}");
        }
    }

    // === F-W25SIG-REV-5: the ins census arm excludes the abort mark

    /// Re-derived: the persona's `w25sg ins fail` failure-path
    /// mark begins with the census's `w25sg ins ` prefix -- the
    /// latent collision the review flagged. Both counting arms
    /// keep the `w25sg ins ` needle and now exclude `ins fail`;
    /// the persona's emit is unchanged.
    #[test]
    fn corr_rev5_ins_fail_excluded() {
        let leg = read_anchor(LEG_RS);
        let mut at = 0usize;
        let mut sites = 0usize;
        while let Some(p) = leg[at..].find("\"w25sg ins \"") {
            let s = at + p;
            let win = &leg[s..leg.len().min(s + 200)];
            assert!(
                win.contains("ins fail"),
                "`w25sg ins ` arm at byte {s} carries no fail exclusion"
            );
            sites += 1;
            at = s + 1;
        }
        assert_eq!(sites, 2, "the ins needle must live in both counting arms");
        assert_eq!(
            leg.matches("w25sg_ins += 1").count(),
            2,
            "the ins counter must increment exactly twice"
        );
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25sg ins fail"),
            "the persona's abort mark changed"
        );
    }

    // === F-W25SIG-REV-6: the impl pin needles the reap mark

    /// Re-derived: the impl pin asserts the verbatim
    /// `w25sg reap rc=46 st=00000000` chain element and the
    /// snd < reap < dlv wire-order links -- the sender-reap
    /// step the doc already named. The committed line is
    /// re-read and its `st=` decode re-derived (WIFEXITED,
    /// exit code 0).
    #[test]
    fn corr_rev6_reap_mark_pinned() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("w25sg reap rc=46 st=00000000"),
            "the impl pin never needles the reap mark"
        );
        for pair in ["snd < reap", "reap < dlv"] {
            assert!(pin.contains(pair), "wire order omits {pair}");
        }
        let log = read_anchor(LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sg reap "))
            .expect("reap mark");
        assert!(line.contains("w25sg reap rc=46 st=00000000"));
        let st = field_hex(line, "st=");
        assert_eq!(st & 0x7f, 0, "reaped child died by signal");
        assert_eq!((st >> 8) & 0xff, 0, "reaped exit code nonzero");
        assert_eq!(field_hex(line, "rc="), 46, "reaped pid is the sender");
    }

    // === The twin defect pins + finding ids are intact

    /// The six `defect_n_w25sig_revN` pin names exist verbatim
    /// in the frozen review pin file, the six finding ids exist
    /// in the review doc, and the append-only corrective
    /// addendum marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25sig_rev1_all_stage_fields_literal",
            "defect_n_w25sig_rev2_ret_rc_provenance_unlabeled",
            "defect_n_w25sig_rev3_printk_mute_mark_absent",
            "defect_n_w25sig_rev4_tracker_gitignore_missing",
            "defect_n_w25sig_rev5_ins_fail_prefix_collision",
            "defect_n_w25sig_rev6_reap_mark_unpinned",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SIG-REV-1",
            "F-W25SIG-REV-2",
            "F-W25SIG-REV-3",
            "F-W25SIG-REV-4",
            "F-W25SIG-REV-5",
            "F-W25SIG-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-signal-delivery)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, or `libveridian`
    /// bytes; the vmm_smoke delta is exactly
    /// `vmm_smoke/src/linux_leg.rs`; the tools delta is exactly
    /// the w25-sig persona; the frozen review pin file is
    /// byte-identical.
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
        assert_eq!(
            smoke,
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly linux_leg.rs: {smoke:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        for n in &tools {
            assert_eq!(n, INIT_C, "undeclared tools byte in the lane delta: {n}");
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + pair-adjacent ROWS + END decl, corr doc,
    /// sidecar, and `.gitignore` negations for the lane's gate
    /// logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-signal-delivery |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-signal-delivery |"));
        assert!(
            tracker_row(&ledger, "w25-signal-delivery").is_ascii()
                && tracker_row(&ledger, "corr-w25-signal-delivery").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_signal_delivery;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_signal_delivery;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_signal_delivery\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-signal-delivery |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SIG-REV-1",
            "F-W25SIG-REV-2",
            "F-W25SIG-REV-3",
            "F-W25SIG-REV-4",
            "F-W25SIG-REV-5",
            "F-W25SIG-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, INIT_C] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-signal-delivery/ -- the
        // .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-signal-delivery/**/*.log",
            "!kernel/logs/corr-w25-signal-delivery/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
