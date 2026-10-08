//! CORRECTIVE leg -- lane `corr-w25-fd-notify` closing the
//! four record findings of the hostile review
//! `rev-w25-fd-notify` (verdict REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W25-FD-NOTIFY.md`, merged onto
//! `wave1/integration` at `1ca319e96`). The
//! `defect_*_w25fd_revN` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs` assert
//! the corrected states; all four flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-fd-notify)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25FD-REV-1 (m) -- the doc, the TRACK-U impl row, and
//!      the impl pin docstring all narrated
//!      `timerfd_settime` 30ms one-shot -> `poll(5000)`,
//!      omitting the SECOND `timerfd_settime` -- a fresh
//!      500ms one-shot the persona re-arms adjacent to the
//!      call (`its.it_value.tv_nsec = 500000000`) because the
//!      30ms arm expired inside the emit gap between the
//!      marks; the carrier's `pol ... ela=2287` measured that
//!      500ms arm. CLOSED: all three record surfaces name the
//!      500ms re-arm (the impl sidecar already disclosed it).
//!  F-W25FD-REV-2 (n) -- the impl sidecar glossed `sbk` as
//!      the semaphore fd's storeback check; the mark is the
//!      `rt_sigprocmask(SIG_BLOCK, {USR1})` stage's emit (the
//!      semaphore fd's own stages are `sem`/`sct`). CLOSED:
//!      the gloss names the mask-block stage.
//!  F-W25FD-REV-3 (n) -- the w25-fd-uart.h nr comment listed
//!      `sys_timerfd_settime ... nr 284`; the define below it
//!      is the correct `286` (284 is eventfd's nr). CLOSED:
//!      the comment carries `nr 286`.
//!  F-W25FD-REV-4 (n) -- the impl pin's stage_span assertion
//!      cited the live `limit: 4030` beside the PREDECESSOR
//!      heal's `124 PT_LOAD` / `demand 141`; the 4030 heal's
//!      own numbers are `125 PT_LOAD` / `demand 142`.
//!      CLOSED: the pin asserts the live heal's own literals
//!      (the sanctioned impl-pin literal fix).
//!
//! No corrective carrier re-run is owed: every fix is a
//! record-text correction (doc/row/pin docstring naming the
//! disclosed re-arm, the sidecar's `sbk` gloss, the door's
//! nr comment) or an impl-pin literal citation, so the
//! emitted wire bytes on every exercised path are unchanged
//! and the committed carrier stays the runtime evidence
//! under the frozen pins. Zero `kernel/src`/`shared`/`init`/
//! `libveridian` bytes and zero `vmm_smoke` bytes; the
//! `tools` delta is exactly the w25-fd-uart.h comment fix.
//!
//! Corr doc `docs/tracku/CORR_W25_FD_NOTIFY.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-fd-notify.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-fd-notify/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fd_notify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FD-NOTIFY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FD_NOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fd-notify.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FD_NOTIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fd-notify.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-fd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fd-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w25-fd-notify";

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

    // === F-W25FD-REV-1: every record surface names the 500ms
    //     re-arm the headline wait measured ===

    /// Re-derived: the persona's second `timerfd_settime` -- a
    /// fresh 500ms one-shot (`its.it_value.tv_nsec =
    /// 500000000`) -- still precedes the `w25_poll(&pfd, 1,
    /// 5000)` call bracketed by `clock_gettime`, and the
    /// carrier's `pol rc=1 ev=1 ela=2287` is that arm (~4.6x
    /// dilation, not the ~76x a live 30ms arm would need).
    /// FIXED: the lane doc, the TRACK-U impl row, and the
    /// impl pin docstring each name the 500ms re-arm (the
    /// impl sidecar already disclosed it).
    #[test]
    fn corr_rev1_record_names_500ms_rearm() {
        // Code re-anchor: the second settime still precedes
        // the poll call in the persona, bracketed by
        // clock_gettime.
        let src = read_anchor(INIT_C);
        let rearm = line_idx(&src, "its.it_value.tv_nsec = 500000000");
        let poll = line_idx(&src, "w25_poll(&pfd, 1, 5000)");
        assert!(rearm < poll, "persona 500ms re-arm drifted");
        assert!(src.contains("w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts0)"));
        assert!(src.contains("w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts1)"));
        // The carrier's measured wait is that arm.
        let log = read_anchor(LOG);
        assert!(log.contains("w25fd pol rc=1 ev=1 ela=2287 ok=1"));
        // The reference surface (impl sidecar) always disclosed
        // it -- keep it that way.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("500ms") || sidecar.contains("500 ms"),
            "impl sidecar lost its own 500ms disclosure"
        );
        // FIXED surfaces: doc, TRACK-U impl row, impl pin
        // docstring each name the re-arm's magnitude.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("500ms") || doc.contains("500 ms"),
            "lane doc still omits the 500ms re-arm"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-fd-notify");
        assert!(
            row.contains("500ms") || row.contains("500 ms"),
            "TRACK-U impl row still omits the 500ms re-arm"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("500ms") || pin.contains("500 ms"),
            "impl pin docstring still omits the 500ms re-arm"
        );
    }

    // === F-W25FD-REV-2: the `sbk` gloss names the mask-block
    //     stage ===

    /// Re-derived: the `w25fd sbk` emit still sits adjacent to
    /// the `w25_rt_sigprocmask(W25_SIG_BLOCK` call in the
    /// persona (the semaphore fd's own section -- the
    /// EFD_SEMAPHORE create -- runs earlier), and the carrier
    /// carries `w25fd sbk rc=1` exactly once. FIXED: the
    /// impl sidecar's `sbk =` gloss names the mask-block
    /// stage, not the semaphore fd.
    #[test]
    fn corr_rev2_sbk_gloss_names_mask_block() {
        // Code re-anchor: `sbk` is emitted immediately after
        // the SIG_BLOCK call; the semaphore stage is elsewhere.
        let src = read_anchor(INIT_C);
        let procmask = line_idx(&src, "w25_rt_sigprocmask(W25_SIG_BLOCK");
        let sbk_emit = line_idx(&src, "\"veridian-ldd guest: w25fd sbk rc=\"");
        assert!(
            sbk_emit - procmask <= 4,
            "sbk mark no longer adjacent to the SIG_BLOCK call"
        );
        let sem = line_idx(&src, "W25_EFD_SEMAPHORE");
        assert!(sem < procmask, "semaphore section order drifted");
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("w25fd sbk rc=1").count(),
            1,
            "carrier sbk mark count drifted"
        );
        // FIXED: the sidecar's `sbk =` gloss names the
        // mask-block stage.
        let sidecar = read_anchor(LANE_SIDECAR);
        let gloss = sidecar
            .lines()
            .find(|l| l.contains("sbk ="))
            .expect("sidecar glosses sbk");
        assert!(
            gloss.contains("sigprocmask") || gloss.contains("SIG_BLOCK") || gloss.contains("block"),
            "sidecar `sbk` gloss does not name the mask-block stage"
        );
    }

    // === F-W25FD-REV-3: the door's nr comment agrees with
    //     the define ===

    /// Re-derived: the comment line's `nr <N>` and the
    /// `#define W25_SYS_timerfd_settime <N>` now carry the
    /// same number -- 286, the x86_64 timerfd_settime syscall
    /// (284 is eventfd's nr). FIXED: the comment cites nr 286.
    #[test]
    fn corr_rev3_uart_settime_nr_consistent() {
        let uart = read_anchor(UART_H);
        // The define is the reference: parse its number.
        let define = uart
            .lines()
            .find(|l| l.contains("#define W25_SYS_timerfd_settime"))
            .expect("settime define present");
        let def_nr: u64 = define
            .split_whitespace()
            .last()
            .expect("define value")
            .parse()
            .expect("define nr parses");
        assert_eq!(def_nr, 286, "the define itself drifted");
        // FIXED: the comment's `nr <N>` equals the define.
        let comment = uart
            .lines()
            .find(|l| l.contains("sys_timerfd_settime(fd, flags"))
            .expect("nr comment present");
        let com_nr: u64 = comment
            .rsplit("nr ")
            .nth(0)
            .expect("nr token")
            .split_whitespace()
            .next()
            .expect("nr value")
            .parse()
            .expect("comment nr parses");
        assert_eq!(
            com_nr, def_nr,
            "nr comment {com_nr} disagrees with the define {def_nr}"
        );
    }

    // === F-W25FD-REV-4: the impl pin cites the live heal's
    //     own literals ===

    /// Re-derived: the live `limit: 4030` line in loader.rs
    /// carries the w25-fd-notify union re-aim's own literals
    /// -- `125 PT_LOAD pages (101+13+11)` and `demand 142` --
    /// while the predecessor unix-socket heal's `124 PT_LOAD`
    /// / `demand 141` survives only in the earlier provenance
    /// blocks. FIXED: the impl pin's stage_span assertion
    /// cites the live heal's own numbers.
    #[test]
    fn corr_rev4_pin_cites_live_heal_literals() {
        let loader = read_anchor(LOADER_RS);
        /* Re-aim (integrator): file-mmap union moved the live
        heal literals 4030/125/142 -> 4031/126/143; assertions
        keep their meaning (pin cites the LIVE heal's own
        literals), only the literals re-aimed. */
        assert!(loader.contains("limit: 4096" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */) /* Re-aim (integrator): fifo-pipe union 145 */); /* heal (w25-heal-mechanical, AMBIENT_RED L939): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("134 PT_LOAD pages (109+14+11)"), /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
            "live heal PT_LOAD literal missing"
        );
        assert!(
            loader.contains("demand 153"), /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
            "live heal demand missing"
        );
        // The predecessor heal's literals remain in the chain
        // (the earlier blocks are honest provenance).
        assert!(loader.contains("124 PT_LOAD"));
        assert!(loader.contains("demand 141"));
        // FIXED: the impl pin cites the live heal's literals.
        /* Re-aim (integrator): file-mmap union moved the live
        literals 125/142 -> 126/143. */
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */ && pin.contains("demand 153"), /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fifo-pipe union */
            "impl pin still cites only the predecessor literals"
        );
    }

    // === The defect pins + finding ids are intact ===

    /// The four `defect_*_w25fd_revN` pin names exist verbatim
    /// in the frozen review pin file, the four finding ids
    /// exist in the review doc, and the append-only corrective
    /// addendum marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25fd_rev1_poll_rearm_undisclosed",
            "defect_n_w25fd_rev2_sbk_gloss",
            "defect_n_w25fd_rev3_uart_settime_nr",
            "defect_n_w25fd_rev4_stage_span_pin_literals",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25FD-REV-1",
            "F-W25FD-REV-2",
            "F-W25FD-REV-3",
            "F-W25FD-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-fd-notify)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, or `libveridian`
    /// bytes and no `vmm_smoke` bytes; the `tools` delta is
    /// exactly the w25-fd-uart.h nr-comment fix; the frozen
    /// review pin file is byte-identical.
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
            vec![UART_H.to_string()],
            "tools delta must be exactly the w25-fd-uart.h fix: {tools:?}"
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
            last_row.starts_with("| corr-w25-fd-notify |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-fd-notify |"));
        assert!(
            tracker_row(&ledger, "w25-fd-notify").is_ascii()
                && tracker_row(&ledger, "corr-w25-fd-notify").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fd_notify;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fd_notify;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fd_notify\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-fd-notify |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FD-REV-1",
            "F-W25FD-REV-2",
            "F-W25FD-REV-3",
            "F-W25FD-REV-4",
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
            IMPL_PIN,
            UART_H,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-fd-notify/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fd-notify/**/*.log",
            "!kernel/logs/corr-w25-fd-notify/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
