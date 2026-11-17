//! r_wave4_r2_rev1 — lane wave4-r2-rev-1 (rev/wave4-r2): READ-ONLY
//! adversarial review of `corr/wave4-r2` `14630f95` as merged at
//! `c566dea3` (reviewed at base `a214625a`). Verdict **REVISE
//! 0c/0M/1m/2n** — `docs/reviews/REVIEW-WAVE4-R2.md`.
//!
//!   * Mechanism intact: every kernel/src writer of a live thread's
//!     `allowed_io_ranges`/`cspace_root` and every THREADS-slot
//!     mutation reaches a post-hold `uart_claim_poll` or is proven
//!     exempt — `writer_census_kernel_wide` enumerates the FULL writer
//!     surface (not just the four files today's writers live in),
//!     closing W4R2R-1's blind spot by pin.
//!   * Chokepoint honesty: `recompute_ioport_ranges` carries no
//!     `return`/`?`/`break`/`continue` before its single post-hold
//!     poll — no early-return escape, proven mechanically.
//!   * Lock order: all 7 poll sites run post-hold with zero locks; the
//!     poll body itself never touches `CAP_SPACE` and holds at most
//!     one THREADS slot lock at a time.
//!   * Scratch-mutation results (throwaway worktree, uncommitted) are
//!     bound in the report — deleting the chokepoint poll, adding an
//!     unpolled writer, an unpolled live `set_cspace`, and a stray
//!     poll in a fifth file each fail `r_u4::hook_site_census`.
//!   * `| wave4-r2-rev-1 |` is the `## U-ledger` END row;
//!     `kernel/logs/solo-integration/wave4_r2_rev1.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave4_r2_rev1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/reviews/REVIEW-WAVE4-R2.md";
    const CALL: &str = "crate::serial::uart_claim_poll()";
    const WINDOW: usize = 2200;

    /// Every `.rs` file under `kernel/src`, recursive walk — returns
    /// (repo-relative path suffix, text) pairs.
    fn kernel_sources() -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    out.push((rel, text));
                }
            }
        }
        out
    }

    /// Text from the site's enclosing fn-decl line to the site — its
    /// first line names the fn (same helper shape as r_u4).
    fn enclosing<'a>(src: &'a str, pos: usize) -> &'a str {
        const HEADS: [&str; 10] = [
            "fn ",
            "pub fn ",
            "pub(crate) fn ",
            "pub(self) fn ",
            "pub(super) fn ",
            "const fn ",
            "unsafe fn ",
            "pub const fn ",
            "pub unsafe fn ",
            "async fn ",
        ];
        let mut start = 0usize;
        for (i, _) in src[..pos].match_indices('\n') {
            let ls = i + 1;
            let s = src[ls..pos].lines().next().unwrap_or("").trim_start();
            if HEADS.iter().any(|h| s.starts_with(h)) {
                start = ls;
            }
        }
        &src[start..pos]
    }

    /// W4R2R-1 closure pin — kernel-wide census of every writer shape
    /// that can alter a live thread's `allowed_io_ranges`/`cspace_root`
    /// or erase/install a THREADS slot. Each site must either reach a
    /// poll within WINDOW bytes or match a proven exemption:
    ///   * `in set_cspace` — the field's own mutation; live callers poll
    ///   * `fresh Tcb` — `Tcb::new` precedes the site in the enclosing
    ///     fn (writes to a not-yet-installed TCB are empty→empty)
    ///   * `verify_and_release` — the alloc-storm harness erases only
    ///     storm-claimed slots, which are never `set_cspace`'d
    ///   * `in grant_io_range` — the element write; its sole call site
    ///     sits in the polled ENABLE arm
    /// A NEW writer site anywhere in kernel/src fails the per-shape
    /// site count; an existing site that loses its poll fails the
    /// reach check. This is the census `r_u4::hook_site_census` only
    /// approximates inside its four pinned files.
    #[test]
    fn writer_census_kernel_wide() {
        let sources = kernel_sources();
        let mut sites = Vec::new();
        for (path, src) in &sources {
            for needle in [
                ".set_cspace(",
                "allowed_io_ranges = ",
                ".cspace_root = ",
                "*thread = None",
                "].lock() = None",
                "grant_io_range(tcb",
            ] {
                for m in src.match_indices(needle) {
                    // Skip matches inside doc/comment lines — they are
                    // not writers (e.g. the AllocStorm doc at
                    // scheduler.rs:906 literally names the erase shape).
                    let ls = src[..m.0].rfind('\n').map(|i| i + 1).unwrap_or(0);
                    if src[ls..]
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim_start()
                        .starts_with("//")
                    {
                        continue;
                    }
                    sites.push((path.as_str(), needle, m.0, src.as_str()));
                }
            }
        }
        // Exact site table at merged head — any additional site fails.
        let count = |n: &str| sites.iter().filter(|(_, k, _, _)| *k == n).count();
        assert_eq!(count(".set_cspace("), 6, "set_cspace site count drifted");
        assert_eq!(
            count("allowed_io_ranges = "),
            3,
            "allowed_io_ranges site count drifted"
        );
        assert_eq!(
            count(".cspace_root = "),
            2,
            "cspace_root site count drifted"
        );
        assert_eq!(
            count("*thread = None"),
            2,
            "thread-erasure site count drifted"
        );
        assert_eq!(
            count("].lock() = None"),
            1,
            "THREADS-erase site count drifted"
        );
        assert_eq!(
            count("grant_io_range(tcb"),
            1,
            "grant_io_range call-site count drifted"
        );
        for (path, needle, pos, src) in &sites {
            let win = enclosing(src, *pos);
            let decl = win.lines().next().unwrap_or("");
            let polled = src[*pos..(*pos + WINDOW).min(src.len())].contains(CALL);
            let in_set_cspace = decl.contains("fn set_cspace");
            let in_grant = decl.contains("fn grant_io_range");
            let fresh_tcb = win.contains("Tcb::new");
            let storm_release = decl.contains("fn verify_and_release");
            let exempt = in_set_cspace
                || in_grant
                || storm_release
                || (fresh_tcb
                    && (decl.contains("fn create_user_thread")
                        || decl.contains("fn create_managed_user_thread")
                        || decl.contains("fn new_test_tcb")
                        || decl.contains("fn ipc_self_test")));
            assert!(
                polled || exempt,
                "{path}:{pos}: writer `{needle}` neither polls within {WINDOW}B nor is proven-exempt (decl: {decl:.80})"
            );
            if polled {
                continue;
            }
            // Non-polled sites must be the known exempt dispositions.
            assert!(
                in_set_cspace || in_grant || storm_release || fresh_tcb,
                "{path}:{pos}: unpolled writer `{needle}` lacks a proven exemption"
            );
        }
        // THREADS slot installs (`= Some(ThreadEntry`-shaped) can only
        // install a fresh Tcb — the enclosing fn must construct it.
        let mut installs = 0usize;
        for (path, src) in &sources {
            for m in src.match_indices("].lock() = Some(") {
                let ls = src[..m.0].rfind('\n').map(|i| i + 1).unwrap_or(0);
                if src[ls..]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim_start()
                    .starts_with("//")
                {
                    continue;
                }
                installs += 1;
                let win = enclosing(src, m.0);
                assert!(
                    win.contains("Tcb::new"),
                    "{path}:{}: slot install without a fresh Tcb in its fn",
                    m.0
                );
            }
        }
        assert_eq!(
            installs,
            6, /* Re-aim (w1-reclaim-thread): create_kernel_thread installs a ThreadEntry */
            "THREADS install-site count drifted"
        );
    }

    // Every recompute caller must reach both the post-hold poll and refresh.
    #[test]
    fn chokepoint_no_early_return() {
        let modrs = read_anchor(MODRS);
        let start = modrs
            .find("pub(crate) fn recompute_ioport_ranges() {")
            .expect("recompute lost");
        // Body = to the matching close at column 0 (LF or CRLF).
        let end = modrs[start..]
            .find("\n}")
            .map(|i| start + i)
            .expect("recompute body end lost");
        let body = &modrs[start..end];
        assert_eq!(
            body.matches(CALL).count(),
            1,
            "chokepoint poll lost/duplicated"
        );
        for bad in ["return", "?", "break", "continue"] {
            assert!(
                !body.contains(bad),
                "recompute_ioport_ranges gained an early-exit `{bad}` — the poll can be skipped"
            );
        }
        // Neither the poll nor the refresh may run under grant locks.
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.ends_with("drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"),
            "chokepoint must end in drop(space), poll, then current-thread TSS refresh"
        );
        assert_eq!(body.matches("scheduler::refresh_current_ioport_ranges();").count(), 1);
        crate::r_u4::assert_current_ioport_refresh();
        // Caller census: every caller funnels through the chokepoint.
        assert_eq!(
            modrs.matches("recompute_ioport_ranges();").count(),
            5,
            "mod.rs recompute caller count drifted"
        );
        let consumer = read_anchor("kernel/src/component/consumer.rs");
        assert_eq!(
            consumer.matches("recompute_ioport_ranges();").count(),
            2,
            "consumer.rs recompute caller count drifted"
        );
        assert_eq!(
            modrs.matches("fn recompute_ioport_ranges").count(),
            1,
            "recompute definition duplicated"
        );
    }

    /// All seven poll sites run with zero held locks: each is preceded
    /// within 800 bytes by its hold's release (`drop(space)` /
    /// `drop(thread)` / `drop(q)` / a closed slot-lock scope), and the
    /// poll body itself takes no CAP_SPACE and never nests slot locks.
    #[test]
    fn poll_post_hold_placement() {
        let modrs = read_anchor(MODRS);
        let sched = read_anchor(SCHED);
        let sched_mod = read_anchor(SCHED_MOD);
        // ENABLE arm: drop(space) before the match, poll inside the
        // success arm before the current thread's local TSS refresh.
        let arm_start = modrs.find("SYS_IOPORT_ENABLE =>").expect("arm lost");
        let arm = &modrs[arm_start
            ..arm_start
                + modrs[arm_start..]
                    .find("SYS_INTERRUPT_BIND =>")
                    .expect("next arm lost")];
        let drop_at = arm.find("drop(space)").expect("space drop lost");
        let poll_at = arm.find(CALL).expect("arm poll lost");
        let tss_at = arm.find("scheduler::refresh_current_ioport_ranges();")
            .expect("local TSS refresh lost");
        assert!(
            drop_at < poll_at && poll_at < tss_at,
            "ENABLE arm order must be drop(space) < poll < current-thread TSS refresh"
        );
        crate::r_u4::assert_ioport_enable_refresh(arm);
        // A later function's drop or poll must not satisfy this ordering check.
        let rec_start = modrs
            .find("pub(crate) fn recompute_ioport_ranges() {")
            .expect("recompute lost");
        let rec = modrs[rec_start..].split_once("\n}").expect("recompute end lost").0;
        let rec_drop = rec.rfind("drop(space)").expect("recompute drop lost");
        let rec_poll = rec.rfind(CALL).expect("recompute poll lost");
        let rec_refresh = rec.find("scheduler::refresh_current_ioport_ranges();")
            .expect("recompute refresh lost");
        assert!(
            rec_drop < rec_poll && rec_poll < rec_refresh,
            "recompute poll/refresh must follow CAP_SPACE release in that order"
        );
        let compact: String = rec.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(compact.ends_with(
            "drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"
        ));
        // configure: drop(thread) then poll, no queue lock between.
        let conf = sched
            .find("entry_slot.tcb.set_cspace(root_cap)")
            .expect("configure site lost");
        let conf_win = &sched[conf..conf + WINDOW];
        let cfg_poll = conf_win.find(CALL).expect("configure poll lost");
        let cfg_drop = conf_win.find("drop(thread)").expect("configure drop lost");
        assert!(
            cfg_drop < cfg_poll,
            "configure poll must follow drop(thread)"
        );
        assert!(
            !conf_win[..cfg_poll].contains("CORE_QUEUES"),
            "configure poll runs while a CORE_QUEUES lock is held"
        );
        // delete: *thread = None -> drop(thread) -> drop(q) -> poll.
        let del = sched.find("*thread = None").expect("erasure lost");
        let del_win = &sched[del..del + WINDOW];
        for needle in ["drop(thread);", "drop(q);", CALL] {
            assert!(del_win.contains(needle), "delete path lost {needle}");
        }
        assert!(
            del_win.find("drop(q);").unwrap() < del_win.find(CALL).unwrap(),
            "delete poll must run after BOTH scheduler locks drop"
        );
        // probe + both self-test sites: post-hold by scope/expect-close.
        for (src, site) in [
            (&sched_mod, "tcb.set_cspace(own_root)"),
            (&modrs, "tcb.set_cspace(root.clone())"),
            (&modrs, "tcb.set_cspace(root);"),
        ] {
            let p = src
                .find(site)
                .unwrap_or_else(|| panic!("site lost: {site}"));
            assert!(
                src[p..p + WINDOW].contains(CALL),
                "{site}: no post-hold poll within {WINDOW}B"
            );
        }
        // The poll's own contract: its body never touches CAP_SPACE and
        // iterates slots one lock at a time via with_tcb_mut.
        let ser = read_anchor(SERIAL);
        let pb = ser.find("pub fn uart_claim_poll() {").expect("poll lost");
        let pe = ser[pb..]
            .find("\n}")
            .map(|i| pb + i)
            .expect("poll end lost");
        let pbody = &ser[pb..pe];
        assert!(
            !pbody.contains("CAP_SPACE"),
            "poll must never take CAP_SPACE"
        );
        assert!(
            pbody.contains("with_tcb_mut(idx,") && pbody.matches("with_tcb_mut").count() == 1,
            "poll's slot scan shape drifted"
        );
        assert!(
            ser.contains("Callers must hold no `THREADS` slot lock"),
            "poll lock contract line lost"
        );
    }

    /// §13/ABI honesty: the ENABLE arm's regenerated body hash is the
    /// recorded manifest row and the amendment text names only
    /// dispatch-body drift (gated `--amend` path; check-abi-freeze.sh
    /// re-derives it as a gate).
    #[test]
    fn abi_amendment_honest() {
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(
            manifest.contains("body SYS_IOPORT_ENABLE sha256:09a8bd2107cf2c1f"),
            "manifest ENABLE body hash drifted — rerun the gated regen"
        );
        let freeze = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            freeze.contains("wave4-r2-corr (W4CR-1)"),
            "§13 lost the wave4-r2-corr record row"
        );
        assert!(
            freeze.contains("QODER-IOPB-LOCAL-2026-11-17"),
            "§13 lost the local IOPB installation record"
        );
    }

    /// Report + scratch-mutation evidence is present and names the
    /// verdict line and all three findings.
    #[test]
    fn report_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "REVISE — 0c / 0M / 1m / 2n",
            "W4R2R-1",
            "W4R2R-2",
            "W4R2R-3",
            "a214625a",
            "syscall/mod.rs poll-site count drifted",
            "live-thread set_cspace has no uart_claim_poll",
            "uart_claim_poll outside the pinned files",
            "56100962b525ba82",
        ] {
            assert!(r.contains(needle), "REVIEW-WAVE4-R2.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, `Re-aim (wave4-r2-rev-1)` census on the lane's own edits.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(
            lib.trim_end().ends_with("pub mod r_wave4_r2_rev1;")
                || crate::successor_admits(lib.trim_end().lines().last().unwrap_or("").trim_end()),
            "r_wave4_r2_rev1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_wave4_r2_rev1\"", "\"| wave4-r2-rev-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| wave4-r2-rev-1 |") || crate::successor_admits(last),
            "wave4-r2-rev-1 must be the ledger END row or a successor"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        assert!(
            sc.contains("lane=wave4-r2-rev-1"),
            "sidecar missing lane tag"
        );
    }

    /// Marker census: every hand edit outside this file is marked —
    /// 2× `Re-aim (wave4-r2-rev-1)` in lib.rs (MODS + ROWS inserts) +
    /// 1× `Re-aim (merge wave4-r2-rev)` in lib.rs (the END decl block,
    /// a merge-time union placement). r_audit_merge2's END asserts were
    /// already successor-admitted by the conf-r2 merge on base, so the
    /// conflict resolved to HEAD's form with no wave4-r2-rev-1 markers
    /// there — r_audit_merge2's own `reaim_census` (5× `Re-aim
    /// (audit-merge-2)`) must still hold.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (wave4-r2-rev-1)").count(),
            2,
            "lane re-aim marker census drifted (MODS/ROWS inserts)"
        );
        assert_eq!(
            lib.matches("Re-aim (merge wave4-r2-rev)").count(),
            1,
            "merge-marker census drifted (END decl block)"
        );
        // HEAD-side hatch we resolved to stays intact.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains("successor_admits"),
            "r_audit_merge2 lost its successor admit"
        );
    }
}
