//! Pin file for `corr-w25-perf-event` -- the corrective leg of
//! `review/w25-perf-event` (REVISE 0C/0M/0m/7nn): all seven findings
//! were record-surface falsifications -- nothing in the measured
//! contract was falsified (the 22 `w25pe` marks at their recorded
//! offsets, the `pe=13 ioc=5 rd=5` ledger, the armed `limit: 4091`,
//! and the sha-exact `4ae386ad..` union ELF all stand verbatim on the
//! committed carrier). This lane's fixes close the findings:
//!
//!   1. `typ` literal -- doc + impl sidecar now record the armed
//!      `0xdeadbeef` (w25-perf-event-init.c:278-281; the persona's
//!      verbatim literal), not `0x7fffffff`.
//!   2. `gfb` literal -- doc + sidecar now record `group_fd 9999`
//!      (the persona's verbatim call `w25pe_pe(w25pe_attr, 0, -1,
//!      9999, 0)` :335), not `77`.
//!   3. the phantom bad-descriptor ioctl -- doc + sidecar + the
//!      `| w25-perf-event |` TRACK-U row retract the folded bad-fd
//!      ioctl; the persona ships exactly five ioctls (idr, bogus
//!      0x2460, ENABLE, DISABLE, RESET) matching the wire `ioc=5`;
//!      the probe's extra `iocg rc=-9` is attributed to
//!      `host-probe.log` where it lives.
//!   4. pe=13 decomposition -- doc + sidecar + the impl pin's `//`
//!      comment now name `cex` (the 13th `w25pe_pe(` call, the
//!      PERF_FLAG_FD_CLOEXEC open at init.c:427) and drop the
//!      invented third grp call.
//!   5. pin-count -- doc + the TRACK-U row record the true 8
//!      `#[test]`s the committed impl pin carries (the sidecar
//!      always said 8).
//!   6. `mmp` fd -- the sidecar now names the main fd (the code
//!      mmaps `fd` at init.c:565 after the grp leader was closed
//!      in-stage at :538); the lane doc was already right.
//!   7. stage_span clause -- the loader mega-line's `Re-aim
//!      (w25-perf-event` clause now records the true measure
//!      (185 PT_LOAD pages (157+17+11) = demand 202 on the
//!      sha-identical `4ae386ad..` ELF) with a grafted
//!      `/* heal (corr-w25-perf-event, F-7) */` clause; armed
//!      `limit: 4091` NOT re-armed (one slot above the true
//!      minimum 4090, inside fence 4091..4096, still strictly
//!      over-covering the real demand -- safe direction); doc +
//!      sidecar + impl TRACK-U row + the impl pin's re-aimed
//!      `stage_span_reaimed` agree.
//!
//! The review doc findings and the review pin file
//! `r_rev_w25_perf_event.rs` (still asserting the FIXED states) stand
//! verbatim -- the `defect_n_w25pe_rev*` pins flip green by the real
//! changes, and the review doc closes via the append-only
//! `## Corrective addendum (corr-w25-perf-event)` section.

#![cfg(all(test, unix))]

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn root() -> PathBuf {
        let here = Path::new(file!()).to_path_buf();
        let repo = here
            .ancestors()
            .find(|p| p.join(".git").exists() || p.join(".repo_root").exists())
            .expect("repo root")
            .to_path_buf();
        std::env::var("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or(repo)
    }

    fn read_anchor(rel: &str) -> String {
        let p = root().join(rel);
        std::fs::read_to_string(&p)
            .unwrap_or_else(|e| panic!("cannot read {rel} at {}: {e}", p.display()))
    }

    fn find(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    fn window(text: &str, needle: &str, span: usize) -> String {
        let at = text
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"));
        text[at..(at + span).min(text.len())].to_string()
    }

    fn merge_base() -> String {
        // The branch-off tip: the wave1/integration tip carrying this
        // review's own merge -- the parent of every commit this lane
        // adds.
        "33f451b287775706cf941849a29aeb2414b1ff03".to_string()
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(root())
            .output()
            .expect("spawn git");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn diff_names(base: &str, head: &str, dir: &str) -> Vec<String> {
        git(&[
            "-C",
            &root().display().to_string(),
            "diff",
            "--name-only",
            &format!("{base}..{head}"),
            "--",
            dir,
        ])
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
    }

    fn diff_text(base: &str, head: &str, path: &str) -> String {
        git(&[
            "-C",
            &root().display().to_string(),
            "diff",
            &format!("{base}..{head}"),
            "--",
            path,
        ])
    }

    fn assert_ascii(name: &str, text: &str) {
        assert!(text.is_ascii(), "{name} carries non-ASCII bytes");
    }

    const LANE_HEAD: &str = "8cee1352e21829b703ce20b3a4938fdae257b226"; // last content commit; above it: pin patch + gate evidence
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_perf_event.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_perf_event.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_perf_event.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-perf-event.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PERF_EVENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-perf-event.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-perf-event.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-perf-event.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PERF_EVENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-perf-event-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-perf-event-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const PROBE: &str = "kernel/logs/w25-perf-event/host-probe.log";
    const EVID: &str = "kernel/logs/corr-w25-perf-event";
    const MARK: &str = "corr-w25-perf-event";
    const ROW: &str = "| w25-perf-event-corr |";
    const MOD: &str = "r_corr_w25_perf_event";

    /// F-W25PE-REV-1 -- CLOSED: `typ` records the armed `0xdeadbeef`.
    /// The persona's verbatim literal (init.c:280 `w25pe_mk(0xdeadbeef,
    /// ...)` feeding the :281 `w25pe_pe` call) is `0xdeadbeef`; the doc
    /// and the impl sidecar recorded `0x7fffffff`. Premise re-read on
    /// the committed carrier/persona; the healed record surfaces pin
    /// the fix.
    #[test]
    fn corr_rev1_typ_literal() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25pe_mk(0xdeadbeef, 0, W25PE_ATTR_V0, 0, 0);",
            "/* typ -- attr.type 0xdeadbeef: no PMU idr entry ->",
        ] {
            assert!(init.contains(needle), "persona literal missing: {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            find(&log, "w25pe typ rc=-2") >= 1,
            "typ wire verdict rc=-2 missing (same door either way)"
        );
        let doc = read_anchor(LANE_DOC);
        let typ_line = doc
            .lines()
            .find(|l| l.contains("`typ`"))
            .expect("doc `typ` line");
        assert!(
            typ_line.contains("0xdeadbeef"),
            "doc `typ` line must name the armed literal"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let w = window(&sidecar, "typ  -- attr.type", 160);
        assert!(w.contains("0xdeadbeef"), "sidecar typ window: {w}");
        assert!(
            !doc.contains("0x7fffffff") && !w.contains("0x7fffffff"),
            "falsified 0x7fffffff literal survives"
        );
    }

    /// F-W25PE-REV-2 -- CLOSED: `gfb` records `group_fd 9999`.
    /// The persona passes `9999` verbatim (:335), not `77`.
    #[test]
    fn corr_rev2_gfb_literal() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25pe_pe(w25pe_attr, 0, -1, 9999, 0)"),
            "persona gfb call literal missing"
        );
        assert!(
            init.contains("/* gfb -- group_fd 9999 is not an open fd"),
            "persona gfb comment missing"
        );
        let log = read_anchor(LOG);
        assert!(
            find(&log, "w25pe gfb rc=-9") >= 1,
            "gfb wire verdict rc=-9 missing"
        );
        let doc = read_anchor(LANE_DOC);
        let gfb_line = doc
            .lines()
            .find(|l| l.contains("`gfb`"))
            .expect("doc `gfb` line");
        assert!(gfb_line.contains("9999"), "doc `gfb` must record 9999");
        let sidecar = read_anchor(LANE_SIDECAR);
        let w = window(&sidecar, "gfb  --", 200);
        assert!(w.contains("9999"), "sidecar gfb window: {w}");
        assert!(
            !doc.contains("group_fd 77") && !w.contains("group_fd 77"),
            "falsified group_fd 77 literal survives"
        );
    }

    /// F-W25PE-REV-3 -- CLOSED: the phantom bad-descriptor ioctl
    /// retracted. The persona issues exactly five ioctls (idr, bogus
    /// 0x2460, ENABLE, DISABLE, RESET) -- matching the wire's `ioc=5`
    /// (a folded sixth would have read ioc=6). The extra
    /// bad-descriptor ioctl lives in the host probe (`iocg rc=-9`).
    #[test]
    fn corr_rev3_ioc_phantom_retracted() {
        let init = read_anchor(INIT_C);
        assert_eq!(
            init.matches("n_ioc++").count(),
            5,
            "persona must ship exactly five perf ioctls"
        );
        for needle in [
            "W25PE_IOC_ID",
            "W25PE_IOC_BOGUS",
            "W25PE_IOC_ENABLE",
            "W25PE_IOC_DISABLE",
            "W25PE_IOC_RESET",
        ] {
            assert!(init.contains(needle), "persona ioctl {needle} missing");
        }
        let log = read_anchor(LOG);
        assert!(find(&log, "ioc=5") >= 1, "wire ledger ioc=5 missing");
        let probe = read_anchor(PROBE);
        assert!(
            probe.contains("iocg rc=-9"),
            "host probe iocg verdict missing (the extra ioctl is probe-only)"
        );
        let doc = read_anchor(LANE_DOC);
        let w = window(&doc, "`ioc`", 320);
        assert!(
            !w.contains("bad-fd ioctl"),
            "doc ioc gloss still carries the phantom"
        );
        assert!(
            w.contains("iocg rc=-9") || w.contains("host probe"),
            "doc ioc gloss must attribute the probe call"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let w = window(&sidecar, "ioc  --", 320);
        assert!(
            !w.contains("bad-fd ioctl"),
            "sidecar ioc gloss still carries the phantom"
        );
        let tracker = read_anchor(TRACKER);
        let w = window(&tracker, "| w25-perf-event |", 9000);
        assert!(
            !w.contains("bad-fd ioctl"),
            "tracker window still carries the phantom"
        );
    }

    /// F-W25PE-REV-4 -- CLOSED: pe=13 names `cex`, the invented third
    /// grp call dropped. The 13th `w25pe_pe(` call is cex's
    /// PERF_FLAG_FD_CLOEXEC open (init.c:427) -- a stage every
    /// wire-order listing prints (`cex fd=4 cx=1` :45363) but the call
    /// ledgers never named.
    #[test]
    fn corr_rev4_cnt_decomposition() {
        let init = read_anchor(INIT_C);
        assert_eq!(
            init.matches("w25pe_pe(").count(),
            13,
            "persona must carry exactly 13 w25pe_pe call sites"
        );
        assert_eq!(
            init.matches("n_pe++").count(),
            13,
            "persona must carry exactly 13 n_pe++ ledgers"
        );
        assert!(
            init.contains("cfd = w25pe_pe(w25pe_attr, 0, -1, -1, W25PE_FLAG_CLOEXEC)"),
            "cex's PERF_FLAG_FD_CLOEXEC open missing (the real 13th call)"
        );
        let log = read_anchor(LOG);
        assert!(
            find(&log, "w25pe cex fd=4 cx=1") >= 1,
            "wire cex mark missing"
        );
        assert!(
            find(&log, "w25pe cnt pe=13") >= 1,
            "wire cnt pe=13 ledger missing"
        );
        let doc = read_anchor(LANE_DOC);
        let w = window(&doc, "`cnt`", 400);
        assert!(w.contains("cex"), "doc cnt decomposition must name cex");
        assert!(
            !w.contains("straggler"),
            "doc cnt decomposition still carries the invented grp call"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let w = window(&sidecar, "grp  --", 700);
        assert!(
            !w.contains("straggler"),
            "sidecar grp gloss still carries the invented call"
        );
        assert!(
            w.contains("cex"),
            "sidecar grp gloss must name cex as the 13th open"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("straggler"),
            "impl pin still carries the invented call"
        );
    }

    /// F-W25PE-REV-5 -- CLOSED: the pin count reads 8. The committed
    /// `r_w25_perf_event.rs` carries 8 `#[test]` fns; the doc and the
    /// TRACK-U row recorded 9 (the lane's own sidecar always said 8).
    #[test]
    fn corr_rev5_test_count() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin must carry exactly 8 #[test]s"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("r_w25_perf_event.rs` (9 tests)"),
            "doc still records the falsified 9 tests"
        );
        assert!(
            doc.contains("r_w25_perf_event.rs` (8 tests)"),
            "doc must record the true 8 tests"
        );
        let tracker = read_anchor(TRACKER);
        let w = window(&tracker, "| w25-perf-event |", 9000);
        assert!(
            w.contains("8 tests") && !w.contains("9 tests"),
            "tracker row must record 8 tests"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("8 host-pin"),
            "sidecar already recorded the true count (disclosed, not edited)"
        );
    }

    /// F-W25PE-REV-6 -- CLOSED: `mmp` names the main fd. The code
    /// mmaps `fd` (init.c:565 `w25_mmap(0, W25PE_MMAP_PAGES * 4096, 3,
    /// 0x01, fd, 0)`) after the grp leader `gl` was closed in-stage
    /// (:538); the sidecar recorded "leader fd".
    #[test]
    fn corr_rev6_mmp_fd() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25_mmap(0, W25PE_MMAP_PAGES * 4096, 3, 0x01, fd, 0)"),
            "mmp must mmap the main fd"
        );
        assert!(
            init.contains("w25_close((int)gl)"),
            "grp leader must be closed in-stage before mmp"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let w = window(&sidecar, "mmp  --", 400);
        assert!(
            !w.contains("leader fd"),
            "sidecar mmp gloss still names the leader fd"
        );
        assert!(
            w.contains("main fd"),
            "sidecar mmp gloss must name the main fd"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("counter fd"),
            "lane doc already recorded the true fd (verified)"
        );
    }

    /// F-W25PE-REV-7 -- CLOSED: the stage_span clause records the true
    /// measure. The loader mega-line's `Re-aim (w25-perf-event` clause
    /// recorded "186 PT_LOAD pages (157+18+11) = demand 203" + a
    /// "second LOAD 17 -> 18" growth; under elf_load_pages' own
    /// per-segment arithmetic the sha-identical `4ae386ad..` ELF
    /// measures 185 (157+17+11) = demand 202 (the second LOAD's +320B
    /// fit inside its existing 17-page span; the real growth is the
    /// first LOAD's +2 = 155 -> 157). The armed `limit: 4091` is NOT
    /// re-armed -- one slot above the true minimum 4090, inside fence
    /// 4091..4096, still strictly over-covering the real demand.
    /// Premise re-read on the committed loader; the healed clause +
    /// grafted heal clause pin the fix.
    #[test]
    fn corr_rev7_stage_span_clause() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("Re-aim (w25-perf-event"),
            "premise: the w25pe re-aim clause must stand"
        );
        for needle in [
            "185 PT_LOAD pages (157+17+11) = demand 202",
            "heal (corr-w25-perf-event, F-7)",
            "4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c",
        ] {
            assert!(loader.contains(needle), "healed clause missing {needle}");
        }
        assert!(
            !loader.contains("157+18+11"),
            "loader still carries the falsified decomposition"
        );
        assert_eq!(
            loader.matches("limit: 4091").count(),
            1,
            "the armed limit must stand exactly once -- NOT re-armed, never duplicated"
        );
        // The same premise the defect pin asserts: `limit: 4091` armed
        // inside fence headroom 4091..4096.
        assert!(
            loader.contains("3888..4091 inside fence headroom 4091..4096"),
            "armed-band gloss missing"
        );
        let tracker = read_anchor(TRACKER);
        let w = window(&tracker, "| w25-perf-event |", 9000);
        assert!(
            !w.contains("157+18+11"),
            "tracker row still carries the falsified decomposition"
        );
        assert!(
            w.contains("157+17+11") && w.contains("demand 202"),
            "tracker row must record the true measure"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("157+18+11"),
            "doc still carries the falsified decomposition"
        );
        assert!(
            doc.contains("185 PT_LOAD pages (157+17+11) = demand 202"),
            "doc must record the true measure"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("185 PT_LOAD pages (157+17+11) = demand 202")
                && !sidecar.contains("157+18+11"),
            "sidecar must record the true measure"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("185 PT_LOAD pages (157+17+11) = demand 202"),
            "impl pin's stage_span_reaimed must bind the healed literal"
        );
        assert!(
            !pin.contains("186 PT_LOAD pages") && !pin.contains("157+18+11"),
            "impl pin still carries the falsified literal"
        );
    }

    /// The defect pins assert the FIXED states -- they must stand
    /// verbatim in `r_rev_w25_perf_event.rs`, and the review doc's
    /// findings + FIXED clauses stand verbatim with the corrective
    /// addendum appended (not rewritten). The corr doc names all seven
    /// ids CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for id in [
            "defect_n_w25pe_rev1_typ_literal",
            "defect_n_w25pe_rev2_gfb_literal",
            "defect_n_w25pe_rev3_ioc_badfd_phantom",
            "defect_n_w25pe_rev4_cnt_straggler",
            "defect_n_w25pe_rev5_test_count",
            "defect_n_w25pe_rev6_mmp_fd",
            "defect_n_w25pe_rev7_stage_span_overmeasure",
        ] {
            assert!(rev.contains(id), "review pin file missing {id}");
        }
        let rdoc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25PE-REV-1",
            "F-W25PE-REV-2",
            "F-W25PE-REV-3",
            "F-W25PE-REV-4",
            "F-W25PE-REV-5",
            "F-W25PE-REV-6",
            "F-W25PE-REV-7",
            "## Corrective addendum (corr-w25-perf-event)",
        ] {
            assert!(rdoc.contains(id), "review doc missing {id}");
        }
        let addendum = rdoc
            .split("## Corrective addendum (corr-w25-perf-event)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            7,
            "addendum must carry 7 CLOSED rows"
        );
        let cdoc = read_anchor(CORR_DOC);
        for id in [
            "F-W25PE-REV-1",
            "F-W25PE-REV-2",
            "F-W25PE-REV-3",
            "F-W25PE-REV-4",
            "F-W25PE-REV-5",
            "F-W25PE-REV-6",
            "F-W25PE-REV-7",
        ] {
            assert!(cdoc.contains(id), "corr doc missing {id}");
        }
        assert!(
            cdoc.contains("corr-w25-perf-event") && cdoc.contains(MARK),
            "corr doc must name the lane"
        );
        // The review pin file itself is byte-identical to base --
        // the frozen contract.
        let rev_diff = diff_text(&merge_base(), LANE_HEAD, REV_PIN);
        assert!(
            rev_diff.is_empty(),
            "review pin file must not be edited on this lane"
        );
    }

    /// DECLARED SCOPE: ZERO kernel/src/shared/libveridian/vmm_smoke/pm
    /// bytes; the init/ delta is confined to the loader.rs comment
    /// clause (the armed `limit: 4091` cell unchanged); the impl-pin
    /// delta is `//`/`///` comment lines plus the tagged assert
    /// re-aim; the tracker delta is the impl-row replace + the END
    /// row; the doc/sidecar deltas are bounded single-figure hunks
    /// carrying no falsified literal forward; the review doc's delta
    /// is append-only; lib.rs + .gitignore add lines only.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "kernel/tests/r01a-host/src/vmm_smoke",
            "shared",
            "libveridian",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, LANE_HEAD, dir);
            assert!(
                names.is_empty(),
                "{dir} bytes touched on corr lane: {names:?}"
            );
        }
        // init/ -- the loader mega-line comment clause only.
        let init_names = diff_names(&base, LANE_HEAD, "init");
        assert_eq!(
            init_names,
            vec![LOADER_RS.to_string()],
            "init delta must be loader.rs only: {init_names:?}"
        );
        let ld = diff_text(&base, LANE_HEAD, LOADER_RS);
        let mut removed = Vec::new();
        let mut added = Vec::new();
        for l in ld.lines() {
            if l.starts_with("+++") || l.starts_with("---") || l.starts_with("@@") {
                continue;
            }
            if let Some(r) = l.strip_prefix('-') {
                removed.push(r.to_string());
            } else if let Some(a) = l.strip_prefix('+') {
                added.push(a.to_string());
            }
        }
        assert_eq!(
            removed.len(),
            1,
            "the loader heal must replace exactly the one mega-line: {removed:?}"
        );
        let joined_r = removed.join(" ");
        assert!(
            joined_r.contains("157+18+11"),
            "the removed loader line must carry the falsified clause"
        );
        assert_eq!(added.len(), 1, "the loader heal must add exactly one line");
        let joined_a = added.join(" ");
        assert!(
            joined_a.contains("157+17+11")
                && joined_a.contains("demand 202")
                && joined_a.contains("heal (corr-w25-perf-event, F-7)"),
            "the added loader line must carry the healed clause"
        );
        assert_eq!(
            joined_a.matches("limit:").count(),
            1,
            "the healed mega-line must keep exactly one `limit:` cell"
        );
        assert!(
            joined_a.contains("limit: 4091"),
            "the armed 4091 cell must stand unchanged"
        );

        // Impl pin -- comments + the tagged assert re-aim only.
        let pin_d = diff_text(&base, LANE_HEAD, IMPL_PIN);
        let mut removed = Vec::new();
        for l in pin_d.lines() {
            if l.starts_with("+++") || l.starts_with("---") || l.starts_with("@@") {
                continue;
            }
            if let Some(r) = l.strip_prefix('-') {
                removed.push(r.to_string());
            } else if let Some(a) = l.strip_prefix('+') {
                let t = a.trim();
                assert!(
                    t.starts_with("//") || t.contains("157+17+11"),
                    "impl pin added line outside comment/assert scope: {a}"
                );
            }
        }
        let joined_r = removed.join(" ");
        for needle in ["straggler", "157+18+11"] {
            assert!(
                joined_r.contains(needle),
                "impl pin removed lines must carry the falsified {needle}"
            );
        }
        for l in &removed {
            let t = l.trim();
            assert!(
                t.starts_with("//") || t.contains("157+18+11"),
                "impl pin removed line outside comment/assert scope: {l}"
            );
        }

        // TRACKER -- the impl-row replace + the appended END row.
        let tr_d = diff_text(&base, LANE_HEAD, TRACKER);
        let mut removed = Vec::new();
        let mut added = Vec::new();
        for l in tr_d.lines() {
            if l.starts_with("+++") || l.starts_with("---") || l.starts_with("@@") {
                continue;
            }
            if let Some(r) = l.strip_prefix('-') {
                removed.push(r.to_string());
            } else if let Some(a) = l.strip_prefix('+') {
                added.push(a.to_string());
            }
        }
        for l in &removed {
            assert!(
                l.starts_with("| w25-perf-event |"),
                "tracker removed line outside the impl row: {l}"
            );
        }
        for l in &added {
            assert!(
                l.starts_with("| w25-perf-event |") || l.starts_with("| w25-perf-event-corr |"),
                "tracker added line outside the lane's rows: {l}"
            );
        }
        let joined_r = removed.join(" ");
        for needle in ["bad-fd ioctl", "157+18+11", "9 tests"] {
            assert!(
                joined_r.contains(needle),
                "tracker removed row must carry the falsified {needle}"
            );
        }
        let joined_a = added.join(" ");
        assert!(
            !joined_a.contains("bad-fd ioctl") && !joined_a.contains("157+18+11"),
            "tracker added lines must not carry a falsified literal"
        );
        assert!(
            joined_a.contains("8 tests") && !joined_a.contains("9 tests"),
            "tracker added impl row must record 8 tests"
        );

        // Lane doc + sidecar -- bounded hunks, falsified literals only
        // on removed lines.
        for (path, bound) in [(LANE_DOC, 25usize), (LANE_SIDECAR, 25usize)] {
            let d = diff_text(&base, LANE_HEAD, path);
            let mut removed = Vec::new();
            for l in d.lines() {
                if l.starts_with("+++") || l.starts_with("---") || l.starts_with("@@") {
                    continue;
                }
                if let Some(r) = l.strip_prefix('-') {
                    removed.push(r.trim().to_string());
                } else if let Some(a) = l.strip_prefix('+') {
                    let t = a.trim();
                    for bad in [
                        "0x7fffffff",
                        "bad-fd ioctl",
                        "straggler",
                        "157+18+11",
                        "186 PT_LOAD",
                        "demand 203",
                        "(9 tests)",
                        "group_fd 77",
                        "leader fd",
                    ] {
                        assert!(
                            !t.contains(bad),
                            "{path} added line re-utters falsified {bad}: {a}"
                        );
                    }
                }
            }
            assert!(
                !removed.is_empty() && removed.len() <= bound,
                "{path} removed-line delta outside bounds: {}",
                removed.len()
            );
        }

        // Review doc -- append-only.
        let rd = diff_text(&base, LANE_HEAD, REVIEW_DOC);
        for l in rd.lines() {
            assert!(
                !l.starts_with('-') || l.starts_with("---"),
                "review doc line removed: {l}"
            );
        }

        // Frozen carrier/persona evidence byte-identical.
        for path in [
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-perf-event/host-probe.log",
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-perf-event-initramfs.sh",
        ] {
            let d = diff_text(&base, LANE_HEAD, path);
            assert!(d.is_empty(), "{path} must be byte-identical to base");
        }

        // lib.rs + .gitignore -- add lines only.
        for path in [LIB_RS, GITIGNORE] {
            let d = diff_text(&base, LANE_HEAD, path);
            for l in d.lines() {
                assert!(
                    !l.starts_with('-') || l.starts_with("---"),
                    "{path} line removed: {l}"
                );
            }
        }

        // The full changed set is exactly the declared list.
        let mut all = diff_names(&base, LANE_HEAD, ".");
        all.sort();
        let declared: Vec<String> = [
            GITIGNORE,
            TRACKER,
            LOADER_RS,
            LANE_DOC,
            REVIEW_DOC,
            CORR_DOC,
            LANE_SIDECAR,
            SIDECAR,
            LIB_RS,
            IMPL_PIN,
            SELF_RS,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let extra: Vec<&String> = all
            .iter()
            .filter(|f| !declared.contains(f) && !f.starts_with(&format!("{EVID}/")))
            .collect();
        assert!(extra.is_empty(), "undeclared files changed: {extra:?}");
    }

    /// LANE BOOKKEEPING: +1 TRACK-U END row, +1 lib.rs END decl,
    /// lib.rs MODS/ROWS seats pair-correct, this file's own gate
    /// evidence exists, the .gitignore negations exist, and every
    /// authored surface is US-ASCII.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            find(&tracker, ROW) >= 1,
            "TRACKER missing the | w25-perf-event-corr | row"
        );
        let row_line = tracker
            .lines()
            .find(|l| l.starts_with(ROW))
            .expect("corr row line");
        for needle in [
            MARK,
            "r_corr_w25_perf_event.rs",
            "defect_n_w25pe_rev",
            "docs/tracku/CORR_W25_PERF_EVENT.md",
            "corr-w25-perf-event.cmd.txt",
        ] {
            assert!(row_line.contains(needle), "corr row missing {needle}");
        }
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_corr_w25_perf_event\""),
            "lib.rs MODS missing the module name"
        );
        assert!(
            lib.contains("\"| w25-perf-event-corr |\""),
            "lib.rs ROWS missing the row"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_perf_event;"),
            "lib.rs missing the END decl"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-w25-perf-event/**/*.{log,txt}"),
            ".gitignore missing the corr evidence negation"
        );
        // Gate evidence files exist (content pinned by the paired
        // suite run recorded in the sidecar).
        for f in [
            "base-suite.log",
            "head-suite.log",
            "base-failed.txt",
            "head-failed.txt",
            "suite-failed-diff.txt",
        ] {
            let p = root().join(EVID).join(f);
            assert!(p.exists(), "missing gate evidence {}", p.display());
        }
        // Authored surfaces ASCII.
        for (name, text) in [
            ("self", &read_anchor(SELF_RS)),
            ("corr doc", &read_anchor(CORR_DOC)),
            ("corr sidecar", &read_anchor(SIDECAR)),
        ] {
            assert_ascii(name, text);
        }
        let addendum = read_anchor(REVIEW_DOC)
            .split("## Corrective addendum (corr-w25-perf-event)")
            .nth(1)
            .expect("addendum")
            .to_string();
        assert_ascii("review addendum", &addendum);
        let ldoc = read_anchor(LANE_DOC);
        assert_ascii("lane doc", &ldoc);
        let lsc = read_anchor(LANE_SIDECAR);
        assert_ascii("lane sidecar", &lsc);
    }
}
