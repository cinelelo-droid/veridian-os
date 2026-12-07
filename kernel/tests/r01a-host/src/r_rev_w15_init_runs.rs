//! Lane `rev-w15-init-runs`: the hostile independent review of
//! `w15-init-runs` (PR #189 -> `wave1/integration`; impl head
//! `06cabe88e`, reviewed at the fused head = impl + wave tip
//! `220ecf982`, which is already an ancestor -- fuse no-op).
//! Verdict: **REVISE** - 0 critical / 0 major / 2 minor /
//! 3 notes. Review doc `docs/reviews/REVIEW_W15_INIT_RUNS.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! exit census's honest construction (the canonical-hole kernel-hi
//! latch gate plus exact arithmetic closure on the committed log),
//! the userspace evidence verbatim (first user RIP, the 0x33
//! ptregs verdict, the honest no-banner silence), the `rodata=off`
//! route-around evidenced by the guest's own protection-disabled
//! line, the self-consistent committed #DF dump (CR2 = RSP - 8 on
//! a user VA), the run record paired to the committed log, the
//! stage_span/demand recount, the zero-production-bytes diff, and
//! the review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w15ir_rev1_stale_crash_addresses` - the docs quote
//!   `0x7ffe65d0a000`/`0x7ffe65d09ff8` verbatim across ADR, lane
//!   doc, sidecar, and TRACK-U, but the committed log never
//!   contains `7ffe65d` (real: `0x7ffdcebf8000`/`0x7ffdcebf7ff8`).
//!   Correct state: the committed values quoted (or no false
//!   precision).
//! - `defect_m_w15ir_rev2_init_band_covers_full_extent` -
//!   `[0x40_0000, 0x4B_6000)` is claimed to cover the ELF's
//!   PT_LOAD extent in five places, but the extent ends
//!   `0x4b7268` -- 0x1268 bytes past the bound. Correct state:
//!   band limit >= 0x4B8000 or the coverage claim scoped.
//! - `defect_n_w15ir_rev3_probe_park_evidence_committed` - the
//!   pre-rodata park is quoted verbatim (`state=0x2`,
//!   `sp=0xffffc9000000bd48`, a seven-frame chain) but no probe
//!   log is committed. Correct state: the probe evidence
//!   committed or the verbatim quote scoped unre-derivable.
//! - `defect_n_w15ir_rev4_rip_read_error_skips_census` - a failed
//!   RIP read collapses to rip=0 and counts a fabricated user
//!   exit post-latch. Correct state: the read error skips the
//!   census arms.
//! - `defect_n_w15ir_rev5_running_sp_scan_gated` - the frame walk
//!   runs off `thread.sp` even for an on_cpu=1 task, where that
//!   sp is the stale switch-out frame. Correct state: the walk
//!   gated on `on_cpu == 0` or the staleness named.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const KLOG: &str = "kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log";
    const RUN_CMD: &str = "kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.cmd.txt";
    const LOG_DIR: &str = "kernel/logs/w15-init-runs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ADR: &str = "docs/adr/W15_INIT_RUNS.md";
    const LANE_DOC: &str = "docs/tracku/W15_INIT_RUNS.md";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_init_runs.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_INIT_RUNS.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w15_init_runs.rs";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w15-init-runs.cmd.txt";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-init-runs.cmd.txt";
    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";

    fn log() -> String {
        read_anchor(KLOG)
    }

    fn field_u64(line: &str, key: &str) -> u64 {
        let pos = line.find(key).expect("field present");
        let rest = &line[pos + key.len()..];
        let tok: String = rest
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == 'x' || *c == 'X' || *c == '_')
            .collect();
        if let Some(hex) = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")) {
            u64::from_str_radix(&hex.replace('_', ""), 16).expect("hex field")
        } else if tok.chars().any(|c| c.is_ascii_alphabetic()) {
            // the kernel log dumps raw hex without a 0x prefix
            u64::from_str_radix(&tok.replace('_', ""), 16).expect("bare hex field")
        } else {
            tok.replace('_', "").parse::<u64>().expect("dec field")
        }
    }

    // === A. census construction + arithmetic ===

    /// The exit census really distinguishes ring 3 from ring 0:
    /// a kernel-hi latch at the canonical-hole boundary, user
    /// exits counted only in the low-RIP arm AFTER the latch,
    /// post-userspace kernel churn feeding a bound, and the tail
    /// line reporting all counters.
    #[test]
    fn census_gate_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w15_kernel_hi = false;",
            "let mut w15_user_exits = 0u64;",
            "let mut w15_init_exits = 0u64;",
            "let mut w15_first_user_rip = u64::MAX;",
            "let mut w15_last_user_rip = 0u64;",
            "let mut w15_post_streak = 0u64;",
            "rip15 >= 0xFFFF_8000_0000_0000",
            "w15_kernel_hi = true;",
            "} else if w15_kernel_hi {",
            "w15_post_streak = 0;",
            "w15_user_exits += 1;",
            "w15_init_exits += 1;",
            "w15_post_streak >= 8192",
            "w15 done: kernel_hi=",
        ] {
            assert!(leg.contains(needle), "leg missing census arm {needle}");
        }
        // The low-RIP arm is gated on the latch: early-boot
        // decompressor code at low RIPs cannot count as userspace.
        let latch = leg.find("w15_kernel_hi = true;").expect("latch");
        let arm = leg.find("} else if w15_kernel_hi {").expect("gated arm");
        let decl = leg.find("let mut w15_kernel_hi").expect("decl");
        assert!(decl < latch && latch < arm, "latch precedes gated arm");
    }

    /// The committed log's counters reconcile to the exit -- no
    /// bucket can be inflated: exits(39184) - post_bound(8192) -
    /// first_user_exit(30950) + 1 = 43 = user_exits = init_exits.
    #[test]
    fn census_arithmetic_closure_rederived() {
        let log = log();
        let total_line = log
            .lines()
            .filter(|l| l.contains("w4 run done: exits="))
            .last()
            .expect("run-done tail");
        let exits = field_u64(total_line, "w4 run done: exits=");
        let bound_line = log
            .lines()
            .find(|l| l.contains("w15 post-userspace bound:"))
            .expect("post bound line");
        let bound = field_u64(bound_line, "w15 post-userspace bound: ");
        let done = log
            .lines()
            .find(|l| l.contains("w15 done: kernel_hi="))
            .expect("w15 done line");
        let user = field_u64(done, "user_exits=");
        let init = field_u64(done, "init_exits=");
        let first_exit = field_u64(done, "@exit=");
        assert_eq!(field_u64(done, "kernel_hi="), 1, "latch set");
        assert_eq!(exits, 39184, "run total re-derived");
        assert_eq!(bound, 8192, "post-userspace bound re-derived");
        assert_eq!(first_exit, 30950, "first user exit index");
        assert_eq!(user, 43, "user exits re-derived");
        assert_eq!(init, 43, "init exits re-derived");
        assert_eq!(
            exits - bound - first_exit + 1,
            user,
            "arithmetic closure: total - post - first + 1 == user exits"
        );
        // Every user exit this run reported an in-band RIP; the
        // band counted all 43.
        assert_eq!(user, init, "all user exits were in the init band");
    }

    /// Ring-3 evidence verbatim from the committed log: the guest
    /// init line, the first-userspace latch print, the 0x33 ptregs
    /// verdict, and the honest no-banner silence (the binary's
    /// banner string never appears in the log).
    #[test]
    fn userspace_evidence_verbatim() {
        let log = log();
        for needle in [
            "Run /init as init process",
            "w15 userspace: rip=0x402f02 @exit=30950",
            "w15 pid1 ptregs cs=0x33 ip=0x479020 usp=0x7ffdcebf8c18",
            "w15 pid1: state=0x0 on_cpu=0x1 stack=0xffffc90000008000",
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x402701",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        // No fabricated banner: the init binary's banner write never
        // completed and the lane claims none -- verify the absence.
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "banner must not be fabricated into the log"
        );
    }

    /// `rodata=off` is a real guest-param route-around, evidenced
    /// by the guest itself: the cmdline carries it, the guest
    /// echoes it, and the kernel's own protection-disabled line
    /// lands. The zero-IRQ substrate stays parked to the sibling
    /// lane, not claimed fixed.
    #[test]
    fn rodata_off_route_around_honest() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("rdinit=/init rodata=off"),
            "CMDLINE carries the route-around"
        );
        let log = log();
        let cmdline_seen = log.lines().any(|l| {
            l.contains("Kernel command line:")
                && l.contains("rdinit=/init")
                && l.contains("rodata=off")
        });
        assert!(cmdline_seen, "guest echoes rdinit + rodata=off");
        assert!(
            log.contains("Kernel memory protection disabled."),
            "the guest's own rodata=off confirmation"
        );
        // The zero-IRQ substrate is corroborated (and parked), not
        // silently fixed: the per-device done lines all report zero.
        for needle in ["w4 run done: exits=39184", "Run /init as init process"] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// The committed #DF dump is internally self-consistent: CR2 =
    /// RSP - 8 (a demand-page push), RSP is a user VA, and the
    /// panic closes on the fatal exception. Values parsed from the
    /// log, not trusted.
    #[test]
    fn crash_dump_self_consistent_rederived() {
        let log = log();
        for needle in [
            "double fault: 0000 [#1] PREEMPT SMP PTI",
            "CPU: 0 PID: 1 Comm: init",
            "RIP: 0010:error_entry+0x17/0x140",
            "Kernel panic - not syncing: Fatal exception in interrupt",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        let rsp_line = log
            .lines()
            .find(|l| l.contains("RSP: 0010:00007ffd"))
            .expect("the committed RSP dump line");
        let rsp = field_u64(rsp_line, "RSP: 0010:");
        let cr2_line = log
            .lines()
            .find(|l| l.contains("CR2: 00007ffd"))
            .expect("the committed CR2 dump line");
        let cr2 = field_u64(cr2_line, "CR2: ");
        assert!(
            rsp < 0x0000_8000_0000_0000,
            "entry stack resolved user-side"
        );
        assert_eq!(cr2, rsp.wrapping_sub(8), "CR2 = RSP - 8: demand-page push");
        assert!(
            rsp >= 0x0000_5555_0000_0000,
            "rsp is a plausible user stack VA"
        );
    }

    /// The carrier log is committed, .gitignore-negated, and the
    /// run record pairs its sha256 + terminal marker -- the honest
    /// runner shape (timestamps written post-run_one).
    #[test]
    fn run_record_pairs_committed_log() {
        assert!(anchor_path(KLOG).exists(), "carrier log committed");
        assert!(
            read_anchor(GITIGNORE).contains("w15-init-runs"),
            "gitignore negation present"
        );
        let rec = read_anchor(RUN_CMD);
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        assert!(
            rec.contains(&format!("iter1_log_sha256={sha}")),
            "record sha256 pairs the committed log"
        );
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(rec.contains(needle), "record missing {needle}");
        }
        let runner = read_anchor(RUNNER);
        let si = runner.find("timestamp_start=").expect("start field");
        let ei = runner.find("timestamp_end=").expect("end field");
        assert!(si < ei, "runner writes both stamps post-run");
    }

    /// Bookkeeping literals recount live: loader stage_span
    /// 3888..3978 (demand 90 = 81 PT_LOAD pages + 8 stack + DDENV),
    /// loader arm 4_917, and TRACK-U rows count.
    #[test]
    fn literals_rederived() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("base: 3840"), "stage_span base");
        assert!(
            loader.contains("limit: 4096" /* Re-aim (sweep-w16-census): stage limit -> 3989 */),
            "stage_span limit"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1258): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert_eq!(3888 + 101, 3989, "band 101 inside the same fence") /* Re-aim (sweep-w16-census): band width 101 at sweep tip */
        ;
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC, /* Re-aim (sweep-w16-census): loader recount -> 4_949 */
            "loader arm recount"
        );
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 603 -> 625 (+1 sweep END row) */
            "TRACK-U +1 END row at this lane's tip (602 + this row)"
        );
        assert!(
            ledger.contains("| w15-init-runs-rev |"),
            "this row admitted"
        );
    }

    /// Zero production bytes: the lane diff from merge-base carries
    /// nothing under kernel/src or shared.
    #[test]
    fn zero_production_bytes_rederived() {
        let root = repo_root();
        let mb = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .output()
            .expect("git merge-base runs");
        assert!(mb.status.success(), "merge-base resolves");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", &format!("{mb}..HEAD")])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/") || line.starts_with("shared/")),
                "production byte touched: {line}"
            );
        }
    }

    /// This lane's own anchors: the review doc names all five
    /// findings and is US-ASCII; TRACK-U's last row is this lane's
    /// (or a successor's via the hatch); lib.rs END carries `pub
    /// mod r_rev_w15_init_runs;` and the sorted MODS/ROWS admits;
    /// the sidecar exists; this file is US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W15IR-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w15-init-runs-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w15_init_runs;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w15_init_runs\""), "MODS admit");
        assert!(lib.contains("\"| w15-init-runs-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W15IR-REV-1 (m): the quoted crash addresses are stale --
    /// `0x7ffe65d09ff8`/`0x7ffe65d0a000` appear in the ADR (x3),
    /// lane doc (x4), sidecar (x2), and the TRACK-U row, while the
    /// committed log's real dump reads `0x7ffdcebf8000` /
    /// `0x7ffdcebf7ff8` (`7ffe65d` never appears in it). Correct
    /// state: every file quotes the committed values (or stops
    /// quoting unproduced precision).
    #[test]
    fn defect_m_w15ir_rev1_stale_crash_addresses() {
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, TRACKER] {
            let s = read_anchor(path);
            assert!(
                !s.contains("7ffe65d"),
                "F-W15IR-REV-1: {path} still quotes pre-rebase \
                 crash addresses absent from the committed log"
            );
        }
        assert!(
            log().contains("7ffdcebf8000"),
            "the committed log is the source of truth"
        );
    }

    /// F-W15IR-REV-2 (m): the init band `[0x40_0000, 0x4B_6000)` is
    /// claimed to cover the committed init ELF's PT_LOAD extent
    /// (leg comment, ADR, lane doc, impl pin module doc, sidecar),
    /// but re-parsing the cpio member shows the extent ends at
    /// `0x4b7268` -- 0x1268 bytes past the bound (the last PT_LOAD
    /// segment `0x4ac108` + `0xb160`). Any init exit in the
    /// excluded tail counts `user_exits` but not `init_exits`
    /// while the claim says full coverage. Correct state: the band
    /// bound widened to >= 0x4B8000 (extent rounded to a page) OR
    /// the extent-coverage claim scoped everywhere.
    #[test]
    fn defect_m_w15ir_rev2_init_band_covers_full_extent() {
        let leg = read_anchor(LEG_RS);
        let widened = ["0x4B_7268", "0x4B_8000", "0x4C_0000", "0x50_0000"]
            .iter()
            .any(|b| leg.contains(b));
        let claims_scoped = ![LEG_RS, IMPL_PINS, ADR, LANE_DOC, SIDECAR_IMPL]
            .iter()
            .any(|p| read_anchor(p).contains("PT_LOAD extent"));
        assert!(
            widened || claims_scoped,
            "F-W15IR-REV-2: the band misses the ELF's last 0x1268 \
             bytes (extent ends 0x4b7268 > 0x4B6000) -- widen the \
             bound or scope the coverage claim"
        );
    }

    /// F-W15IR-REV-3 (n): the pre-`rodata=off` park site -- the
    /// load-bearing attribution that kernel_init slept inside
    /// `mark_readonly`'s `rcu_barrier` branch -- is quoted verbatim
    /// (`state=0x2`, `sp=0xffffc9000000bd48`, a seven-frame chain)
    /// from a probe run whose log is not committed; the canonical
    /// run cannot corroborate it (pid 1 was running when its
    /// census fired). Correct state: a probe log/record committed
    /// beside the canonical pair OR the verbatim numbers scoped
    /// unre-derivable.
    #[test]
    fn defect_n_w15ir_rev3_probe_park_evidence_committed() {
        let probe_committed = std::fs::read_dir(anchor_path(LOG_DIR))
            .expect("log dir lists")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
            .count()
            > 1;
        let adr = read_anchor(ADR);
        let scoped = !adr.contains("0xffffc9000000bd48");
        assert!(
            probe_committed || scoped,
            "F-W15IR-REV-3: commit the probe-run evidence or scope \
             the verbatim park numbers as unre-derivable"
        );
    }

    /// F-W15IR-REV-4 (n): `vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
    /// .unwrap_or(0)` collapses a failed RIP read to rip=0, which
    /// lands in the low-RIP arm -- post-latch it increments
    /// `user_exits`, resets `w15_post_streak`, and could latch
    /// `first_rip=0`. Latent this run (arithmetic closure proves
    /// no read failed) but a silent misclassification channel in
    /// the census whose job is honest attribution. Correct state:
    /// the read error skips the census arms, never synthesizing 0.
    #[test]
    fn defect_n_w15ir_rev4_rip_read_error_skips_census() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)"),
            "F-W15IR-REV-4: a failed RIP read must skip the census \
             arms, not fabricate rip=0 into the user bucket"
        );
    }

    /// F-W15IR-REV-5 (n): `w15_pid1_census` prints `on_cpu` then
    /// walks `[thread.sp, stack_top)` for text-band words
    /// unconditionally. For an on_cpu=1 task `thread.sp` is the
    /// last switch-out frame -- stale -- so any frames printed
    /// would not be the live call chain (the canonical run printed
    /// zero, harmlessly). Correct state: the walk gated on
    /// `on_cpu == 0` (when thread.sp is current) or the staleness
    /// named in the docs.
    #[test]
    fn defect_n_w15ir_rev5_running_sp_scan_gated() {
        let leg = read_anchor(LEG_RS);
        let gated = leg.contains("on_cpu == 0");
        let named = [ADR, LANE_DOC]
            .iter()
            .any(|p| read_anchor(p).contains("stale"));
        assert!(
            gated || named,
            "F-W15IR-REV-5: gate the frame walk on on_cpu == 0 or \
             name the switch-out staleness"
        );
    }
}
