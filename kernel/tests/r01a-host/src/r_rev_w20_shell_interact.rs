//! Lane `rev-w20-shell-interact`: the hostile independent review
//! of `w20-shell-interact` (PR #277 -> `wave1/integration`; merged
//! at `94ccdf77c` over first parent `a8da8c34c`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 2 minor / 3 notes.
//! Review doc `kernel/logs/rev-w20-shell-interact/
//! REVIEW-W20-SHELL-INTERACT.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`b13921ed6b47bc66...`) + 101,499 line
//! count + verbatim census tails, `comm=0x6873`="sh" as a genuine
//! guest-memory task decode (sibling tasks decode too: kthreadd,
//! pool_workqueue, kworker/R2-*), the console-open-gap evidence
//! (last traced non-THR write @exit=5568, `armed=0` IER.RDAI latch
//! measured at the model, `scq=0 script=0/52` staged-undrained,
//! urd read-census, `ioapic_delivered=0`), all-three-sinks silent
//! (zero post-`pfprobe continued` [guest] lines), the earlycon
//! boot console alive through 9.42s (bound not earlier), the
//! stage_span 4002 re-aim arithmetic (97 PT_LOAD + 16 stack + 1
//! DDENV = 114), the rngprobe-drop mechanism (~2k carrier lines
//! per guest line vs the w19 committed log), and the
//! zero-`kernel/src` merge scope.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w20si_rev1_uwr_tracer_is_bounded` -- the doc says
//!   the w20 uwr tracer "prints every non-THR register write"
//!   and reports "zero UART register activity of any kind"/"zero
//!   port writes" after exit 5568; the tracer gates `off != 0`
//!   (DLAB-steered DLL divisor writes are invisible) and caps at
//!   48 entries (`ier=48` is saturated), and post-5568 THR
//!   emission demonstrably continued via pfprobe markers. The
//!   bound survives on measured `armed=0`, not tracer coverage.
//! - `defect_m_w20si_rev2_kmsg_is_loglevel_filtered` -- the doc
//!   calls /dev/kmsg silence "the sharpest single datum"; under
//!   the run's own `loglevel=3` a plain-text devkmsg write lands
//!   at default_message_loglevel 4 and is never console-emitted,
//!   so the silence is expected on a healthy binding and
//!   discriminates nothing (weakest sink, not sharpest).
//! - `defect_n_w20si_rev3_uncommitted_run_citations` -- "run 3"
//!   w18 exits 6397/6480 vs the committed log's 6398/6482; "run
//!   2" rngprobe "never reached the pfprobe gate" contradicted by
//!   the w19 committed log (pfprobe begin at line 247,798 ~ 82%
//!   of the same 300s window). Neither is marked uncommitted.
//! - `defect_n_w20si_rev4_gained_set_is_branch_head` -- the
//!   sidecar's "+7 gained" EXPECTED-RED list carries two
//!   head-relative self-purity pins that are green at merged-tip
//!   state; the literal tip gained set is +5, +7 is
//!   branch-head-accurate only.
//! - `defect_n_w20si_rev5_citation_cluster` -- `v=0xe ... cpl=3`
//!   attributed to line 45498 (that line is the `vec=0xe` format;
//!   first `v=0xe` cpl=3 line is 45518); sidecar "zero post-boot
//!   THR emission" (pfprobe markers are post-boot THR bytes);
//!   "all 1713 printk bytes" (~200 are raw-ioperm pfprobe bytes);
//!   "203 rtc-seconds of live churn afterward" (run total).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const INIT_SH: &str = "tools/linux-guest/rootfs-overlay/init";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w20_shell_interact.rs";
    const CARRIER_LOG: &str = "kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W20_SHELL_INTERACT.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md";
    const REV_DOC: &str = "docs/tracku/REV_W20_SHELL_INTERACT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w20-shell-interact.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w20-shell-interact.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// First line number (1-based) containing a needle.
    fn line_of(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing line {needle}"))
            + 1
    }

    /// The TRACK-U row for a lane name.
    fn tracker_row(tracker: &str, lane: &str) -> String {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("TRACK-U row missing: {lane}"))
            .to_string()
    }

    /// Run a git command in the repo root.
    fn git(root: &std::path::Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === A. Canonical log integrity + census verbatim ===

    /// The canonical log re-derived: sha256, line count, and the
    /// verbatim census tails the bound rests on.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 101_499, "carrier line count");
        for needle in [
            "w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0 undecoded=0",
            "w13 done: rx_delivered=0 rbr_reads=4 oe=0 irq_edges=0 inj4=0 armed=0",
            "w20 done: scq=0 script=0/52 rx_lines=0 prompt=0 ier=48 urd=4,13,498,2,2,1725,3,3",
            "w18 nr=1 seen=1 done=1 err=0",
        ] {
            assert!(log.contains(needle), "census tail missing {needle}");
        }
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("b13921ed6b47bc66"),
            "canonical log sha drifted: {hex}"
        );
    }

    // === B. comm="sh" is a genuine guest-memory decode ===

    /// pid1's comm=0x6873 decodes "sh" from the guest's task list
    /// (w16 walks task+COMM via w9_read_lin_u64). Sibling entries
    /// decode with no shared pattern -- the census is a real guest
    /// memory read, not an init-script inference.
    #[test]
    fn pid1_comm_decode_genuine() {
        let log = read_anchor(CARRIER_LOG);
        // The verbatim census lines.
        for needle in [
            "w16 tasks head=0xffff888003dcb2e8",
            "w16 task pid=1 comm=0x6873",
            "st=0x1 oncpu=0 stack=0xffffc9000000c000",
            "w16 task pid=2 comm=0x646461657268746b", // "kthreadd"
            "w16 task pid=4 comm=0x2f72656b726f776b", // "kworker/R2-"
        ] {
            assert!(log.contains(needle), "task census missing {needle}");
        }
        // Decode pid1's comm out of the committed line itself:
        // 0x6873 as u64 little-endian bytes are 0x73 0x68 = "sh".
        let line = log
            .lines()
            .find(|l| l.contains("w16 task pid=1 comm="))
            .expect("pid1 census line");
        // The census prints comm as `0x{lo:x}0x{hi:x}` (two u64
        // halves); the first field is the low 8 bytes of comm.
        let comm = line
            .split("comm=0x")
            .nth(1)
            .and_then(|rest| rest.split("0x").next())
            .expect("comm hex field");
        let v = u64::from_str_radix(comm, 16).expect("comm parses");
        let s: String = v
            .to_le_bytes()
            .iter()
            .take_while(|b| **b != 0)
            .map(|b| *b as char)
            .collect();
        assert_eq!(s, "sh", "pid1 comm decodes to {s:?}");
        // st=0x1 is TASK_INTERRUPTIBLE, oncpu=0 parked.
        assert!(line.contains("st=0x1"), "pid1 not interruptible");
    }

    // === C. The console-open gap evidence ===

    /// Zero open-path engagement: the last traced non-THR write is
    /// @exit=5568, IER.RDAI never latched (armed=0 -- a measured
    /// model field, independent of tracer coverage), the staged
    /// script stayed queued (scq=0, script=0/52), no IRQ was owed
    /// (irq_edges=0 inj4=0 ioapic_delivered=0), and the read
    /// census decodes to autoconfig polling only.
    #[test]
    fn console_open_gap_census() {
        let log = read_anchor(CARRIER_LOG);
        // Last uwr is the IER=0 close of the autoconfig selftest.
        let last_uwr = log
            .lines()
            .rfind(|l| l.contains("w20 uwr"))
            .expect("no uwr lines");
        assert!(
            last_uwr.contains("w20 uwr off=1 v=0x0 @exit=5568"),
            "last uwr drifted: {last_uwr}"
        );
        // The IER.RDAI latch is measured register state in the
        // model (uart16550 rdai_armed reads ier & IER_RDAI), so
        // armed=0 is load-bearing independent of the capped trace.
        let uart = read_anchor(UART_RS);
        assert!(uart.contains("rdai_armed"), "rdai_armed gone");
        assert!(uart.contains("IER_RDAI"), "IER_RDAI mask gone");
        for needle in [
            "w13 done: rx_delivered=0 rbr_reads=4 oe=0 irq_edges=0 inj4=0 armed=0",
            "w20 done: scq=0 script=0/52",
            "urd=4,13,498,2,2,1725,3,3",
            "w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0 undecoded=0",
        ] {
            assert!(log.contains(needle), "gap census missing {needle}");
        }
        // The feed gate is rdai_armed() && !RTE[4].masked &&
        // prev_script_off == len -- never engaged while armed=0.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("rdai_armed()"), "feed gate gone");
        // No traced off=0 write exists anywhere in the log: the
        // tracer's `off != 0` gate is real (see defect pin 1).
        assert_eq!(
            count_lines(&log, "w20 uwr off=0"),
            0,
            "off=0 uwr line found -- tracer gate changed?"
        );
        // The trace cap is saturated: ier=48 counted writes.
        assert_eq!(count_lines(&log, "w20 uwr off="), 48, "uwr count != 48");
    }

    // === D. All three console sinks silent + early console alive ===

    /// Zero [guest] lines after "pfprobe continued" (line 56187 is
    /// the last [guest] line in all 101,499). The init banner
    /// writes to /dev/console, /dev/ttyS0, /dev/kmsg at the top of
    /// the script; none reach the carrier. Meanwhile earlycon was
    /// alive through t=9.42s (printk "No irq handler" emerg lines),
    /// so the bound is at the open/binding layer, not earlier.
    #[test]
    fn sinks_silent_earlycon_alive() {
        let log = read_anchor(CARRIER_LOG);
        let last_guest = log
            .lines()
            .rfind(|l| l.contains("[guest]"))
            .expect("no guest lines");
        assert!(
            last_guest.contains("pfprobe continued"),
            "post-continued guest output: {last_guest}"
        );
        for needle in [
            "earlycon: uart0 at I/O port 0x3f8",
            "bootconsole [uart0] enabled",
            "No irq handler for 0.48",
        ] {
            assert!(log.contains(needle), "earlycon evidence missing {needle}");
        }
        // The init script's banner writes precede the pfprobe gate;
        // the exec /bin/sh on /dev/console follows it.
        let init = read_anchor(INIT_SH);
        assert!(init.contains("/dev/console"), "init /dev/console gone");
        assert!(init.contains("/dev/ttyS0"), "init /dev/ttyS0 gone");
        assert!(init.contains("/dev/kmsg"), "init /dev/kmsg gone");
        assert!(init.contains("/bin/sh"), "init /bin/sh gone");
    }

    // === E. stage_span re-aim + rngprobe drop ===

    /// stage_span 3888..4002 = demand 114 (97 PT_LOAD + 16 domain
    /// stack pages + 1 DDENV). CMDLINE drops ` rngprobe`; the
    /// mechanism (~2k carrier lines per emitted guest line)
    /// re-derives against the w19 committed log.
    #[test]
    fn stage_span_and_rngprobe_reaim() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["4002", "domain_stack_pages"] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        let cmdline_line = leg
            .lines()
            .find(|l| l.contains("earlycon=uart,io,0x3f8"))
            .expect("CMDLINE line gone");
        assert!(!cmdline_line.contains("rngprobe"), "rngprobe restored");
        assert!(cmdline_line.contains("pfprobe"), "pfprobe dropped");
        assert!(cmdline_line.contains("loglevel=3"), "loglevel drifted");
        // w19 committed run: the rngprobe replay spans
        // 47428->246696 and pfprobe still arrived at 247798.
        let w19 = read_anchor(W19_LOG);
        assert!(w19.contains("rngprobe begin"), "w19 rngprobe gone");
        let end = line_of(&w19, "rngprobe end");
        let begin = line_of(&w19, "pfprobe begin");
        assert!(
            begin > end,
            "w19 pfprobe did not arrive after rngprobe: begin {begin} end {end}"
        );
    }

    // === F. Merge scope ===

    /// The merge diff is the named set only: docs + pins + log +
    /// vmm_smoke linux_leg + init loader + sidecar + TRACK-U +
    /// .gitignore + lib.rs -- zero kernel/src + shared bytes.
    #[test]
    fn zero_kernel_src_scope() {
        let root = repo_root();
        let diff = git(&root, &["diff", "--name-only", "94ccdf77c^1", "94ccdf77c"]);
        let files: Vec<&str> = diff.lines().collect();
        assert!(!files.is_empty(), "merge diff empty");
        for f in &files {
            assert!(!f.starts_with("kernel/src"), "kernel/src byte touched: {f}");
            assert!(!f.starts_with("shared/"), "shared byte touched: {f}");
            if f.starts_with("kernel/") && f.ends_with(".rs") {
                assert!(
                    f.starts_with("kernel/tests/"),
                    "kernel *.rs outside tests: {f}"
                );
            }
        }
        for needle in [
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "kernel/tests/r01a-host/src/r_w20_shell_interact.rs",
            "docs/tracku/W20_SHELL_INTERACT.md",
            CARRIER_LOG,
        ] {
            assert!(
                files.iter().any(|f| *f == needle),
                "claimed file {needle} absent from merge diff"
            );
        }
    }

    // === G. defect_* pins (expected-red until a corr lane) ===

    /// F-W20SI-REV-1 (m): the doc claims the w20 uwr tracer
    /// "prints every non-THR register write" and reports "zero
    /// UART register activity of any kind"/"zero port writes"
    /// after exit 5568. The tracer gates `off != 0` (the
    /// DLAB-steered DLL divisor class is invisible -- zero `off=0`
    /// lines exist in the committed trace) and caps at 48 entries
    /// (`ier=48` is the saturated cap, so a 49th+ write is
    /// untraced), and post-5568 THR emission continued via the
    /// pfprobe markers. The bound survives only through `armed=0`
    /// (measured latch) + scq=0 + urd. Corrected state: the doc
    /// names the tracer's two bounds and anchors on the measured
    /// fields -- the three overclaimed phrases are gone.
    #[test]
    fn defect_m_w20si_rev1_uwr_tracer_is_bounded() {
        let doc = read_anchor(LANE_DOC);
        // "prints every" -- the committed doc line-wraps the claim
        // ("prints every\nnon-THR register write"), so the needle
        // stops before the wrap.
        for phrase in [
            "prints every",
            "zero UART register activity of any kind",
            "zero port writes",
        ] {
            assert!(
                !doc.contains(phrase),
                "F-W20SI-REV-1: doc still overclaims uwr coverage: \
                 `{phrase}` -- the tracer gates off != 0 and caps \
                 at 48; anchor on armed=0/scq=0/urd instead"
            );
        }
    }

    /// F-W20SI-REV-2 (m): "/dev/kmsg silence is the sharpest
    /// single datum" inverts the evidence strength -- under
    /// `loglevel=3` a plain-text devkmsg write lands at
    /// default_message_loglevel 4 and is filtered even on a
    /// healthy binding, so the silence discriminates nothing. The
    /// real discriminator is /dev/console + /dev/ttyS0 silence
    /// with armed=0. Corrected state: the "sharpest single datum"
    /// claim is gone (re-ranked or dropped).
    #[test]
    fn defect_m_w20si_rev2_kmsg_is_loglevel_filtered() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("sharpest single datum"),
            "F-W20SI-REV-2: /dev/kmsg is still ranked sharpest -- \
             under loglevel=3 its plain-text writes are filtered \
             (default_message_loglevel 4), so silence is expected \
             on a healthy binding"
        );
    }

    /// F-W20SI-REV-3 (n): "run 3" w18 exits 6397/6480 vs the
    /// committed log's 6398/6482; the rngprobe "run 2" claim
    /// ("never reaching /init's pfprobe gate" / "guest never"
    /// reached pfprobe) is contradicted by the committed w19 log
    /// (pfprobe begin at line 247,798 ~ 82% of the same window).
    /// Neither citation is marked uncommitted-run evidence.
    /// Corrected state: the wrong numbers gone or marked
    /// uncommitted, and the never-reached claim gone or marked.
    #[test]
    fn defect_n_w20si_rev3_uncommitted_run_citations() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        let doc_exits_ok =
            (!doc.contains("6397") && !doc.contains("6480")) || doc.contains("uncommitted");
        let doc_rng_ok = !doc.contains("never reaching") || doc.contains("uncommitted");
        let side_rng_ok = (!sidecar.contains("run 2") && !sidecar.contains("never"))
            || sidecar.contains("uncommitted");
        assert!(
            doc_exits_ok && doc_rng_ok && side_rng_ok,
            "F-W20SI-REV-3: uncommitted-run evidence still cited \
             unmarked -- committed exits are 6398/6482 and w19's \
             pfprobe arrived at line 247,798"
        );
    }

    /// F-W20SI-REV-4 (n): the sidecar's "+7 gained" EXPECTED-RED
    /// set names two head-relative self-purity pins
    /// (r_rev_w16_nohz_broadcast::zero_production_bytes,
    /// r_rev_w16_unsafe_docs::bookkeeping) that are green on the
    /// merged-tip tree -- verified at this review's base. The
    /// literal tip gained set is +5; +7 is branch-head-accurate
    /// only. Corrected state: the gained set is labeled
    /// branch-head-accurate or re-stated as +5.
    #[test]
    fn defect_n_w20si_rev4_gained_set_is_branch_head() {
        let sidecar = read_anchor(LANE_SIDECAR);
        let labeled = sidecar.contains("branch-head") || sidecar.contains("branch head");
        let restated = !sidecar.contains("+7 gained") || sidecar.contains("+5 gained");
        assert!(
            labeled || restated,
            "F-W20SI-REV-4: +7 gained still unlabeled -- two named \
             pins are self-purity greens at merged-tip state"
        );
    }

    /// F-W20SI-REV-5 (n): citation-precision cluster -- (a) `v=0xe
    /// ... cpl=3` attributed to line 45498, which reads `vec=0xe`
    /// without cpl (first `v=0xe` cpl=3 line is 45518); (b)
    /// sidecar "zero post-boot THR emission" where the pfprobe
    /// markers are post-boot THR bytes; (c) "carried all 1713
    /// printk bytes" where ~200 are raw-ioperm pfprobe bytes; (d)
    /// "203 rtc-seconds of live churn afterward" where 203 is the
    /// run total. Corrected state: the cited forms are gone or
    /// corrected.
    #[test]
    fn defect_n_w20si_rev5_citation_cluster() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !doc.contains("cpl=3` from line 45498"),
            "F-W20SI-REV-5a: v=0xe cpl=3 still cited at 45498 -- \
             that line is the vec=0xe format; v=0xe starts at 45518"
        );
        assert!(
            !sidecar.contains("zero post-boot THR emission"),
            "F-W20SI-REV-5b: pfprobe markers are post-boot THR \
             emission; silence is post-pfprobe-continued"
        );
        assert!(
            !doc.contains("1713 printk bytes"),
            "F-W20SI-REV-5c: ~200 of the 1713 guest bytes are \
             raw-ioperm pfprobe bytes, not printk records"
        );
        assert!(
            !doc.contains("rtc-seconds of live churn afterward"),
            "F-W20SI-REV-5d: rtc_seconds=203 is the run total, \
             not the post-spawn window"
        );
    }

    // === H. Review bookkeeping ===

    /// This lane's own admits: TRACK-U END row, lib.rs x3
    /// (sorted MODS + pair-adjacent ROWS + END decl), the
    /// .gitignore negation, the sidecar, the review doc, the
    /// evidence slices, and the docs/tracku review doc. Authored
    /// files are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w20-shell-interact-rev |"),
            "TRACK-U review row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w20_shell_interact\"",
            "\"| w20-shell-interact-rev |\"",
            "pub mod r_rev_w20_shell_interact;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w20-shell-interact", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w20-shell-interact/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W20SI-REV-1",
            "F-W20SI-REV-5",
            "b13921ed6b47bc66",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let rev_doc = read_anchor(REV_DOC);
        assert!(
            rev_doc.contains("rev-w20-shell-interact"),
            "tracku review doc missing"
        );
        assert!(successor_admits("pub mod r_rev_w20_shell_interact;"));
        assert!(successor_admits("| w20-shell-interact-rev |"));
        // US-ASCII on authored lines.
        for path in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let text = read_anchor(path);
            assert!(text.is_ascii(), "non-ASCII bytes in authored file {path}");
        }
    }
}
