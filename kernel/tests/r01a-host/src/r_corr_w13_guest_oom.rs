//! CORRECTIVE leg -- lane `corr-w13-guest-oom` closing all six
//! findings of the hostile review `rev-w13-guest-oom` (verdict
//! REVISE -- 0c/1M/2m/3n, `docs/reviews/REVIEW_W13_GUEST_OOM.md`,
//! review PR #166 of impl lane PR #162 @`af897e41c`, reviewed at
//! the fused head `39137806d`). Branched off the review head
//! `3db3eb33f` and fused with `wave1/integration`.
//!
//!   * F-W13GO-REV-1 (M): the committed run record
//!     `carrier-release.host-smp1-m768.cmd.txt` regenerated
//!     honestly -- `iter1_log_sha256=` now pairs with the
//!     committed log (`6ee62d34...`), `iter1_terminal_marker=
//!     absent` matches the marker's real 0 hits, `command=`
//!     carries the sidecar's `/tmp/w13-oom-run6` run root,
//!     `timestamp_start`/`timestamp_end` differ, and
//!     `marker_misses=1` / `exit_status=1` match the runner's
//!     marker-miss semantics. Wall-clock bounds the live session
//!     never recorded are declared `-- bound:` annotations, not
//!     fabricated.
//!   * F-W13GO-REV-2 (m): the tail is named verbatim -- the
//!     `w4 guest halt after exits=` print is the census
//!     waypoint (the HALT arm runs `w9_halt_census` and
//!     `continue`s), then `[#PF-EMERG]`, then the real terminal
//!     line `[USERFAULT] ... parking thread 7 as Faulted`.
//!     "designed HLT-exit stop" purged from lane doc, sidecar,
//!     ADR and the TRACK-U row.
//!   * F-W13GO-REV-3 (m): `reason=0x1e` named as the I/O
//!     instruction exit class (31,105 exits; `qual >> 16`
//!     decodes the port -- 29,929 COM1 0x3F8..0x3FF, 1,114
//!     PCI-config 0xCF8..0xCFF, 42 RTC 0x70/0x71); EPT is
//!     reason 0x30. "EPT-violation exits" purged from the
//!     lane doc.
//!   * F-W13GO-REV-4 (n): record literals healed -- 164,434
//!     (the log's real `wc -l`) in the sidecar, the TRACK-U
//!     `| w13-guest-oom |` row and the lane doc; 2,385
//!     `untyped failure` lines in the lane pin header; the
//!     ADR footnote re-tensed off "is absent on
//!     `wave1/integration`"; the sidecar's tail line is no
//!     longer labelled "Terminal:".
//!   * F-W13GO-REV-5 (n): the last `// Re-aim` comment above
//!     `stage_span: SlotSpan {` re-tensed to the code's own
//!     union-2 measure (demand 82, band 3888..3970) -- the
//!     stale 84/3972 first-merge estimate gone.
//!   * F-W13GO-REV-6 (n): the ~4.2k-line rustfmt reflow riding
//!     commit `885c07049`'s semantic edits disclosed in the
//!     lane doc (`Kernel-diff shape` section) and the lane
//!     sidecar.
//!
//! `defect_*_w13go_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the
//! review doc's findings (a corrective addendum marks each
//! CLOSED). Lane doc `docs/tracku/W13_GUEST_OOM_CORR.md`;
//! sidecar `kernel/logs/solo-integration/corr-w13-guest-oom.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const LANE_DOC: &str = "docs/tracku/W13_GUEST_OOM.md";
    const CORR_DOC: &str = "docs/tracku/W13_GUEST_OOM_CORR.md";
    const ADR: &str = "docs/adr/W13_GUEST_OOM.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_GUEST_OOM.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w13_guest_oom.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_guest_oom.rs";
    const KLOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const RUN_CMD: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-guest-oom.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w13-guest-oom.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn field<'a>(src: &'a str, key: &str) -> &'a str {
        src.lines()
            .find(|l| l.starts_with(key))
            .map(|l| l.trim_start_matches(key))
            .unwrap_or_else(|| panic!("record carries {key}"))
    }

    /// F-W13GO-REV-1 (M): the committed run record now pairs with
    /// the committed artifact -- every field re-derived live.
    #[test]
    fn corr_rev1_run_record_pairs_log() {
        let cmd = read_anchor(RUN_CMD);
        let sidecar = read_anchor(SIDECAR_LANE);
        let log = read_anchor(KLOG);
        // sha256 of the committed artifact, recomputed.
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        assert_eq!(
            field(&cmd, "iter1_log_sha256="),
            sha,
            "the record's sha pairs with the committed log"
        );
        // The marker claim is consistent with the artifact: the
        // runner's terminal marker has 0 hits, so the record must
        // say `absent` and carry the runner's miss bookkeeping.
        let marker_hits = log
            .matches("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT")
            .count();
        assert_eq!(marker_hits, 0, "the terminal marker never landed");
        assert_eq!(field(&cmd, "iter1_terminal_marker="), "absent");
        assert_eq!(field(&cmd, "marker_misses="), "1");
        assert_eq!(field(&cmd, "exit_status="), "1");
        // The run root on the command line matches the sidecar's.
        let run_root = cmd
            .lines()
            .find(|l| l.contains("w13-oom-run"))
            .and_then(|l| l.split("w13-oom-").nth(1).and_then(|s| s.split('/').next()))
            .expect("a run root");
        assert!(
            sidecar.contains(&format!("w13-oom-{run_root}")),
            "run root {run_root} matches the lane sidecar"
        );
        // A >=300 s stream cannot start and end in the same second.
        assert_ne!(
            field(&cmd, "timestamp_start="),
            field(&cmd, "timestamp_end="),
            "start/end timestamps differ"
        );
    }

    /// F-W13GO-REV-2 (m): the real tail, re-derived from the
    /// artifact -- halt print (census waypoint) -> PF-EMERG ->
    /// USERFAULT park of thread 7 -- and the docs name it.
    #[test]
    fn corr_rev2_halt_tail_recorded_verbatim() {
        let log = read_anchor(KLOG);
        let halt = log.find("w4 guest halt after exits=").expect("halt print");
        let pf = log[halt..]
            .find("[#PF-EMERG]")
            .map(|i| halt + i)
            .expect("PF-EMERG after the halt print");
        let uf = log[pf..]
            .find("[USERFAULT]")
            .map(|i| pf + i)
            .expect("USERFAULT after PF-EMERG");
        assert!(halt < pf && pf < uf, "tail order is verbatim");
        let last = log.lines().rev().find(|l| !l.trim().is_empty()).unwrap();
        assert!(
            last.contains("[USERFAULT]") && last.contains("thread 7"),
            "the log's real last line is the thread-7 park: {last}"
        );
        assert_eq!(
            log.matches("w9 halt: rip=").count(),
            0,
            "zero census lines -- the designed census never ran"
        );
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(SIDECAR_LANE);
        let adr = read_anchor(ADR);
        assert!(
            [&doc, &sidecar, &adr]
                .iter()
                .all(|t| t.contains("USERFAULT") || t.contains("thread 7")),
            "doc, sidecar and ADR each name the USERFAULT tail"
        );
        for t in [&doc, &sidecar, &adr] {
            assert!(
                !t.contains("designed HLT-exit stop"),
                "no 'designed HLT-exit stop' survives"
            );
        }
        assert!(!doc.contains("designed\n   HLT-exit stop"));
    }

    /// F-W13GO-REV-3 (m): reason=0x1e is the I/O instruction exit
    /// class; the port decodes out of `qual >> 16` -- recounted
    /// live off the committed log.
    #[test]
    fn corr_rev3_io_exit_census_rederived() {
        let log = read_anchor(KLOG);
        let mut total = 0usize;
        let (mut com1, mut pci, mut rtc) = (0usize, 0usize, 0usize);
        for line in log.lines().filter(|l| l.contains("reason=0x1e")) {
            total += 1;
            let port = line
                .split("qual=0x")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| u64::from_str_radix(s, 16).ok())
                .map(|q| (q >> 16) & 0xffff)
                .expect("0x1e exits carry the port in qual");
            match port {
                0x3f8..=0x3ff => com1 += 1,
                0xcf8..=0xcff => pci += 1,
                0x70 | 0x71 => rtc += 1,
                _ => {}
            }
        }
        assert_eq!(total, 31_105, "live 0x1e exit count");
        assert_eq!(com1, 29_929, "COM1 0x3F8..0x3FF dominates");
        assert_eq!(pci, 1_114, "PCI config 0xCF8..0xCFF");
        assert_eq!(rtc, 42, "RTC 0x70/0x71");
        // EPT violations are reason 0x30 -- a separate, small
        // class, nothing like "~11k at gpa 0x3f8xxxx".
        let ept = log.matches("reason=0x30").count();
        assert!(ept < 1_000, "EPT class is small ({ept}), not ~11k");
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("EPT-violation exits"));
        assert!(doc.contains("I/O instruction") || doc.contains("port 0x3F8"));
    }

    /// F-W13GO-REV-4 (n): record literals healed -- the 164,434
    /// line count re-derived off the artifact itself.
    #[test]
    fn corr_rev4_record_literals_healed() {
        let log = read_anchor(KLOG);
        assert_eq!(log.lines().count(), 164_434, "live line count");
        let sidecar = read_anchor(SIDECAR_LANE);
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w13-guest-oom |"))
            .expect("the lane row");
        for t in [sidecar.as_str(), row, doc.as_str()] {
            assert!(t.contains("164,434"), "record carries 164,434");
            assert!(!t.contains("164,430"), "stale 164,430 gone");
        }
        let lane_pin = read_anchor(LANE_PIN);
        assert!(lane_pin.contains("2,385") && !lane_pin.contains("2,386"));
        let adr = read_anchor(ADR);
        assert!(!adr.contains("is absent on\n`wave1/integration`"));
        // The mislabelled "Terminal:" tail line is gone.
        assert!(!sidecar.contains("- Terminal:"));
    }

    /// F-W13GO-REV-5 (n): the last Re-aim comment above
    /// `stage_span` matches the code it sits on.
    #[test]
    fn corr_rev5_stage_span_comment_now_live() {
        let loader = read_anchor(LOADER_RS);
        let code_at = loader.find("stage_span: SlotSpan {").expect("stage_span");
        let before = &loader[..code_at];
        let last_ream = before.rfind("// Re-aim").expect("a re-aim comment");
        let tail_comment = &before[last_ream..];
        assert!(
            tail_comment.contains("93") && tail_comment.contains("3989") /* Re-aim (sweep-w16-census): live tail comment names demand 93 / band 3989 */
        );
        assert!(
            !tail_comment.contains("demand 84") && !tail_comment.contains("3972") /* Re-aim (sweep-w16-census): 84 is a live PT_LOAD count -- scope the prohibition to demand */
        );
        // The comment's numbers are the code's own: parse the
        // struct literal beneath it.
        let code = &loader[code_at..];
        let base = code
            .split("base: ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .expect("base field");
        let limit = code
            .split("limit: ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .expect("limit field");
        assert_eq!(
            (base, limit),
            (
                3888,
                3989 /* Re-aim (sweep-w16-census): stage_span limit -> 3989 at sweep tip */
            )
        );
    }

    /// F-W13GO-REV-6 (n): the rustfmt reflow riding the semantic
    /// commit is disclosed, naming its real scope.
    #[test]
    fn corr_rev6_reflow_disclosed() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(SIDECAR_LANE);
        let lane_pin = read_anchor(LANE_PIN);
        assert!(
            [&doc, &sidecar, &lane_pin]
                .iter()
                .any(|t| t.contains("rustfmt") || t.contains("reflow")),
            "the ~4.2k-line reflow is disclosed"
        );
        // The disclosure names the files the reflow hit.
        assert!(doc.contains("space.rs") && doc.contains("syscall/mod.rs"));
    }

    /// Every `defect_*_w13go_rev*` pin name survives verbatim in
    /// the review file, every finding id survives verbatim in the
    /// review doc, and the corrective addendum marks all six
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_M_w13go_rev1_carrier_record_pairs_log",
            "defect_m_w13go_rev2_halt_tail_honestly_recorded",
            "defect_m_w13go_rev3_io_exits_mislabeled",
            "defect_n_w13go_rev4_record_literals",
            "defect_n_w13go_rev5_stage_span_comment_stale",
            "defect_n_w13go_rev6_reflow_undisclosed",
        ] {
            assert!(rev.contains(pin), "rev pin {pin} present verbatim");
        }
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W13GO-REV-{n}")),
                "finding id {n} present verbatim"
            );
        }
        assert!(
            doc.contains("## Corrective addendum (corr-w13-guest-oom)"),
            "the append-only corrective addendum exists"
        );
        let addendum = doc
            .split("## Corrective addendum (corr-w13-guest-oom)")
            .nth(1)
            .expect("addendum section");
        let closed = addendum
            .lines()
            .filter(|l| l.starts_with("| F-W13GO-REV-") && l.contains("CLOSED"))
            .count();
        assert_eq!(closed, 6, "all six findings marked CLOSED");
    }

    /// Bookkeeping: TRACK-U +1 END row, lib.rs END decl + sorted
    /// admits, corr doc + sidecar exist and carry the findings.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("a last ledger row");
        assert!(
            last_row.starts_with("| corr-w13-guest-oom |") || successor_admits(last_row),
            "TRACK-U END row is this lane's: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("a last pub mod");
        assert!(
            last_mod == "pub mod r_corr_w13_guest_oom;" || successor_admits(last_mod),
            "lib.rs END decl is this lane's: {last_mod}"
        );
        // Sorted admits: the lane's decl and row label are in the
        // shared successor tables.
        for needle in ["pub mod r_corr_w13_guest_oom;", "| corr-w13-guest-oom |"] {
            assert!(successor_admits(needle), "admit table knows {needle}");
        }
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W13GO-REV-{n}")),
                "corr doc names finding {n}"
            );
        }
    }
}
