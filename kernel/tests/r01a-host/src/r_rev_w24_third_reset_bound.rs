//! Lane `rev-w24-third-reset-bound`: the hostile independent review
//! of `w24-third-reset-bound` (impl tip `b72c5bd58` -- feature
//! `74377cbfe` plus committed-attribution `b72c5bd58` -- merged into
//! `wave1/integration` at `208610375`; merge parents `f6e609bcf` +
//! `b72c5bd58`; impl's own base `b738f8dc5`). Verdict: **SOUND** --
//! 0 critical / 0 major / 2 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W24-THIRD-RESET-BOUND.md`; evidence
//! `kernel/logs/rev-w24-third-reset-bound/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! carrier identity (sha256 + 1,089,452 lines byte-exact); the
//! ordered three-reset chain `req cf9 @exits=54099 -> commit n=1
//! @54100 -> req kbd @102834 -> commit n=2 @102835 -> wedge dump ->
//! `w19 dlvry v=0xd -> triple` -> `req triple @150347` ->
//! `SYS_VM_RESET gen=3` -> `commit n=3` -> `w19 bound: triple past
//! reset door` -> `w4 run done: exits=197859` -> `w17r done:
//! reqs=3 kbd=1 cf9=1 triple=1 commit=3`; the FIFO reorder's
//! mechanism honesty (effective feed order w13 -> w15 -> w20 -> w21
//! door -> w17r -> w14, enforced by pointwise consumed-script
//! predecessor gates at BOTH dispatch sites -- the unbounded
//! `dd`/`sync` blk pipeline rides the tail behind the reset doors);
//! the bounce detector's post-commit + CPL0 + rip<1MiB gates, its
//! streak bookkeeping (identical (rip,vec) -> +=1, differing ->
//! re-baseline), and its promotion arm replicating the literal
//! `W19Dlvry::Triple` arm's inject/teardown/bookkeeping verbatim;
//! the belt's unexercised census (`w24 dlvry`/`w24 dexc`/`w24
//! park:`/`w9 tight-loop`/`w15 park bound` all zero); the forensic
//! instruments; and zero lane-authored production bytes on both the
//! impl delta and the review delta.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24tr_rev1_carrier_cmd_attests_wrong_run` -- the
//!   committed `carrier-release.host-smp1-m768.cmd.txt` attests a
//!   DIFFERENT run: its `iter1_log_sha256=eb1983c3...` does not
//!   equal the committed log's `b81135bb...`, and its command
//!   fingerprints `/tmp/w24-run2/esp` while the lane sidecar's
//!   RUNNER line claims `--run-root /tmp/w24-run5`. Every sibling
//!   lane's cmd.txt/log pair matches byte-exact, so the canonical
//!   log carries no committed attestation of its own invocation
//!   (interior coherence holds -- bookkeeping break, not
//!   fabrication). FIXED: the committed cmd.txt's recorded sha
//!   equals the committed log's live sha AND its command
//!   fingerprints the run-root the sidecar names (or the sidecar
//!   is corrected to name the attested root).
//! - `defect_m_w24tr_rev2_streak_reset_set_incomplete` -- the
//!   streak's progress-reset enumerates only `IO|MSR|UNKNOWN`
//!   while `CPUID`, `EPT_VIOLATION`, `NPF`,
//!   `NESTED_PAGING_FAILURE`, `INVALID_INSTRUCTION`, and `DEBUG`
//!   are also guest instruction-boundary progress that do NOT
//!   clear `w24_dlv_streak`; the comment claims "pio/mmio/msr" but
//!   the ABI carries no MMIO exit kind (MMIO progress arrives as
//!   an EPT/NPF exit). Latent wrong-promote: a
//!   delivered-then-refault loop whose only progress exits are
//!   unmonitored kinds promotes to triple. Bounded today by the
//!   post-commit + CPL0 + rip<1MiB guards and unexercised in
//!   evidence. FIXED: the reset arm enumerates more than the
//!   current three exit kinds (or the doc names a census proving
//!   the unmonitored-progress gap cannot promote).
//! - `defect_n_w24tr_rev3_door_fed_gen_label` -- `w24 door fed
//!   gen=` prints the clamped `w21_phase`, not the boot
//!   generation: gen-3's feed prints `gen=2` (the log's fourth
//!   door-fed line at @exits=150348), the doc's per-gen census
//!   names only three of four prints, and the phase-2 marker is
//!   vacuous (`W21_DOOR_SCRIPTS[2]` is `b""` -- trivially "fed").
//!   FIXED: the marker prints the true generation (`w17r_commit`)
//!   or the doc names all four prints.
//! - `defect_n_w24tr_rev4_attribution_stale` -- the lane doc's
//!   paired attribution reads "562 failures; head: 572" (the
//!   dirty-tree figure) while the committed sidecar's own
//!   committed-state pairing is 562->570; the doc names 8 of +10.
//!   FIXED: the stale head count is corrected or removed.
//! - `defect_n_w24tr_rev5_starvation_evidence_uncommitted` -- the
//!   deeper bound's starvation census (583 bytes drained, pid58
//!   st=0x102, exits 53480/53477) comes from re-runs never
//!   committed as evidence, so the numbers cannot be re-derived
//!   from the tree (the doc's "surfaced while re-running" framing
//!   is honest -- the defect is evidence hygiene). FIXED: a
//!   committed artifact beyond the canonical cmd.txt/log pair
//!   under `kernel/logs/w24-third-reset-bound/`, or the doc
//!   explicitly marks the census as not-committed observation.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_third_reset_bound.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_THIRD_RESET_BOUND.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-third-reset-bound.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_third_reset_bound.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-THIRD-RESET-BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-third-reset-bound.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str =
        "kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.cmd.txt";
    const REV_EVIDENCE: &str = "kernel/logs/rev-w24-third-reset-bound";

    /// wave1/integration merge tip this review cut from.
    const MERGE_TIP: &str = "20861037537e376f4990f8cac92ab4dcc347688b";
    /// The impl lane's own base -- lane delta = base..impl tip.
    const IMPL_BASE: &str = "b738f8dc57a73effe39dcc33846f1ded53a3bf15";
    /// The impl lane tip (merge second parent).
    const IMPL_TIP: &str = "b72c5bd58d956ee0bb5f599e08563b296e92a0a9";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// `key=` field extraction from a census line.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok();
                }
            }
        }
        None
    }

    /// `git show <rev>:<path>` -> contents (empty on absent).
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git log --first-parent --no-merges --name-only --format= <from>..HEAD`
    /// -> files touched by lane-authored non-merge commits only. A
    /// `git diff <tip>..HEAD` after a base-merge union credits the
    /// sibling's merged bytes to this lane; walking the first-parent
    /// non-merge chain isolates what this lane authored.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    /// Byte offset of `needle` inside `log` (panic with context).
    fn pos(log: &str, needle: &str) -> usize {
        log.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle}"))
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity + the verbatim ordered chain: req cf9 ->
    /// commit n=1 -> req kbd -> commit n=2 -> wedge dump -> `w19
    /// dlvry v=0xd -> triple` -> req triple -> SYS_VM_RESET gen=3
    /// -> commit n=3 -> bound -> `w4 run done: exits=197859` ->
    /// `w17r done` census. Every census the lane claims appears
    /// inside the verbatim block itself.
    #[test]
    fn carrier_evidence_verbatim_and_ordered() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(
            sha, "b81135bb49a740842431a455135fd16c7d31a27556075c2fba0906f77a3e503a",
            "carrier sha drifted"
        );
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 1_089_452, "carrier line count drifted");
        let i_cf9 = pos(&log, "w17r reset req cf9 v=14 @exits=54099");
        let i_c1 = pos(&log, "w17r reset commit n=1 @exits=54100 gen=1");
        let i_kbd = pos(&log, "w17r reset req kbd v=254 @exits=102834");
        let i_c2 = pos(&log, "w17r reset commit n=2 @exits=102835 gen=2");
        let i_wedge = pos(&log, "w19 wedge: idt=");
        let i_dlvry = pos(&log, "w19 dlvry v=0xd -> triple");
        let i_triple = pos(&log, "w17r reset req triple @exits=150347");
        let i_r3 = pos(&log, "[VM] SYS_VM_RESET gen=3");
        let i_c3 = pos(&log, "w17r reset commit n=3 @exits=150347 gen=3");
        let i_bound = pos(&log, "w19 bound: triple past reset door");
        let i_done = pos(&log, "w4 run done: exits=197859");
        let i_census = pos(&log, "w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3");
        assert!(
            i_cf9 < i_c1
                && i_c1 < i_kbd
                && i_kbd < i_c2
                && i_c2 < i_wedge
                && i_wedge < i_dlvry
                && i_dlvry < i_triple
                && i_triple < i_r3
                && i_r3 < i_c3
                && i_c3 < i_bound
                && i_bound < i_done
                && i_done < i_census,
            "three-reset chain out of order"
        );
        // The req/commit exits counters the doc claims.
        for (n, exits) in [(1usize, 54100u64), (2, 102835), (3, 150347)] {
            let line = log_lines(&log, &format!("w17r reset commit n={n}"));
            assert_eq!(line.len(), 1, "commit n={n} census drifted");
            assert_eq!(census_field_u64(line[0], "@exits"), Some(exits));
        }
        // Door/s17 feed ordering on gens 0/1 -- the FIFO's claimed
        // door-before-reset order is verbatim in the log.
        assert!(
            pos(&log, "w24 door fed gen=0") < pos(&log, "w24 s17 fed gen=0"),
            "gen-0 door must precede s17"
        );
        assert!(
            pos(&log, "w24 door fed gen=1") < pos(&log, "w24 s17 fed gen=1"),
            "gen-1 door must precede s17"
        );
        // Interior canary: the guest's own restart lines bracket
        // the teardown verdicts (guest initiates -> teardown
        // faults -> cascade verdict) -- the sequence is causal,
        // not pasted.
        let restarts = log_lines(&log, "Restarting system");
        assert!(restarts.len() >= 2, "guest restart markers missing");
    }

    /// The FIFO reorder is mechanism-honest, not evidence-shaped:
    /// the effective feed order is w13 -> w15 -> w20 -> w21 door ->
    /// w17r -> w14 enforced by pointwise consumed-script
    /// predecessor gates at BOTH the main dispatch site and the
    /// park site -- and w14 (the only pipeline carrying
    /// unbounded `dd`/`sync` blk work) rides the tail, gated on
    /// the reboot script being fully staged.
    #[test]
    fn reorder_mechanism_at_source() {
        let leg = read_anchor(LEG_RS);
        // Main site: w14 gated on the w17r script consumed (tail).
        let i14 = pos(&leg, "w14_script_off < W14_SCRIPT.len()");
        let w14 = &leg[i14..i14 + 400];
        assert!(
            w14.contains("w17r_script_off == W17_SCRIPT.len()"),
            "w14 main gate lost its tail position behind w17r"
        );
        // w15 gated on w13 done.
        let i15 = pos(&leg, "w15_script_off < W15_SCRIPT.len()");
        let w15 = &leg[i15..i15 + 400];
        assert!(
            w15.contains("w13_script_off == W13_SCRIPT.len()"),
            "w15 gate lost its w13 predecessor check"
        );
        // w20 gated on w15 done.
        let i20 = pos(&leg, "w20_script_off < W20_SCRIPT.len()");
        let w20 = &leg[i20..i20 + 400];
        assert!(
            w20.contains("w15_script_off == W15_SCRIPT.len()"),
            "w20 gate lost its w15 predecessor check"
        );
        // w21 door gated on w20 done; w17r gated on w20+w21 done.
        let i21 = pos(&leg, "w21_script_off < w21_script.len()");
        let w21 = &leg[i21..i21 + 400];
        assert!(
            w21.contains("w20_script_off == W20_SCRIPT.len()"),
            "w21 gate lost its w20 predecessor check"
        );
        let i17 = pos(&leg, "w17r_script_off < W17_SCRIPT.len()");
        let w17 = &leg[i17..i17 + 500];
        assert!(
            w17.contains("w20_script_off == W20_SCRIPT.len()")
                && w17.contains("w21_script_off == w21_script.len()"),
            "w17r gate lost its w20/w21 predecessor checks"
        );
        // Park site mirrors: w14 gated on the w17 script consumed.
        let ip14 = pos(&leg, "*p.w14_script_off < p.w14_script.len()");
        let pw14 = &leg[ip14..ip14 + 400];
        assert!(
            pw14.contains("*p.w17_script_off == p.w17_script.len()"),
            "w14 park gate lost its tail position behind w17"
        );
        // Scripts are bounded literals; the w14 blk pipeline is the
        // sole unbounded one (dd of=/dev/vda conv=sync,fsync + sync).
        assert!(leg.contains("const W17_SCRIPT: &[u8]"));
        assert!(leg.contains("const W21_DOOR_SCRIPTS: [&[u8]; 3]"));
        let iw14 = pos(&leg, "const W14_SCRIPT: &[u8]");
        let w14s = &leg[iw14..iw14 + 400];
        assert!(w14s.contains("dd if=/dev/"), "W14 lost dd read");
        assert!(w14s.contains("conv=sync,fsync"), "W14 lost sync write");
        assert!(w14s.contains("sync"), "W14 lost sync");
        // Phase-2 door script is empty by design (the generation-3
        // door feed is vacuous -- see defect_n_w24tr_rev3).
        assert!(
            leg.contains("b\"cf9rst cf9\\n\", b\"cf9rst kbd\\n\", b\"\""),
            "W21_DOOR_SCRIPTS drifted"
        );
    }

    /// The bounce detector is mechanism-honest: post-commit gate
    /// (`w17r_commit != 0`), identical-(rip,vec) streak bookkeeping
    /// (`+=1` on repeat, re-baseline on change), CPL0 +
    /// rip<0x100000 promotion guards, and the promotion arm
    /// replicating the literal Triple arm's census/print/req/req-log
    /// block verbatim, guard-first in match order.
    #[test]
    fn streak_promotion_machinery_at_source() {
        let leg = read_anchor(LEG_RS);
        // Machinery state + constants.
        for needle in [
            "W24_DLVRY_BOUNCE_BOUND: u64 = 8",
            "let mut w24_dlv_rip = u64::MAX",
            "let mut w24_dlv_vec = 0xffu8",
            "let mut w24_dlv_streak = 0u64",
        ] {
            assert!(leg.contains(needle), "missing {needle}");
        }
        // The streak bookkeeping: identical (rip,vec) under a
        // committed generation -> +=1; differing -> re-baseline.
        let ib = pos(&leg, "if w24_arm_rip == w24_dlv_rip && vec8 == w24_dlv_vec");
        let bk = &leg[ib..ib + 600];
        assert!(bk.contains("w24_dlv_streak += 1"), "streak += lost");
        assert!(bk.contains("w24_dlv_streak = 0"), "re-baseline lost");
        assert!(bk.contains("w24_dlv_rip = w24_arm_rip"), "re-base lost");
        // The promotion arm sits guard-first ahead of `Inject(vv)`
        // and `Triple` in the same match.
        let i_arm = pos(&leg, "W19Dlvry::Inject(_) | W19Dlvry::BoundDf\n");
        let arm_g = &leg[i_arm..i_arm + 800];
        assert!(
            arm_g.contains("w24_dlv_streak >= W24_DLVRY_BOUNCE_BOUND")
                && arm_g.contains("w24_arm_rip < 0x10_0000")
                && arm_g.contains("VCPU_SREG_CS_AR"),
            "promotion guards drifted"
        );
        let i_triple = pos(&leg, "W19Dlvry::Triple =>");
        assert!(i_arm < i_triple, "promotion arm must precede Triple");
        // Arm body parity with the literal Triple arm: same census
        // names, same stale-delivery print, same req/req-log block,
        // same continue, same bound+break tail.
        let arm = &leg[i_arm..i_triple];
        for needle in [
            "w19_esc_dumped",
            "w19_esc_lines < 16",
            "w24 dlvry: stale-delivery",
            "w17r_commit < W17R_MAX_RESETS",
            "w17r_reqs += 1",
            "w17r_triple += 1",
            "w17r_pending = true",
            "w17r reset req triple @exits=",
            "continue",
            "w19 bound: triple past reset door",
        ] {
            assert!(arm.contains(needle), "promotion arm lost {needle}");
        }
        // Commit-block reset: the streak is per-boot evidence,
        // re-zeroed alongside the device/script resets.
        let ic = pos(&leg, "w17r_cf9_shadow = 0;");
        let cb = &leg[ic..ic + 1200];
        assert!(cb.contains("w24_dlv_streak = 0"), "commit reset lost");
        // The progress reset arm exists (its exit-set completeness
        // is defect_m_w24tr_rev2's business).
        assert!(
            leg.contains("VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN"),
            "progress-reset exit set drifted"
        );
    }

    /// The forensic instruments are committed at source: the `w24
    /// dexc` bounded dump (budget 12, first confirmed bounce per
    /// storm site), the `w24 door fed`/`w24 s17 fed` feed
    /// markers, the `w24 park:` dump inside the park-bound arm, the
    /// uart16550 accessor, and the loader's `limit: 4015` re-aim.
    #[test]
    fn forensic_instruments_at_source() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W24_DEXC_BUDGET: u64 = 12",
            "let mut w24_dexc_n",
            "w24_dexc_probe(&gmap",
            "w24_dlv_streak == 1",
            "w24_dexc_n < W24_DEXC_BUDGET",
            "[vmm_smoke] w24 door fed gen=",
            "[vmm_smoke] w24 s17 fed gen=",
            "[vmm_smoke] w24 park: ier=",
        ] {
            assert!(leg.contains(needle), "missing {needle}");
        }
        let uart = read_anchor(UART_RS);
        assert!(uart.contains("Uart16550"), "uart accessor missing");
        // The loader read binds to the review basis (the merge tip)
        // -- later lanes legitimately re-aim `limit:` again, so a
        // live-file needle would drift red for a reason outside
        // this review's claims.
        let loader = git_show(MERGE_TIP, LOADER_RS);
        assert!(
            loader.contains("limit: 4015"),
            "loader stage_span limit at merge tip drifted from 4015"
        );
    }

    /// The belt is unexercised on the committed run -- zero `w24
    /// dlvry`, `w24 dexc`, `w24 park:`, `w9 tight-loop`, `w15 park
    /// bound` prints -- and the verbatim feed-marker census is four
    /// `w24 door fed` + four `w24 s17 fed` lines.
    #[test]
    fn belt_unexercised_census() {
        let log = read_anchor(CARRIER_LOG);
        for pat in [
            "w24 dlvry",
            "w24 dexc",
            "w24 park:",
            "w9 tight-loop",
            "w15 park bound",
        ] {
            assert_eq!(
                log.matches(pat).count(),
                0,
                "carrier carries {pat} prints the belt claims it never hit"
            );
        }
        assert_eq!(log_lines(&log, "w24 door fed").len(), 4);
        assert_eq!(log_lines(&log, "w24 s17 fed").len(), 4);
        let bound = log_lines(&log, "w19 bound: triple past reset door");
        assert_eq!(bound.len(), 1, "bound census drifted");
        let run_done = log_lines(&log, "w4 run done:");
        assert_eq!(run_done.len(), 1, "run-done census drifted");
        assert_eq!(census_field_u64(run_done[0], "exits"), Some(197859));
    }

    /// Scope: the impl delta is exactly the 11 named files; zero
    /// kernel/src/shared/libveridian/tools bytes; init = the
    /// loader stage_span line only; the merge tip carries the impl
    /// tip as ancestry; the review lane authored no production
    /// bytes (first-parent non-merge walk from the merge tip).
    #[test]
    fn impl_scope_and_rev_purity() {
        let all = diff_names(IMPL_BASE, IMPL_TIP, &["."]);
        assert_eq!(all.len(), 11, "impl delta drifted: {all:?}");
        for f in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W24_THIRD_RESET_BOUND.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w24-third-reset-bound.cmd.txt",
            "kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w24_third_reset_bound.rs",
            "vmm_smoke/src/boot/uart16550.rs",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(all.iter().any(|n| n == f), "impl delta lost {f}");
        }
        assert_eq!(
            diff_names(
                IMPL_BASE,
                IMPL_TIP,
                &["kernel/src", "shared", "libveridian", "tools"]
            )
            .len(),
            0,
            "impl delta touched kernel/src/shared/libveridian/tools"
        );
        assert_eq!(
            diff_names(IMPL_BASE, IMPL_TIP, &["init"]),
            vec!["init/src/loader.rs".to_string()],
            "init delta is not the loader line alone"
        );
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        assert_eq!(
            lane_authored_names(
                MERGE_TIP,
                &[
                    "kernel/src",
                    "shared",
                    "init",
                    "vmm_smoke",
                    "tools",
                    "libveridian"
                ]
            )
            .len(),
            0,
            "rev lane authored production bytes"
        );
    }

    /// The lane doc, sidecar, and impl pin hold their records: doc
    /// names the verbatim census; sidecar names the runner +
    /// expected-red ledger; the impl pin file exists with its five
    /// tests.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in ["reqs=3", "gen=3", "exits=197859", "w24 door fed"] {
            assert!(doc.contains(needle), "doc lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("RUNNER"), "sidecar lost runner line");
        assert!(side.contains("EXPECTED-RED"), "sidecar lost ledger");
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("mod tests"), "impl pin lost tests");
    }

    /// This lane's bookkeeping: the review doc + verdict, the
    /// sidecar, the evidence dir, the TRACK-U END row, the lib.rs
    /// x3 admits, the .gitignore negation, the successor_admits
    /// hatches, and US-ASCII on authored files.
    #[test]
    fn rev_lane_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(
            doc.contains("VERDICT") && doc.contains("SOUND"),
            "review doc lost verdict"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("rev-w24-third-reset-bound"),
            "sidecar lost lane name"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("rev-w24-third-reset-bound"),
            ".gitignore lost negation"
        );
        let tk = read_anchor(TRACKER);
        assert!(
            tk.contains("| w24-third-reset-bound-rev |"),
            "TRACK-U lost END row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w24_third_reset_bound;"),
            "lib.rs lost mod decl"
        );
        assert!(successor_admits("pub mod r_rev_w24_third_reset_bound;"));
        assert!(successor_admits("| w24-third-reset-bound-rev |"));
        for f in [
            "evidence-slices.log",
            "source-audit.log",
            "suite-failed-diff.txt",
        ] {
            assert!(
                repo_root().join(REV_EVIDENCE).join(f).exists(),
                "evidence dir lost {f}"
            );
        }
        for rel in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(rel).is_ascii(), "{rel} lost US-ASCII");
        }
    }

    // --- B. defect pins (expected-red until corr) ----------

    /// F-W24TR-REV-1 (m): the committed carrier cmd.txt attests a
    /// DIFFERENT run -- `iter1_log_sha256=eb1983c3...` does not
    /// equal the committed log's sha `b81135bb...`, and its
    /// command fingerprints `/tmp/w24-run2/esp` while the sidecar's
    /// RUNNER claims `--run-root /tmp/w24-run5`. Every sibling
    /// lane's cmd.txt/log pair matches byte-exact. FIXED: the
    /// committed cmd.txt's recorded sha equals the committed log's
    /// live sha AND its command fingerprints the run-root the
    /// sidecar names (or the sidecar is corrected to name the
    /// attested root).
    #[test]
    fn defect_m_w24tr_rev1_carrier_cmd_attests_wrong_run() {
        let cmd = read_anchor(CARRIER_CMD);
        let side = read_anchor(LANE_SIDECAR);
        let sha = live_sha256(CARRIER_LOG);
        let root = side
            .split_whitespace()
            .skip_while(|t| *t != "--run-root")
            .nth(1)
            .unwrap_or("");
        let attests_sha = cmd.contains(&sha);
        let attests_root = !root.is_empty() && cmd.contains(root);
        assert!(
            attests_sha && attests_root,
            "carrier cmd.txt still attests a different run \
             (sha match {attests_sha}, root match {attests_root}; \
             sidecar names root {root})"
        );
    }

    /// F-W24TR-REV-2 (m): the streak progress-reset enumerates only
    /// `IO|MSR|UNKNOWN` -- three kinds -- while CPUID,
    /// EPT_VIOLATION, NPF, NESTED_PAGING_FAILURE,
    /// INVALID_INSTRUCTION, and DEBUG are also guest
    /// instruction-boundary progress that do NOT clear
    /// `w24_dlv_streak`; the comment's "pio/mmio/msr" claim cites
    /// an MMIO exit kind the ABI does not carry. Latent
    /// wrong-promote: a delivered-then-refault loop whose only
    /// progress exits are unmonitored kinds promotes to triple.
    /// FIXED: the reset arm enumerates more than the current three
    /// exit kinds, or the doc names a census proving the
    /// unmonitored-progress gap cannot promote.
    #[test]
    fn defect_m_w24tr_rev2_streak_reset_set_incomplete() {
        let leg = read_anchor(LEG_RS);
        let i = pos(
            &leg,
            "VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN",
        );
        // Bound the count to the `matches!` arm's own paren close
        // (the `match exit {` arms that follow enumerate kinds of
        // their own and must not inflate the window).
        let rest = &leg[i..leg.len().min(i + 600)];
        let j = rest.find(") {").unwrap_or(rest.len());
        let kinds = rest[..j].matches("VCPU_RUN_EXIT_").count();
        let doc = read_anchor(LANE_DOC);
        let compensated =
            doc.contains("unmonitored") || doc.contains("progress census") || doc.contains("EPT");
        assert!(
            kinds > 3 || compensated,
            "streak reset still enumerates only IO/MSR/UNKNOWN \
             (kinds={kinds}); no unmonitored-progress census named"
        );
    }

    /// F-W24TR-REV-3 (n): `w24 door fed gen=` prints the clamped
    /// `w21_phase`, not the boot generation -- gen-3's feed prints
    /// `gen=2` (the log's fourth door-fed line at @exits=150348),
    /// the doc's per-gen census names only three of four prints,
    /// and the phase-2 marker is vacuous (`W21_DOOR_SCRIPTS[2]` is
    /// `b""`). FIXED: the marker prints the true generation
    /// (`w17r_commit`) or the doc names all four prints.
    #[test]
    fn defect_n_w24tr_rev3_door_fed_gen_label() {
        let leg = read_anchor(LEG_RS);
        let doc = read_anchor(LANE_DOC);
        let i = pos(&leg, "[vmm_smoke] w24 door fed gen=");
        let window = &leg[i..i + 400];
        let honest_label = window.contains("w17r_commit");
        let honest_doc = doc.contains("150348");
        assert!(
            honest_label || honest_doc,
            "`w24 door fed` still labels gen-3's feed `gen=2`; \
             doc still names three of four prints"
        );
    }

    /// F-W24TR-REV-4 (n): the lane doc's paired attribution reads
    /// "562 failures; head: 572" (the dirty-tree figure) while the
    /// committed-state pairing is 562->570 per the sidecar; the doc
    /// names 8 of +10. FIXED: the stale head count is corrected or
    /// removed.
    #[test]
    fn defect_n_w24tr_rev4_attribution_stale() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("head: 572"),
            "lane doc still carries the stale dirty-tree head \
             count (572); committed-state pairing is 562->570"
        );
    }

    /// F-W24TR-REV-5 (n): the deeper bound's starvation census
    /// (583 bytes drained, pid58 st=0x102, exits 53480/53477) comes
    /// from re-runs never committed as evidence -- unverifiable
    /// from the tree (the doc's "surfaced while re-running"
    /// framing is honest; the defect is evidence hygiene). FIXED:
    /// a committed artifact beyond the canonical cmd.txt/log pair
    /// under `kernel/logs/w24-third-reset-bound/`, or the doc
    /// explicitly marks the census as not-committed observation.
    #[test]
    fn defect_n_w24tr_rev5_starvation_evidence_uncommitted() {
        let dir = repo_root().join("kernel/logs/w24-third-reset-bound");
        let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        let doc = read_anchor(LANE_DOC);
        let marked = doc.contains("not committed")
            || doc.contains("uncommitted run")
            || doc.contains("not in the committed log")
            || doc.contains("no committed log");
        assert!(
            n > 2 || marked,
            "starved-run census still unverifiable: lane log dir \
             carries only the canonical pair (n={n}); doc does not \
             mark the numbers as not-committed observations"
        );
    }
}
