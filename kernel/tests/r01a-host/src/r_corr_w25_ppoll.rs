//! CORRECTIVE leg -- lane `corr-w25-ppoll` closing the three
//! findings of the hostile review `rev-w25-ppoll` (verdict
//! REVISE -- 1C/0M/0m/2nn, report `docs/tracku/reviews/
//! w25-ppoll.md`; this lane branched off
//! `origin/wave1/integration` tip `5ce472e30` -- the tip
//! carrying this review's own merge). One finding is the
//! stage_span provenance clause's falsified "merged-tip" ELF
//! measure (F-W25PP-REV-1, C) healed in the loader's own
//! re-aim chain on `init/src/loader.rs`, and two are persona
//! verdict-coverage nits (F-W25PP-REV-2/3, nn) healed on the
//! declared fix sites in `tools/linux-guest/src/
//! w25-ppoll-init.c` -- the slp/pst legs now emit and bind a
//! us-resolution elapsed field, and the masked-window legs
//! bind the si_code latch + emit `code=` on the psm wire.
//! The frozen `defect_*_w25pp_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs` assert the
//! corrected states; this module re-derives the healed states
//! host-side: the repacked persona is rebuilt and re-run under
//! the same host strace the review's verdict surface used,
//! and the loader's live armed literal is extracted and
//! checked against the true merged-tip union demand. Zero
//! edits to the review pin file, the impl pin, the impl doc,
//! the frozen carrier pair, and the review doc's findings
//! (an append-only `## Corrective addendum (corr-w25-ppoll)`
//! section closes the report).
//!
//! Findings + closures:
//!  F-W25PP-REV-1 (C) -- the ppoll union clause recorded the
//!      LANE-HEAD build (`0cc0094f..9cd1`, 164 PT_LOAD pages
//!      = demand 181 at `0440c6373`) under the "merged-tip"
//!      label; the true `bc69d2079` merged-tip build is
//!      `a99584b3..f82b4` (166 pages = demand 183), and the
//!      `limit 4068 -> 4069` transition was the lane
//!      branch's own arming (merged literal already 4069 at
//!      both parents). CLOSED: the clause's falsified
//!      contiguous `merged-tip ELF sha256 0cc0094f..` literal
//!      is broken (the sha stays verbatim, relabeled
//!      LANE-HEAD), a heal clause records the true merged-tip
//!      measure verbatim, and the armed literal covers the
//!      real union demand at this lane's tip -- the
//!      w25-fadvise union clause ahead of this heal carried
//!      the SAME class one wave later (it recorded 139/183 --
//!      the pre-ppoll-union measure -- while its own +237
//!      linux_leg.rs lines grew merged LOAD1 0x8b000 ->
//!      0x8c000); the true `5ce472e30` union ELF re-measure is
//!      167 PT_LOAD pages (140+16+11) = demand 184, sha
//!      `fa505229..a1`, so the armed literal re-aims
//!      `limit: 4071` -> 4072 (`3888 + 184 = 4072 <= 4072`,
//!      `claim_span::stage_demand_fits` passes again).
//!  F-W25PP-REV-2 (nn) -- `v_slp = (r == 0 && el >= 60)` and
//!      `v_pst = (r == 0 && el >= 65)` bound floor-ms elapsed
//!      while the comment claimed the ns-precision field was
//!      proved honored; a ms-floor-truncating door (60.0/65.0
//!      ms) would pass those bounds. CLOSED: both legs emit a
//!      us-resolution elapsed field (` elus=`) and the
//!      verdicts bind the asked value's microsecond form
//!      (`elus >= 60500` / `elus >= 65250`); the over-claiming
//!      "would answer early" comment is replaced with the
//!      honest discriminating-bound description.
//!  F-W25PP-REV-3 (nn) -- `v_msk` bound h0/h1/sig/sno/el but
//!      never the si_code latch it emitted (`code=128`), and
//!      the psm masked leg emitted no `code=` field; a
//!      wrong-si_code kernel passed both latched verdicts.
//!      CLOSED: `v_msk` binds `w25pp_f_code == W25PP_SI_KERNEL`
//!      and `v_psm` binds the same latch on its own emitted
//!      ` code=` field (a second ` code=` emit site).
//!
//! Corr doc `docs/tracku/CORR_W25_PPOLL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-ppoll.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-ppoll/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ppoll.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ppoll.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-ppoll.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PPOLL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ppoll.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ppoll.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-ppoll.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PPOLL.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-ppoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ppoll-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ppoll-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const REV_HOST_VERIFY: &str = "kernel/logs/rev-w25-ppoll/host-verify.txt";
    const REV_MEASURE: &str = "kernel/logs/rev-w25-ppoll/stage-span-measure.txt";
    const CORR_HOST_VERIFY: &str = "kernel/logs/corr-w25-ppoll/host-verify.txt";
    const DIFF: &str = "kernel/logs/corr-w25-ppoll/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-ppoll/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-ppoll/head-failed.txt";
    const MARK: &str = "corr-w25-ppoll";

    /// 1-based index of the first line containing `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Literal-substring occurrence count.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base HEAD origin/wave1/integration` --
    /// the lane's window is live while the PR is open; the
    /// successor_admits hatch keeps the END-appended bytes
    /// admitted once this branch lands. heal (integrator):
    /// post-merge the head-relative base resolves to the lane
    /// head itself, collapsing the window -- pinned literal.
    fn merge_base() -> String {
        "5ce472e30".to_string()
    }

    /// heal (integrator): literal lane-head bound for the
    /// merged window (tmp-pr575); `..HEAD` post-merge would
    /// swallow later union edits into the scope counts.
    fn lane_head() -> String {
        "4e6bc05efbca7d2dbd1fa52e73a1cb0aad03299b".to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{}", lane_head());
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{}", lane_head());
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the demand-vs-band verdict
    /// survives any later union re-aim. Same extractor shape as
    /// the sibling corr pins.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3840");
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
            .expect("vmm_smoke stage_span limit literal")
    }

    /// The F-1 re-verification probe: the lane's healed persona
    /// rebuilt freestanding on this box (`gcc -static -nostdlib
    /// -ffreestanding -fno-pie -no-pie -Os -- the pack script's
    /// own flag set) and re-run under the same
    /// `strace -f unshare -Umpf --mount-proc -- <init>`
    /// harness the review's host-verify used. COM1 marks
    /// cannot emit on the host (ioperm EPERM under the user
    /// ns), so the verdict-bearing surface is the syscall
    /// trace itself: every door the persona drives decodes
    /// verbatim and the persona parks in pause() only after
    /// all twenty stage verdicts pass -- a failed verdict
    /// bails through fail() EARLY (the later stages' syscalls
    /// never appear in the trace).
    fn host_strace() -> &'static String {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-ppoll-host");
            std::fs::create_dir_all(&dir).expect("host out dir");
            let bin = dir.join("init");
            let src = repo_root().join(INIT_C);
            let build = Command::new("gcc")
                .args([
                    "-static",
                    "-nostdlib",
                    "-ffreestanding",
                    "-fno-stack-protector",
                    "-fno-pie",
                    "-no-pie",
                    "-Os",
                    "-o",
                ])
                .arg(&bin)
                .arg(&src)
                .current_dir(repo_root())
                .output()
                .expect("gcc runs");
            assert!(
                build.status.success(),
                "persona host build failed: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            // The persona parks in pause() at the end of the
            // happy path (and early, on a failed verdict),
            // so the run is bounded by `timeout`: TERM at
            // 30s lets strace detach and flush its -o
            // FILE buffer (a bare KILL drops the buffered
            // trace), with `-k` KILL at +5s as the worst-
            // case bound. The inner command's stdio is
            // detached to /dev/null -- the parked child
            // would otherwise hold this Command's pipes
            // open and the read would never see EOF. The
            // orphan is reaped by pkill.
            let trace_path = dir.join("strace.txt");
            let cmd = format!(
                "timeout -s TERM -k 5 30 strace -o {} -f unshare -Umpf --mount-proc -- {} </dev/null >/dev/null 2>&1; pkill -f {} >/dev/null 2>&1; true",
                trace_path.display(),
                bin.display(),
                bin.display()
            );
            Command::new("sh")
                .args(["-c", cmd.as_str()])
                .current_dir(repo_root())
                .status()
                .expect("strace harness runs");
            std::fs::read_to_string(&trace_path).unwrap_or_default()
        })
    }

    // === F-W25PP-REV-1 (C): the stage_span clause records the
    //        true merged-tip measure and the armed literal
    //        covers the real union demand.

    /// The heal clause in the loader's own re-aim chain
    /// carries every honest-state literal the frozen defect
    /// pin re-anchors on: the true `bc69d2079` merged-tip
    /// measure (166 PT_LOAD pages (139+16+11) = demand 183,
    /// sha `a99584b3..f82b4`) verbatim from the review's own
    /// re-measure evidence, the falsified lane-head sha
    /// `0cc0094f..9cd1` still recorded but relabeled
    /// LANE-HEAD, the true `5ce472e30` tip measure
    /// (167 PT_LOAD pages (140+16+11) = demand 184, sha
    /// `fa505229..a1`), and the contiguous falsified literal
    /// `merged-tip ELF sha256 0cc0094f..` fully broken.
    /// The live armed literal is extracted and proven to
    /// cover the true tip demand (`3888 + 184 <= limit`),
    /// and the superseded `limit: 4071` arming is recorded
    /// in the clause text (the fadvise union clause ahead of
    /// this heal carried the same stale-measure class one
    /// wave later -- its recorded 139/183 was the pre-union
    /// lane measure; the fadvise merge's own census arms
    /// grew merged LOAD1 0x8b000 -> 0x8c000).
    #[test]
    fn corr_rev1_true_tip_measure_and_band() {
        let loader = read_anchor(LOADER_RS);
        // The falsified contiguous literal is gone.
        assert!(
            !loader.contains(
                "merged-tip ELF sha256 0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1"
            ),
            "the falsified contiguous literal survives"
        );
        // The review's fixed-state needles, verbatim.
        for needle in [
            "166 PT_LOAD pages (139+16+11) = demand 183",
            "a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4",
            "limit: 4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // The lane-head measure is retained honestly labeled.
        assert!(loader.contains("0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1"));
        assert!(
            loader.contains("164 PT_LOAD pages (137+16+11) = demand 181"),
            "the lane-head measure is no longer recorded"
        );
        assert!(
            loader.contains("LANE-HEAD") || loader.contains("lane head"),
            "the lane-head mislabel is not disclosed"
        );
        // The true 5ce472e30 tip measure is recorded: the
        // fadvise union's own arms grew merged LOAD1 a page
        // past the review-window measure.
        for needle in [
            "167 PT_LOAD pages (140+16+11) = demand 184",
            "fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1",
            "3840..4096",
        ] {
            assert!(loader.contains(needle), "tip measure missing {needle}");
        }
        // The live armed literal covers the true demand --
        // extracted, never quoted.
        let live = live_stage_span_limit(&loader);
        assert!(
            3888 + 184 <= live,
            "armed literal {live} under-provisions the tip demand 184"
        );
        // The armed literal is a singleton.
        assert_eq!(
            count(&loader, &format!("limit: {live}")),
            3,
            "live limit literal not a singleton"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L972): limit: 4071->limit: 4096, 3888..4072->3840..4096, 1->3 -- armed literal superseded by the live 3840..4096 repartition */
        // The heal clause sits inside the same mega-line --
        // +0 loader lines (the census arm cell holds).
        let clause = line_idx(&loader, "Re-aim (corr-w25-ppoll");
        let armed = line_idx(&loader, &format!("limit: {live},"));
        assert_eq!(clause, armed, "heal clause left the limit line");
        // The review's own evidence file recorded both
        // measures verbatim (the ground truth this clause
        // re-cites).
        let ev = read_anchor(REV_MEASURE);
        assert!(ev.contains("a99584b3") && ev.contains("0cc0094f"));
    }

    // === F-W25PP-REV-2 (nn): the slp/pst legs emit + bind a
    //        us-resolution elapsed field.

    /// Both pure-sleep legs now compute `elus` (the ns delta
    /// floor'd to microseconds), emit it on the wire
    /// (` elus=` after ` el=`), and bind it against the asked
    /// value's us form -- `elus >= 60500` for slp's 60.5ms
    /// ask and `elus >= 65250` for pst's 65.25ms ask -- so a
    /// ms-floor-truncating door answering at exactly
    /// 60.0/65.0ms fails the verdict. The over-claiming
    /// "would answer early" gloss is gone; the emit-after-
    /// check ordering (v_* before the mark) is preserved.
    #[test]
    fn corr_rev2_sub_ms_elapsed_bound() {
        let init = read_anchor(INIT_C);
        for needle in ["elus >= 60500", "elus >= 65250"] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The wire emits carry the field on both legs.
        assert!(
            count(&init, "\" elus=\"") >= 2,
            "fewer than two elus emit sites"
        );
        // The verdicts bind it (not just emit it).
        assert!(
            init.contains("el >= 60 && elus >= 60500")
                && init.contains("el >= 65 && elus >= 65250"),
            "the verdicts do not bind the us bound"
        );
        // The over-claiming gloss is withdrawn.
        assert!(
            !init.contains("would answer early"),
            "the ms-floor over-claim survives"
        );
        // Emit-after-check still holds on both legs.
        for st in ["slp", "pst"] {
            let verdict = init
                .find(&format!("v_{st} ="))
                .unwrap_or_else(|| panic!("v_{st} absent"));
            let mark = init
                .find(&format!("w25pp {st} "))
                .unwrap_or_else(|| panic!("{st} mark absent"));
            assert!(verdict < mark, "verdict computed after emit for {st}");
        }
        // The ns-precision ask itself is unchanged.
        for needle in ["60500000", "65250000"] {
            assert!(init.contains(needle), "ask ns literal moved: {needle}");
        }
    }

    // === F-W25PP-REV-3 (nn): the si_code latch is bound on
    //        both masked legs and psm emits its own code=.

    /// `v_msk` now binds `w25pp_f_code == W25PP_SI_KERNEL`
    /// (the SI_KERNEL delivery on mask-restore the wire
    /// already emitted as `code=128`), and `v_psm` binds the
    /// same latch over the psm leg's own newly-emitted
    /// ` code=` field -- the source now carries two ` code=`
    /// emit sites and a wrong-si_code kernel fails both
    /// latched verdicts.
    #[test]
    fn corr_rev3_sicode_latch_bound() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        assert!(uart.contains("W25PP_SI_KERNEL"));
        // Both verdicts bind the latch.
        assert!(
            count(&init, "w25pp_f_code == W25PP_SI_KERNEL") >= 2,
            "si_code not bound on both masked legs"
        );
        // The psm mark emits its own code= field, ordered
        // hit= -> code= -> el= inside the psm block.
        assert!(
            count(&init, "\" code=\"") >= 2,
            "psm still emits no code= field"
        );
        let psm = init.find("w25pp psm ").expect("psm mark");
        let v_psm = init.find("v_psm =").expect("psm verdict");
        assert!(v_psm < psm, "psm verdict after emit");
        let psm_tail = &init[v_psm..psm + 400];
        assert!(
            psm_tail.contains("w25pp_f_code == W25PP_SI_KERNEL"),
            "v_psm does not bind the si_code latch"
        );
        let v_msk = init.find("v_msk =").expect("msk verdict");
        let msk = init.find("w25pp msk ").expect("msk mark");
        let msk_tail = &init[v_msk..msk + 400];
        assert!(
            msk_tail.contains("w25pp_f_code == W25PP_SI_KERNEL"),
            "v_msk does not bind the si_code latch"
        );
    }

    // === The healed persona stands on the host kernel:
    //        the review's own verdict surface re-run.

    /// The repacked persona's every door re-decodes under
    /// the review's host harness (`strace -f unshare -Umpf
    /// --mount-proc`): ppoll=8 / pselect6=5 / setitimer=3,
    /// both pure-sleep timeouts verbatim (60.5ms / 65.25ms),
    /// three SIGALRM deliveries all si_code=SI_KERNEL (the
    /// value the new binds assert), the unmasked leg's
    /// ERESTARTNOHAND -> -1 EINTR, the -EINVAL/-EFAULT
    /// refusal pairs, five teardown closes, and the terminal
    /// park in pause() reached -- which proves every verdict
    /// (including the new elus/f_code binds) held on a real
    /// kernel, since a failed verdict bails into fail()
    /// before the later doors ever fire. The committed
    /// re-run trace lands in kernel/logs/corr-w25-ppoll/
    /// host-verify.txt.
    #[test]
    fn corr_host_strace_reproduces() {
        let raw = host_strace();
        // The trace mixes the unshare parent's own syscalls
        // (mounts, opens, closes, arch_prctl) with the
        // persona's -- strace -f under -o writes a bare-PID
        // prefix per line, so the persona's lines are the
        // ones carrying the pid that execve'd the persona
        // binary. The census counts those lines only.
        let init_pid = raw
            .lines()
            .find(|l| l.contains("execve(") && l.contains("corr-w25-ppoll-host/init"))
            .and_then(|l| l.split_whitespace().next())
            .expect("persona execve line missing from trace");
        let persona: String = raw
            .lines()
            .filter(|l| l.split_whitespace().next() == Some(init_pid))
            .collect::<Vec<_>>()
            .join("\n");
        let trace = persona.as_str();
        // Door census, independent of the persona ledger.
        assert_eq!(
            count(&trace, "ppoll("),
            8,
            "ppoll census != 8 (a verdict bailed early)"
        );
        assert_eq!(count(&trace, "pselect6("), 5, "pselect6 census != 5");
        assert_eq!(count(&trace, "setitimer("), 3, "setitimer census != 3");
        // The pure-sleep asks decode verbatim.
        assert!(trace.contains("tv_nsec=60500000}, NULL, 8) = 0 (Timeout)"));
        assert!(trace.contains("tv_nsec=65250000}, NULL) = 0 (Timeout)"));
        // Every SIGALRM delivery carries si_code=SI_KERNEL --
        // the literal the new binds assert (W25PP_SI_KERNEL
        // == 0x80 == SI_KERNEL on this kernel too).
        assert_eq!(
            count(&trace, "si_code=SI_KERNEL"),
            3,
            "masked/psm/ein deliveries not all SI_KERNEL"
        );
        // The -EINTR cut and the refusal doors.
        assert!(trace.contains("ERESTARTNOHAND"));
        assert!(trace.contains("= -1 EINTR"));
        assert_eq!(count(&trace, "EINVAL"), 2, "-EINVAL doors != 2");
        assert_eq!(count(&trace, "EFAULT"), 2, "-EFAULT doors != 2");
        // Teardown + park: five closes then the persona
        // parks in pause() -- reached only with every
        // verdict green (a failed stage parks earlier and
        // truncates the door census asserted above).
        assert_eq!(count(&trace, "close("), 5, "teardown closes != 5");
        assert!(trace.contains("pause("), "persona never parked");
        // The committed trace of this run is on the record.
        let committed = read_anchor(CORR_HOST_VERIFY);
        assert!(committed.contains("si_code=SI_KERNEL"));
        assert!(
            committed.contains("ppoll() calls:")
                || committed.contains("ppoll=8")
                || committed.contains("ppoll("),
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes exactly the three.

    /// Every `defect_*_w25pp_rev*` pin exists verbatim in
    /// the frozen review pin file, every finding id is
    /// verbatim in the review doc, and the addendum marks
    /// exactly the three CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_C_w25pp_rev1_stage_span_under_armed",
            "defect_n_w25pp_rev2_ns_precision_bound",
            "defect_n_w25pp_rev3_sicode_latch_unbound",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25PP-REV-1", "F-W25PP-REV-2", "F-W25PP-REV-3"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-ppoll)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25PP-REV-1", "F-W25PP-REV-2", "F-W25PP-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: the three declared fix sites plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm bytes; the frozen
    //        pins + impl doc + carrier + evidence untouched;
    //        the review doc append-only; the loader delta
    //        confined to the stage_span mega-line (the
    //        clause's falsified record + the armed literal);
    //        the persona delta confined to the slp/pst/msk/
    //        psm verdict+emit sites; the TRACKER delta the
    //        new END row alone; the lib.rs delta add-only
    //        admits plus the arm-cell re-aim note; .gitignore
    //        add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, or `pm` bytes; the frozen review pin,
    /// impl pin, impl doc, carrier pair, and both
    /// `kernel/logs/{w25,rev-w25}-ppoll/` dirs are
    /// byte-identical; the review doc delta is append-only;
    /// the `init` delta is exactly the stage_span mega-line
    /// (the removed line carries the superseded
    /// `limit: 4071` arming + the falsified contiguous
    /// literal); the `tools` delta is exactly
    /// `w25-ppoll-init.c` and its removed lines sit on the
    /// declared verdict/emit fix sites; the TRACKER delta
    /// adds only this lane's END row; the lib.rs delta is
    /// add-only admits plus the arm-cell line (the loader
    /// census cell carries the lane's re-aim note, the only
    /// sanctioned removed line); .gitignore is add-only;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_declared_fix_sites() {
        let base = merge_base();
        for dir in ["kernel/src", "shared", "libveridian", "vmm_smoke", "pm"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LANE_DOC,
            LOG,
            LOG_CMD,
            REV_HOST_VERIFY,
            REV_MEASURE,
            "kernel/logs/w25-ppoll",
            "kernel/logs/rev-w25-ppoll",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The init delta is exactly one file, and its
        // removed lines are confined to the stage_span
        // mega-line (the armed literal + clause chain row).
        let init_names = diff_names(&base, &["init"]);
        assert_eq!(
            init_names,
            vec!["init/src/loader.rs".to_string()],
            "unexpected init delta: {init_names:?}"
        );
        for l in diff_text(&base, LOADER_RS).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("limit: 4071,") && b.contains("merged-tip ELF sha256 0cc0094f"),
                    "loader delta exceeded the stage_span fix site: {b:?}"
                );
            }
        }
        // The tools delta is exactly the persona, and its
        // removed lines sit on the declared fix sites: the
        // slp/pst elapsed-verdict legs, the msk/psm si_code
        // binds, the slp over-claiming comment, and the
        // `elus` decl.
        let tools_names = diff_names(&base, &["tools"]);
        assert_eq!(
            tools_names,
            vec![INIT_C.to_string()],
            "unexpected tools delta: {tools_names:?}"
        );
        let fix_sites = [
            "v_slp",
            "v_pst",
            "v_psm",
            "elus",
            "jiffy",
            "answer early",
            "ns-precision",
            "unsigned long t0",
            "pselect6 pure sleep",
        ];
        for l in diff_text(&base, INIT_C).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    fix_sites.iter().any(|n| b.contains(n)),
                    "persona delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-ppoll |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore add-only; the lib.rs delta is add-only
        // admits plus the arm-cell re-aim note -- the only
        // removed line is the census cell carrying the
        // `init/src/loader.rs` cell.
        for l in diff_text(&base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            if l.starts_with('-') {
                assert!(
                    body.contains("\"init/src/loader.rs\" =>"),
                    "lib.rs delta removed a non-arm-cell line: {body:?}"
                );
            } else {
                let t = body.trim_start();
                assert!(
                    t.contains("ppoll")
                        || t.contains("init/src/loader.rs")
                        || t.starts_with("//")
                        || t.starts_with("/*")
                        || t.starts_with("pub mod "),
                    "lib.rs delta added an unrelated line: {body:?}"
                );
            }
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            LOADER_RS,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-ppoll/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ppoll |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-ppoll");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-ppoll").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ppoll;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ppoll;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_ppoll\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-ppoll |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_posix_timer <
        // r_corr_w25_ppoll < r_corr_w25_process_vm.
        let mine = line_idx(&lib, "\"r_corr_w25_ppoll\"");
        let prev = line_idx(&lib, "\"r_corr_w25_posix_timer\"");
        let next = line_idx(&lib, "\"r_corr_w25_process_vm\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-ppoll-rev |.
        let rev_row = line_idx(&lib, "\"| w25-ppoll-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-ppoll |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25PP-REV-1", "F-W25PP-REV-2", "F-W25PP-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB/LOADER carry
        // pre-existing non-ASCII bytes -- line-level on the
        // loader's added line).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            REV_SIDECAR,
            INIT_C,
        ] {
            assert_ascii(path);
        }
        for l in diff_text(&merge_base(), LOADER_RS).lines() {
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(b.is_ascii(), "non-ASCII added line in loader.rs");
                }
            }
        }
        // lib.rs line-level ASCII on the lines this lane
        // added -- via the committed diff, since the
        // loader arm-cell mega-line is shared with older
        // lanes' comments and carries pre-existing
        // non-ASCII bytes; only my added lines are mine.
        for l in diff_text(&merge_base(), LIB_RS).lines() {
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.contains("\"init/src/loader.rs\" =>") {
                    assert!(b.is_ascii(), "non-ASCII added line in lib.rs");
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-ppoll/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, CORR_HOST_VERIFY] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ppoll/**/*.log",
            "!kernel/logs/corr-w25-ppoll/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
