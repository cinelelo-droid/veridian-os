//! CORRECTIVE leg -- lane `corr-w23-post-userspace` closing all
//! six findings of the hostile review `rev-w23-post-userspace`
//! (verdict REVISE -- 0c/0M/3m/3n, report
//! `docs/reviews/REVIEW-W23-POST-USERSPACE.md`). The
//! `defect_*_w23pu_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). Every closure is
//! doc/record-side: the impl lane doc, the impl sidecar, the
//! impl TRACK-U row, the lib.rs END-decl comment, the .gitignore
//! comment, the second-pass impl doc + pin comment + TRACK-U
//! row. Zero kernel/src/shared/init/tools/vmm_smoke bytes.
//!
//! No corrective carrier re-run is owed: every finding is a
//! documentation/record defect against already-committed
//! artifacts -- the committed canonical logs stay the runtime
//! evidence under the frozen pins. Each fix's behavioral
//! obligation is re-derived host-side below.
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W23PU-REV-1 (m) -- the TRACK-U row, lib.rs END-decl
//!      comment, and .gitignore comment all asserted a re-run
//!      outcome the committed AFTER log contradicts (it records
//!      resets=0 / gen=0 / one crossing print / zero bound
//!      prints / poweroff at exits=17250). All three now name
//!      the committed outcome -- the pre-commit
//!      serial-feed/blk-pacing stall and the close by
//!      decomposition + mechanism pins; the row's "4 tests"
//!      miscount is corrected to 5.
//!  F-W23PU-REV-2 (m) -- the streak's currency is kernel-rip
//!      exits only: the bound's 8192 = 926 boot-1 kernel-rip
//!      tail + 7266 boot-2 bring-up, exact. The "945" figure is
//!      re-anchored to its true window (all exits [last CPL3
//!      exit :120560, banner :125376] = 926 + 18 uncreditable
//!      post-commit decompressor low-rip exits + 1 boundary
//!      CPL3; the Restarting-flush -> banner window measures
//!      846), and the sidecar's impossible `945+7266=8211` sum
//!      is corrected -- the counter prints exactly 8192.
//!  F-W23PU-REV-3 (m) -- W23_SECOND_PASS.md withdraws the
//!      falsified "real userspace" reading: the parked nr=169
//!      frame is boot-1's in-flight sys_reboot residue (the
//!      -ENOSYS entry stamp ax=0xffffffffffffffda, sighted
//!      @exit=20222 pre-commit), boot-2 produced zero CPL3
//!      exits. Appended correction note + the second-pass
//!      TRACK-U row and impl-pin comment carry the adjudicated
//!      truth.
//!  F-W23PU-REV-4 (n) -- the doc's Evidence + residuals and the
//!      sidecar name the ONE committed run (its sha256 pairs the
//!      .cmd.txt iteration record); the uncommitted "17252" run
//!      is gone.
//!  F-W23PU-REV-5 (n) -- the doc names the printed census
//!      fields: task-list head `w16 task pid=1 comm=swapper/0
//!      st=0x102 oncpu=0` over a kernel-thread-only table, every
//!      task `oncpu=0`, `w15 pid1: not found`, dead pid1 ptregs
//!      `cs=0x1f0f ip=0x0 usp=0x0`.
//!  F-W23PU-REV-6 (n) -- the idle-churn line names park-poll
//!      cycles: 1266 boot-2 HLT exits sit inside the census's
//!      park_polls=2030; actual `wake_deliveries=4` for the
//!      whole run.
//!
//! Corr doc `docs/tracku/CORR_W23_POST_USERSPACE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w23-post-userspace.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const BEFORE: &str = "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log";
    const AFTER: &str = "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log";
    const AFTER_CMD: &str = "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.cmd.txt";
    const IMPL_DOC: &str = "docs/tracku/W23_POST_USERSPACE.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w23-post-userspace.cmd.txt";
    const SP_DOC: &str = "docs/tracku/W23_SECOND_PASS.md";
    const SP_PIN: &str = "kernel/tests/r01a-host/src/r_w23_second_pass.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-POST-USERSPACE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W23_POST_USERSPACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w23-post-userspace.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w23_post_userspace.rs";
    const MARK: &str = "corr-w23-post-userspace";

    const KERNEL_HI: u64 = 0xffff_8000_0000_0000;

    /// hex value after `key` (e.g. "reason=0x") on a line.
    fn hex_field(line: &str, key: &str) -> Option<u64> {
        let at = line.find(key)? + key.len();
        let digits: String = line[at..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        u64::from_str_radix(&digits, 16).ok()
    }

    /// The BEFORE carrier's VM-exit census: (line, reason, rip)
    /// plus the anchor lines the claims are stated against.
    struct Census {
        exits: Vec<(usize, u64, u64)>,
        restart_flush: usize,
        commit: usize,
        banner2: usize,
        bound: usize,
        last_precommit_low: usize,
    }

    fn census_before() -> Census {
        let log = read_anchor(BEFORE);
        let mut exits = Vec::new();
        let (mut restart_flush, mut commit, mut banner2, mut bound) = (0, 0, 0, 0);
        for (i, l) in log.lines().enumerate() {
            let ln = i + 1;
            if l.contains("reboot: Restarting system") {
                restart_flush = ln;
            }
            if l.contains("w17r reset commit n=1") {
                commit = ln;
            }
            if commit != 0 && banner2 == 0 && l.contains("Linux version 7.1.13") {
                banner2 = ln;
            }
            if l.contains("w15 post-userspace bound") {
                bound = ln;
            }
            if l.contains("VM-exit reason=") {
                let reason = hex_field(l, "reason=0x").expect("exit reason");
                let rip = hex_field(l, "rip=0x").expect("exit rip");
                exits.push((ln, reason, rip));
            }
        }
        assert!(commit != 0 && banner2 != 0 && bound != 0, "anchors missing");
        let last_precommit_low = exits
            .iter()
            .filter(|(ln, _, rip)| *ln < commit && *rip < KERNEL_HI)
            .map(|(ln, _, _)| *ln)
            .last()
            .expect("no pre-commit low-rip exit");
        Census {
            exits,
            restart_flush,
            commit,
            banner2,
            bound,
            last_precommit_low,
        }
    }

    /// A char-boundary-safe window: the `span` bytes ending at
    /// byte offset `end` (aligned upward to a boundary).
    fn window_before(s: &str, end: usize, span: usize) -> &str {
        let mut start = end.saturating_sub(span);
        while start > 0 && !s.is_char_boundary(start) {
            start += 1;
        }
        &s[start..end]
    }

    /// The impl lane's TRACK-U row (exact-match prefix so the
    /// frozen `-rev` row and this lane's own row never collide).
    fn impl_row(tracker: &str) -> &str {
        tracker
            .lines()
            .find(|l| l.starts_with("| w23-post-userspace |"))
            .expect("no | w23-post-userspace | row")
    }

    /// The second-pass lane's TRACK-U row.
    fn sp_row(tracker: &str) -> &str {
        tracker
            .lines()
            .find(|l| l.starts_with("| w23-second-pass |"))
            .expect("no | w23-second-pass | row")
    }

    // === F-W23PU-REV-1 (m): the three surfaces name the
    // === committed outcome ===

    /// The committed AFTER log is re-read for the outcome it
    /// actually records -- resets=0, gen=0, exactly one `w15
    /// userspace` print (boot-1's @exit=5394), zero bound prints,
    /// and the guest poweroff at exits=17250 -- and the three
    /// committed surfaces (TRACK-U row, lib.rs END-decl comment,
    /// .gitignore comment) are proven to name that outcome: the
    /// pre-commit stall and the close by decomposition +
    /// mechanism pins. The row's "4 tests" miscount is corrected
    /// to the pin file's real count, re-derived by counting
    /// `#[test]` in the impl pin source.
    #[test]
    fn corr_rev1_committed_outcome_named() {
        // Re-derive the committed outcome from the AFTER log.
        let log = read_anchor(AFTER);
        let find = |n: &str| log.matches(n).count();
        assert_eq!(find("[vmm_smoke] w15 userspace: rip="), 1);
        assert!(find("w15 userspace: rip=0x40216f @exit=5394") >= 1);
        assert_eq!(find("w15 post-userspace bound"), 0);
        assert!(find("w19sb done: resets=0 stage=none exits=17250") >= 1);
        assert!(find("w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0 pending=0 script=0/90") >= 1);
        assert!(find("w4 run done: exits=17250") >= 1);
        // The impl pin file's true test count, counted live.
        let impl_pin = read_anchor("kernel/tests/r01a-host/src/r_w23_post_userspace.rs");
        let tests = impl_pin.matches("#[test]").count();
        assert_eq!(tests, 5, "impl pin test count drifted");
        // TRACK-U row: no live-boot-2 claim, correct count, and
        // the committed outcome named.
        let tracker = read_anchor(TRACKER);
        let row = impl_row(&tracker);
        assert!(
            !row.contains("the re-run shows boot-2's own")
                && !row.contains("cap-honest terminal bound"),
            "TRACK-U row still claims a live boot-2 crossing"
        );
        assert!(
            !row.contains("4 tests"),
            "TRACK-U row still miscounts the pin tests"
        );
        assert!(
            row.contains("5 tests"),
            "TRACK-U row does not carry the corrected count"
        );
        for h in ["pre-commit", "stall"] {
            assert!(row.contains(h), "TRACK-U row omits `{h}`");
        }
        assert!(
            row.contains("resets=0") && row.contains("17250"),
            "TRACK-U row does not name the committed outcome"
        );
        // lib.rs END-decl comment (the 2200-byte window the
        // defect pin reads): purged + honest.
        let lib = read_anchor(LIB);
        let decl_at = lib
            .find("pub mod r_w23_post_userspace;")
            .expect("impl END decl");
        let tail = window_before(&lib, decl_at, 2200);
        assert!(
            !tail.contains("reaches its own userspace crossing")
                && !tail.contains("w17r cap's honest shutdown"),
            "lib.rs comment still claims the unreachable outcome"
        );
        assert!(
            tail.contains("never reaches") && tail.contains("pre-commit") && tail.contains("17250"),
            "lib.rs comment does not name the committed outcome"
        );
        // .gitignore comment: purged + honest.
        let gi = read_anchor(GITIGNORE);
        assert!(
            !gi.contains("boot-2's own userspace crossing")
                && !gi.contains("gen=2 commit")
                && !gi.contains("shutdown-at-cap terminal census"),
            ".gitignore comment still claims the unrecorded run"
        );
        let gi_neg = gi.find("!kernel/logs/w23-post-userspace").unwrap_or(0);
        let gi_window = window_before(&gi, gi_neg, 1500);
        assert!(
            gi_window.contains("pre-commit") && gi_window.contains("17250"),
            ".gitignore comment does not name the committed outcome"
        );
    }

    // === F-W23PU-REV-2 (m): the streak's kernel-rip currency
    // === ===

    /// The decomposition is re-derived from the committed BEFORE
    /// log, not paraphrased: kernel-rip exits in (last pre-commit
    /// CPL3 exit :120560, banner :125376] = 926; kernel-rip exits
    /// in (banner, bound :163253] = 7266; 926 + 7266 = 8192
    /// exactly. The "945" belongs to the all-exit window
    /// [120560, 125376] = 926 kernel-rip + 18 post-commit
    /// decompressor low-rip exits (skipped by the kernel_hi gate)
    /// + 1 boundary CPL3 exit; the `reboot: Restarting system`
    /// flush -> banner window :121062 -> :125376 measures 846.
    /// The doc names the kernel-rip currency and the sidecar's
    /// impossible `945+7266=8211` sum is gone.
    #[test]
    fn corr_rev2_streak_currency_rederived() {
        let c = census_before();
        assert_eq!(c.commit, 122532, "commit print moved");
        assert_eq!(c.banner2, 125376, "second banner moved");
        assert_eq!(c.bound, 163253, "bound print moved");
        assert_eq!(c.restart_flush, 121062, "restart flush moved");
        assert_eq!(c.last_precommit_low, 120560, "last CPL3 moved");
        let k = |lo: usize, hi: usize| {
            c.exits
                .iter()
                .filter(|(ln, _, rip)| *ln > lo && *ln <= hi && *rip >= KERNEL_HI)
                .count()
        };
        let all = |lo: usize, hi: usize| {
            c.exits
                .iter()
                .filter(|(ln, _, _)| *ln > lo && *ln <= hi)
                .count()
        };
        // The streak's currency, exact.
        assert_eq!(k(c.last_precommit_low, c.banner2), 926, "tail");
        assert_eq!(k(c.banner2, c.bound), 7266, "boot-2");
        assert_eq!(
            k(c.last_precommit_low, c.banner2) + k(c.banner2, c.bound),
            8192
        );
        // The true windows the mislabeled figure came from.
        assert_eq!(
            all(c.last_precommit_low - 1, c.banner2),
            945,
            "all-exit window [last CPL3, banner]"
        );
        assert_eq!(all(c.restart_flush, c.banner2), 846, "flush->banner window");
        let post_commit_low = c
            .exits
            .iter()
            .filter(|(ln, _, rip)| *ln > c.commit && *ln < c.banner2 && *rip < KERNEL_HI)
            .count();
        assert_eq!(post_commit_low, 18, "decompressor exits");
        // The corrected surfaces.
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains(
                "the log lines between the `reboot: \
             Restarting system` flush and the second banner"
            ),
            "doc keeps the mislabeled anchor"
        );
        assert!(
            doc.contains("926") && doc.contains("kernel-rip"),
            "doc does not name the kernel-rip currency"
        );
        assert!(
            doc.contains("846") && doc.contains("945"),
            "doc does not re-anchor the window figures"
        );
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            !sc.contains("945+7266=8211") && !sc.contains("fired at 945"),
            "sidecar keeps the impossible sum"
        );
        assert!(
            sc.contains("926+7266=8192"),
            "sidecar does not carry the corrected arithmetic"
        );
    }

    // === F-W23PU-REV-3 (m): the second-pass ledger carries the
    // === adjudicated truth ===

    /// The falsified "real userspace" claim is re-deriven against
    /// the committed BEFORE carrier first (one crossing print,
    /// all nine `w18 new nr=` sightings pre-commit, stage=console,
    /// the nr=169 in-flight -ENOSYS residue, zero post-banner
    /// low-rip exits), then the corrected surfaces are asserted:
    /// W23_SECOND_PASS.md carries the appended correction note
    /// naming the nr=169 frame boot-1's in-flight residue, the
    /// second-pass TRACK-U row no longer asserts the live
    /// userspace outcome, and the impl pin comment names the
    /// residue.
    #[test]
    fn corr_rev3_second_pass_ledger_corrected() {
        // The adjudicated truth, re-derived.
        let log = read_anchor(BEFORE);
        let find = |n: &str| log.matches(n).count();
        assert_eq!(find("[vmm_smoke] w15 userspace: rip="), 1);
        let sightings: Vec<u64> = log
            .lines()
            .filter(|l| l.contains("w18 new nr="))
            .map(|l| {
                let at = l.find("@exit=").expect("sighting tag") + 6;
                l[at..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .expect("sighting number")
            })
            .collect();
        assert_eq!(sightings.len(), 9);
        assert!(sightings.iter().all(|e| *e <= 20222));
        assert!(find("w19sb done: resets=1 stage=console") >= 1);
        assert!(find("ax=0xffffffffffffffda") >= 1);
        assert!(find("w18 nr=169 seen=1 done=0 err=0") >= 1);
        let c = census_before();
        let post_banner_low = c
            .exits
            .iter()
            .filter(|(ln, _, rip)| *ln > c.banner2 && *rip < KERNEL_HI)
            .count();
        assert_eq!(post_banner_low, 0, "boot-2 low-rip exit exists");
        // The corrected doc: falsified phrases gone, the
        // correction note names the residue + the adjudication.
        let sp = read_anchor(SP_DOC);
        assert!(
            !sp.contains("reached real userspace")
                && !sp.contains("device drains -> real userspace")
                && !sp.contains("re-executed `reboot -f`"),
            "second-pass doc still asserts the falsified outcome"
        );
        for h in ["in-flight", "residue", "never crossed"] {
            assert!(sp.contains(h), "second-pass doc omits `{h}`");
        }
        assert!(
            sp.contains("Correction (corr-w23-post-userspace") && sp.contains("F-W23PU-REV-3"),
            "the appended correction note is absent"
        );
        // The second-pass TRACK-U row carries the adjudicated
        // truth too.
        let tracker = read_anchor(TRACKER);
        let sprow = sp_row(&tracker);
        assert!(
            !sprow.contains("real userspace"),
            "second-pass row still claims real userspace"
        );
        assert!(
            sprow.contains("in-flight") || sprow.contains("residue"),
            "second-pass row does not name the residue"
        );
        // The impl pin comment names the residue.
        let pin = read_anchor(SP_PIN);
        assert!(
            !pin.contains("runs\n        // to real userspace")
                && !pin.contains("runs to real userspace"),
            "impl pin comment still asserts real userspace"
        );
        assert!(
            pin.contains("F-W23PU-REV-3") && pin.contains("residue"),
            "impl pin comment does not name the correction"
        );
    }

    // === F-W23PU-REV-4 (n): one committed run, named ===

    /// Exactly one AFTER run is committed: the log's sha256 is
    /// recomputed live and paired to the `.cmd.txt` iteration
    /// record, and the doc + sidecar name the committed run
    /// alone -- no "two runs" claim, no phantom exits=17252.
    #[test]
    fn corr_rev4_one_run_committed() {
        let cmd = read_anchor(AFTER_CMD);
        let recorded = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .and_then(|l| l.strip_prefix("iter1_log_sha256="))
            .expect("iter1 sha256 record");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(AFTER))
            .output()
            .expect("sha256sum runs");
        let got = String::from_utf8_lossy(&out.stdout);
        assert!(
            got.starts_with(recorded),
            "committed AFTER log sha256 does not pair its record"
        );
        let doc = read_anchor(IMPL_DOC);
        let sc = read_anchor(IMPL_SIDECAR);
        for (name, s) in [("doc", doc.as_str()), ("sidecar", sc.as_str())] {
            assert!(
                !s.contains("two runs") && !s.contains("17252"),
                "{name} still claims a second uncommitted run"
            );
        }
        assert!(
            doc.contains("one committed run"),
            "doc does not name the single committed run"
        );
        assert!(
            sc.contains("one committed run"),
            "sidecar does not name the single committed run"
        );
    }

    // === F-W23PU-REV-5 (n): the census's printed fields ===

    /// The bound census is re-read from the committed BEFORE
    /// log: the task table is kernel-thread-only with head
    /// `w16 task pid=1 comm=swapper/0 st=0x102 oncpu=0`, EVERY
    /// `w16 task` row reads `oncpu=0` (no running-task marker
    /// exists in the dump), `w15 pid1: not found in task list`,
    /// and pid1's ptregs are dead (`cs=0x1f0f ip=0x0 usp=0x0`).
    /// The doc names the printed fields.
    #[test]
    fn corr_rev5_census_prints_named() {
        let log = read_anchor(BEFORE);
        assert!(log.contains("w16 task pid=1 comm=0x2f726570706177730x30 st=0x102 oncpu=0"));
        let rows: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w16 task pid="))
            .collect();
        assert!(rows.len() > 10, "task census too thin");
        assert!(
            rows.iter().all(|l| l.contains("oncpu=0")),
            "a task row claims oncpu != 0 -- a running-task marker"
        );
        assert!(log.contains("w15 pid1: not found in task list"));
        assert!(log.contains("w16 pid1 ptregs cs=0x1f0f ip=0x0 usp=0x0"));
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("running task `comm=swapper`")
                && !doc.contains("running task comm=swapper"),
            "doc still labels an oncpu=0 row as the running task"
        );
        assert!(
            doc.contains("task-list head")
                && doc.contains("oncpu=0")
                && doc.contains("comm=swapper/0"),
            "doc does not name the printed census fields"
        );
    }

    // === F-W23PU-REV-6 (n): park-poll cycles, not deliveries ===

    /// The `w15 done` census is re-read verbatim:
    /// halt_entries=1995, wake_deliveries=4, resumed_exits=1995,
    /// park_polls=2030 -- the run's actual deliveries are 4, and
    /// the 1266 figure is the boot-2 HLT-exit count (re-derived
    /// from the exit stream), i.e. park-poll cycles, not
    /// deliveries. The doc names them so.
    #[test]
    fn corr_rev6_park_poll_cycles_named() {
        let log = read_anchor(BEFORE);
        assert!(
            log.contains(
                "w15 done: halt_entries=1995 wake_deliveries=4 \
                 resumed_exits=1995 park_polls=2030"
            ),
            "the committed census drifted"
        );
        let c = census_before();
        let hlt = c
            .exits
            .iter()
            .filter(|(ln, r, _)| *ln > c.banner2 && *ln <= c.bound && *r == 0x0c)
            .count();
        assert_eq!(hlt, 1266, "boot-2 HLT count drifted");
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("1266 deliveries"),
            "doc still calls the HLT exits deliveries"
        );
        assert!(
            doc.contains("park-poll") && doc.contains("wake_deliveries=4"),
            "doc does not name park-poll cycles / wake_deliveries=4"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w23pu_rev*` pin is present verbatim in the
    /// frozen review file, all six finding ids are named in the
    /// review doc, and the corrective addendum closes exactly the
    /// six findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w23pu_rev1_rerun_outcome_claims",
            "defect_m_w23pu_rev2_streak_arithmetic",
            "defect_m_w23pu_rev3_second_pass_ledger",
            "defect_n_w23pu_rev4_second_run_uncommitted",
            "defect_n_w23pu_rev5_running_task_label",
            "defect_n_w23pu_rev6_delivery_count",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W23PU-REV-{n}")),
                "finding F-W23PU-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "addendum must close exactly the six findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, the review doc, and the corrected impl surfaces;
    /// the ledger's own corrected rows stay ASCII. No .gitignore
    /// negation this lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w23-post-userspace |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w23-post-userspace |"));
        for row in [impl_row(&ledger), sp_row(&ledger)] {
            assert!(row.is_ascii(), "a corrected ledger row is non-ASCII");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w23_post_userspace;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w23_post_userspace;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w23_post_userspace\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w23-post-userspace |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W23PU-REV-{n}")),
                "corr doc missing F-W23PU-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            IMPL_DOC,
            IMPL_SIDECAR,
            SP_DOC,
            SP_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        // .gitignore carries pre-existing non-ASCII bytes
        // outside this lane's block; scope the check to the
        // authored comment + negation around the
        // w23-post-userspace entry.
        let gi = read_anchor(GITIGNORE);
        let neg = gi
            .lines()
            .position(|l| l.contains("w23-post-userspace/"))
            .expect("the lane's .gitignore negation");
        let lo = neg.saturating_sub(8);
        assert!(
            gi.lines().skip(lo).take(9).collect::<String>().is_ascii(),
            "non-ASCII in the authored .gitignore block"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
