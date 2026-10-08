//! Lane `rev-w25-perf-event`: the hostile independent review
//! of `w25-perf-event` (impl merged into `wave1/integration`
//! at `1a721ca83` -- merge parents `31e81804e` /
//! `387e13462`, lane merge-base `2801ec324`). Review cut at
//! the merge itself.
//! Verdict: **REVISE** -- 0 critical / 0 major / 0 minor /
//! 7 notes. Every wire-level claim re-derived byte-exact or
//! re-probed against upstream `kernel/events/core.c` v6.6 and
//! v6.8; all seven findings are record-surface nits.
//! Review doc `docs/tracku/reviews/w25-perf-event.md`;
//! evidence `kernel/logs/rev-w25-perf-event/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! and the merged tree verbatim: merge identity + the 19-file
//! window + zero production bytes (loader.rs armed cell +
//! clause only); carrier identity (sha256 `d2dce679..`,
//! 101,964 lines, exits=17891, marker_misses=0,
//! exit_status=0, teardown at the last line); the 22-mark
//! chain singletons in wire order with byte-exact field
//! decodes (E2BIG pair, ENOENT pair, EINVAL triple, EBADF
//! pair, ENOTTY, fd=3/id=4, cx=1, v1=1015661, fz=1, zv=0,
//! grp rc=40 nr=2, mmp doff/dsz/ver, cnt pe=13 ioc=5 rd=5,
//! all ok=1); emit-after-check discipline; the census
//! machinery (25 fn-scoped static AtomicU64 -- the disclosed
//! frame-pressure fix, NOT frame locals; 22 unguarded
//! contains arms x2 disjoint feed sites; dec_field x2; the
//! `w25pe done:` print strictly after `w25mc done:`); the
//! persona ledger recomputed from call sites (13 w25pe_pe =
//! szl/szb/typ/flg/pcc/cpb/gfb/gnp/swn/opn/cex/grp-leader/
//! grp-child, 5 ioctls, 5 reads); kernel semantics re-derived
//! door-by-door vs v6.6/v6.8 upstream source (err_size's
//! single -E2BIG for both bounds, the cpu gate, fget_light,
//! idr/swevent -ENOENT, ioctl default -ENOTTY, O_CLOEXEC,
//! the 40-byte GROUP|ID image, data_offset=PAGE_SIZE); the
//! committed host-probe re-read; the pack rerun byte-exact
//! (init `7289eae5..`, cpio `e98cc6ea..`); the FEATURED union
//! ELF rebuild byte-exact at `4ae386ad..` (and `87fd4b09..`
//! at merge-P1); the nr-298 firsts claim; and the lane +
//! review bookkeeping.
//!
//! Findings -- all nn-class record nits, zero production
//! bytes: F-1 `typ` literal `0x7fffffff` vs armed
//! `0xdeadbeef` (doc+sidecar); F-2 `gfb` `group_fd 77` vs
//! `9999` (doc+sidecar); F-3 the ioc "bad-fd ioctl folded
//! into the same stage" call does not exist (doc+sidecar+
//! TRACK-U -- a folded sixth would read ioc=6, not 5); F-4
//! the pe=13 decomposition invents a "grp straggler" and
//! omits `cex` (doc+sidecar+impl-pin comment); F-5 "9 tests"
//! vs 8 committed `#[test]`s (doc+TRACK-U); F-6 sidecar
//! maps `mmp` "on the leader fd" vs the main fd :565; F-7
//! the stage_span clause over-measures by one page -- the
//! sha-exact ELF is 185 PT_LOAD (157+17+11) = demand 202
//! under elf_load_pages' own arithmetic, not 186/203; armed
//! `limit: 4091` over-provisions by one slot inside the
//! fence (safe direction).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_perf_event.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-perf-event-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-perf-event-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PERF_EVENT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-perf-event.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_perf_event.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-perf-event.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-perf-event.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-perf-event/host-probe.log";
    const EVID_DIR: &str = "kernel/logs/rev-w25-perf-event";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-perf-event/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-perf-event/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-perf-event/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-perf-event/evidence-slices.log";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn ufield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn mark_line<'a>(log: &'a str, needle: &str) -> &'a str {
        log.lines().find(|l| l.contains(needle)).unwrap_or("")
    }

    /// The merge identity + the 19-file lane window + the
    /// zero production-byte claim, re-derived off git.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["log", "-1", "--format=%P", "1a721ca83"]);
        let mut it = parents.split_whitespace();
        assert_eq!(
            it.next().unwrap_or(""),
            "31e81804ea94d3b3c62aa21393df6cb4a82de86e"
        );
        assert_eq!(
            it.next().unwrap_or(""),
            "387e1346218d4cd42814e0e276020b5b892abcbf"
        );
        let mb = git_out(&["merge-base", "31e81804e", "387e13462"]);
        assert_eq!(
            mb.trim(),
            "2801ec3245435e0f3655e338297de38d777bbfdd",
            "lane merge-base drifted"
        );
        // The lane window (merge-base .. lane tip) is exactly
        // 19 files with zero production bytes.
        let names = git_out(&[
            "diff",
            "--name-only",
            "2801ec3245435e0f3655e338297de38d777bbfdd",
            "387e13462",
        ]);
        let files: Vec<&str> = names.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(files.len(), 19, "lane window drifted: {files:?}");
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in lane window: {f}"
            );
        }
        // init/ carries exactly the loader.rs armed cell.
        let init_files: Vec<&&str> = files.iter().filter(|f| f.starts_with("init/")).collect();
        assert_eq!(init_files.len(), 1);
        assert_eq!(*init_files[0], "init/src/loader.rs");
        // And the loader delta is the armed literal + clause.
        let loader_diff = git_out(&[
            "diff",
            "2801ec3245435e0f3655e338297de38d777bbfdd",
            "387e13462",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(
            loader_diff.contains("-            limit: 4088")
                && loader_diff.contains("+            limit: 4091"),
            "loader armed-cell delta drifted"
        );
        assert!(
            loader_diff.contains("Re-aim (w25-perf-event"),
            "loader clause missing"
        );
    }

    /// The committed carrier IS the recorded run: sha pinned
    /// in the cmd file, line census, terminal marker, zero
    /// fail marks, zero panic.
    #[test]
    fn carrier_identity_verbatim() {
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=d2dce679038f7dc767a9470b075ca6aba883732c0982beb9cd0792d13983c754",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=600",
            "iteration=1 of 1",
            "mode=linux-guest-carrier",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "w25pe fail"), 0, "a fail mark reached the wire");
        assert_eq!(
            count(&log, "panic") + count(&log, "BUG:") + count(&log, "Oops"),
            0,
            "kernel fault text in carrier"
        );
        let last = log.lines().last().unwrap_or("");
        assert!(
            last.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown not at last line"
        );
        assert!(
            mark_line(&log, "w4 run done: exits=17891") != "",
            "exits census missing"
        );
        // hush preamble at its recorded offsets.
        let lines: Vec<&str> = log.lines().collect();
        for (off, tok) in [
            (30187, "w25xz printk-mute rc=1"),
            (31102, "w25xz echo-off n/a"),
            (31874, "w25xz mounts=0"),
        ] {
            assert!(lines[off - 1].contains(tok), "w25xz mark at :{off} missing");
        }
    }

    /// All 22 counted marks: singletons, in strict wire order,
    /// at the recorded offsets.
    #[test]
    fn mark_offsets_verbatim() {
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25pe ini ", 33064),
            ("w25pe szl ", 33967),
            ("w25pe szb ", 34871),
            ("w25pe typ ", 35775),
            ("w25pe flg ", 36700),
            ("w25pe pcc ", 37626),
            ("w25pe cpb ", 38552),
            ("w25pe gfb ", 39455),
            ("w25pe gnp ", 40359),
            ("w25pe swn ", 41263),
            ("w25pe opn ", 42454),
            ("w25pe idr ", 43446),
            ("w25pe ioc ", 44372),
            ("w25pe cex ", 45363),
            ("w25pe ena ", 46487),
            ("w25pe dis ", 47479),
            ("w25pe rst ", 48471),
            ("w25pe grp ", 49704),
            ("w25pe mmp ", 51302),
            ("w25pe cls ", 52183),
            ("w25pe cnt ", 53329),
            ("w25pe all ", 56742),
        ];
        let mut prev = 0usize;
        for (needle, off) in want {
            assert_eq!(
                count(&log, needle),
                1,
                "{needle} not a singleton ({})",
                count(&log, needle)
            );
            assert!(lines[off - 1].contains(needle), "{needle} not at :{off}");
            assert!(*off > prev, "wire order broken at {needle}");
            prev = *off;
        }
        // census + teardown offsets.
        assert!(lines[101956 - 1].contains("w25pe done:"));
        assert!(lines[101955 - 1].contains("w25mc done:"));
        assert_eq!(lines.len(), 101964);
    }

    /// Every mark's field decodes verbatim.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let ini = mark_line(&log, "w25pe ini ");
        assert!(ini.contains("pid=1") && ini.contains("ppid=0") && ini.contains("par=2"));
        assert!(mark_line(&log, "w25pe szl ").contains("rc=-7"));
        assert!(mark_line(&log, "w25pe szb ").contains("rc=-7"));
        assert!(mark_line(&log, "w25pe typ ").contains("rc=-2"));
        assert!(mark_line(&log, "w25pe flg ").contains("rc=-22"));
        assert!(mark_line(&log, "w25pe pcc ").contains("rc=-22"));
        assert!(mark_line(&log, "w25pe cpb ").contains("rc=-22"));
        assert!(mark_line(&log, "w25pe gfb ").contains("rc=-9"));
        assert!(mark_line(&log, "w25pe gnp ").contains("rc=-9"));
        assert!(mark_line(&log, "w25pe swn ").contains("rc=-2"));
        let opn = mark_line(&log, "w25pe opn ");
        assert!(opn.contains("fd=3"));
        let idr = mark_line(&log, "w25pe idr ");
        assert!(idr.contains("rc=0") && ufield(idr, "id=") > 0);
        assert!(mark_line(&log, "w25pe ioc ").contains("rc=-25"));
        let cex = mark_line(&log, "w25pe cex ");
        assert!(cex.contains("fd=4") && cex.contains("cx=1"));
        let ena = mark_line(&log, "w25pe ena ");
        assert!(ufield(ena, "v1=") > 0);
        assert!(mark_line(&log, "w25pe dis ").contains("fz=1"));
        assert!(mark_line(&log, "w25pe rst ").contains("zv=0"));
        let grp = mark_line(&log, "w25pe grp ");
        assert!(grp.contains("rc=40") && grp.contains("nr=2"));
        let mmp = mark_line(&log, "w25pe mmp ");
        assert!(
            mmp.contains("doff=4096") && mmp.contains("dsz=32768") && mmp.contains("ver=0"),
            "mmp fields drifted"
        );
        let cnt = mark_line(&log, "w25pe cnt ");
        assert!(
            cnt.contains("pe=13") && cnt.contains("ioc=5") && cnt.contains("rd=5"),
            "cnt ledger drifted"
        );
        let done = mark_line(&log, "w25pe done:");
        for f in [
            "ini=1", "szl=1", "szb=1", "typ=1", "flg=1", "pcc=1", "cpb=1", "gfb=1", "gnp=1",
            "swn=1", "opn=1", "idr=1", "ioc=1", "cex=1", "ena=1", "dis=1", "rst=1", "grp=1",
            "mmp=1", "cls=1", "cnt=1", "all=1", "pe=13", "ioc=5", "rd=5",
        ] {
            assert!(done.contains(f), "done line missing {f}");
        }
    }

    /// Emit-after-check: every stage computes its verdict then
    /// `fail()` parks on a miss; `w25pe fail` cannot alias a
    /// stage needle; `all` ok=1 is reachability-guaranteed.
    #[test]
    fn emit_after_check_honest() {
        let init = read_anchor(INIT_C);
        // Every stage's emit is followed by the fail guard.
        for stage in [
            "szl", "szb", "typ", "flg", "pcc", "cpb", "gfb", "gnp", "swn", "opn", "idr", "ioc",
            "cex", "ena", "dis", "rst", "grp", "mmp",
        ] {
            assert!(
                init.contains(&format!("fail(&ln, \"{stage}\")")),
                "fail guard for {stage} missing"
            );
        }
        assert!(init.contains("v_cnt = (n_pe == 13 && n_ioc == 5 && n_rd == 5)"));
        // census needles carry the trailing space; a `w25pe
        // fail ini` line has no "w25pe ini " substring.
        let fail_probe = "w25pe fail ini";
        assert!(!fail_probe.contains("w25pe ini "));
    }

    /// The census machinery in the merged linux_leg.rs:
    /// fn-scoped statics, unguarded arms at both feed sites,
    /// the dec_field helper, the done print strictly after
    /// the previous lane's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        // 25 fn-scoped static AtomicU64 declarations.
        let mut decls = 0;
        for s in [
            "INI", "SZL", "SZB", "TYP", "FLG", "PCC", "CPB", "GFB", "GNP", "SWN", "OPN", "IDR",
            "IOC", "CEX", "ENA", "DIS", "RST", "GRP", "MMP", "CLS", "CNT", "ALL", "PE", "IO", "RD",
        ] {
            if leg.contains(&format!("static W25PE_{s}: AtomicU64")) {
                decls += 1;
            }
        }
        assert_eq!(decls, 25, "census statics census drifted");
        // Unguarded contains arms at BOTH feed sites.
        for stage in [
            "ini", "szl", "szb", "typ", "flg", "pcc", "cpb", "gfb", "gnp", "swn", "opn", "idr",
            "ioc", "cex", "ena", "dis", "rst", "grp", "mmp", "cls", "cnt", "all",
        ] {
            let needle = format!("contains(\"w25pe {stage} \")");
            assert_eq!(
                count(&leg, &needle),
                2,
                "arm {needle} not at both feed sites"
            );
        }
        assert!(count(&leg, "w25pe_dec_field(") >= 3);
        // done print strictly after w25mc's, source order.
        let mc = leg.find("w25mc done: ini=").unwrap_or(0);
        let pe = leg.find("w25pe done: ini=").unwrap_or(0);
        assert!(mc != 0 && pe > mc, "done print order broken");
    }

    /// The persona's door ledger recomputed from call sites.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25pe_pe("), 13, "pe call census drifted");
        assert_eq!(count(&init, "n_pe++"), 13);
        assert_eq!(count(&init, "n_ioc++"), 5, "ioc call census drifted");
        assert_eq!(count(&init, "n_rd++"), 5, "read census drifted");
        // The armed door literals (the TRUE values the records
        // misquote in places).
        for needle in [
            "w25pe_pe(w25pe_attr, 0, -1, 9999, 0)",                 // gfb
            "W25PE_FLAG_CLOEXEC)",                                  // cex
            "w25_ioctl((int)fd, W25PE_IOC_BOGUS, 0)",               // ioc
            "w25_ioctl((int)fd, W25PE_IOC_ID, &id)",                // idr
            "w25_mmap(0, W25PE_MMAP_PAGES * 4096, 3, 0x01, fd, 0)", // mmp main fd
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // uart.h wiring.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PE_SYS_perf_event_open",
            "298",
            "W25PE_IOC_BOGUS",
            "0x2460",
            "W25PE_IOC_ID",
            "W25PE_MMAP_PAGES",
            "W25PE_ENOTTY",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// The kernel-semantics re-derivation is committed as
    /// evidence and carries every door's verdict.
    #[test]
    fn kernel_semantics_evidence() {
        assert!(
            anchor_path(KERN_SEM).exists(),
            "kernel-semantics.txt missing"
        );
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "perf_copy_attr v6.6:12054",
            "E2BIG",
            "perf_event_alloc v6.6:11832",
            "perf_fget_light v6.6:5807",
            "v6.6:11696",
            "v6.6:9976",
            "v6.6:5931",
            "v6.6:12425",
            "v6.6:5534",
            "v6.6:6040",
            "v6.8 parity",
        ] {
            assert!(sem.contains(needle), "semantics evidence missing {needle}");
        }
    }

    /// The committed host probe re-read: every guest verdict
    /// reproduced, the extra doors honestly scoped.
    #[test]
    fn host_probe_holds() {
        let probe = read_anchor(PROBE);
        for needle in ["paranoid", "6.8.0-1061-aws"] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
        // every recorded verdict is present in the probe log.
        for tok in [
            "szl rc=-7",
            "szb rc=-7",
            "typ rc=-2",
            "flg rc=-22",
            "pcc rc=-22",
            "cpb rc=-22",
            "gfb rc=-9",
            "gnp rc=-9",
            "swn rc=-2",
            "opn",
            "idr",
            "ioc rc=-25",
            "cex",
            "ena",
            "dis",
            "rst",
            "grp rc=40",
            "mmp",
        ] {
            assert!(probe.contains(tok), "probe missing {tok}");
        }
    }

    /// The frame-pressure witness is honest: the disclosure
    /// exists in the sidecar and the fix is visible in the
    /// merged source (fn-scoped statics, not frame locals).
    #[test]
    fn frame_pressure_witness_honest() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("STACK-MARGIN") || sidecar.contains("stack"),
            "frame-pressure disclosure missing"
        );
        let leg = read_anchor(LEG_RS);
        // the census decls are `static` inside the function --
        // the disclosed fix.
        assert!(leg.contains("static W25PE_INI: AtomicU64"));
        // the witness comment documents the freeze + fix.
        assert!(
            leg.contains("frame") || leg.contains("stack"),
            "statics rationale comment missing"
        );
    }

    /// The stage_span FEATURED re-measure: committed evidence
    /// records the byte-exact sha AND the true per-segment
    /// arithmetic (see F-W25PE-REV-7 for the clause's
    /// over-measure).
    #[test]
    fn stage_span_remeasured() {
        assert!(
            anchor_path(ELF_REMEASURE).exists(),
            "elf-remeasure.txt missing"
        );
        let elf = read_anchor(ELF_REMEASURE);
        for needle in [
            "4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c",
            "87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161",
            "TOTAL = 185",
            "demand = 185 + 16 stack + 1 DDENV = 202",
            "157+17+11",
        ] {
            assert!(elf.contains(needle), "elf evidence missing {needle}");
        }
        // The armed literal exists in the loader.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1397): limit: 4091->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("Re-aim (w25-perf-event"));
    }

    /// Pack determinism re-derived byte-exact.
    #[test]
    fn pack_determinism() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in [
            "7289eae5d394a18460ca34e613dd1336723c2884136fbd9eaf1a558b9ad03b98",
            "e98cc6ea825c34ae171b069c4d9ae97183c0152b6b3d380b289d458b450047e8",
        ] {
            assert!(audit.contains(needle), "pack sha missing {needle}");
        }
        assert!(anchor_path("tools/linux-guest/pack-w25-perf-event-initramfs.sh").exists());
    }

    /// nr-298 firsts: zero callers in the lane's merge base.
    #[test]
    fn novelty_firsts_re_derived() {
        let base = git_out(&[
            "grep",
            "-l",
            "perf_event_open",
            "2801ec3245435e0f3655e338297de38d777bbfdd",
        ]);
        assert!(
            base.trim().is_empty(),
            "base tree already had perf_event_open callers: {base}"
        );
        let uart = read_anchor(UART_H);
        assert!(uart.contains("298"));
    }

    /// The impl lane's own bookkeeping landed.
    #[test]
    fn lane_bookkeeping_intact() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_perf_event\"",
            "\"| w25-perf-event |\"",
            "pub mod r_w25_perf_event;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-perf-event |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-perf-event/**/*.log",
            "!kernel/logs/w25-perf-event/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        assert!(anchor_path(LANE_SIDECAR).exists());
        assert!(anchor_path(LANE_DOC).exists());
        assert!(anchor_path(IMPL_PIN).exists());
    }

    /// The paired-suite records for this review exist and
    /// classify the comm diff.
    #[test]
    fn suite_records_hold() {
        for f in [
            "paired-suite-base.log",
            "paired-suite-head.log",
            "failed-base.txt",
            "failed-head.txt",
            "headonly-comm.txt",
            "evidence-slices.log",
            "source-audit.log",
            "kernel-semantics.txt",
            "elf-remeasure.txt",
        ] {
            assert!(
                anchor_path(&format!("{EVID_DIR}/{f}")).exists(),
                "evidence missing {f}"
            );
        }
        // The lane's own committed comm exists.
        assert!(anchor_path("kernel/logs/w25-perf-event/headonly-comm.txt").exists());
    }

    /// This review lane's own bookkeeping.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_perf_event\"",
            "\"| w25-perf-event-rev |\"",
            "pub mod r_rev_w25_perf_event;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing rev admit {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let imp = tracker.find("| w25-perf-event |").unwrap();
        let rev = tracker.find("| w25-perf-event-rev |").unwrap();
        assert!(imp < rev, "rev row must follow impl row");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-perf-event/**/*.log",
            "!kernel/logs/rev-w25-perf-event/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_perf_event;"));
        assert!(successor_admits("| w25-perf-event-rev |"));
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25PE-REV-1 (nn): `typ` literal falsified. Doc :53 +
    /// sidecar :117 record "attr.type 0x7fffffff"; the persona
    /// arms `0xdeadbeef` (init.c:278). Same door (idr miss ->
    /// -ENOENT, wire -2 unaffected). FIXED: both surfaces name
    /// the real armed literal.
    #[test]
    fn defect_n_w25pe_rev1_typ_literal() {
        let doc = read_anchor(LANE_DOC);
        let typ = doc.lines().find(|l| l.contains("`typ`")).unwrap_or("");
        assert!(
            typ.contains("0xdeadbeef"),
            "F-W25PE-REV-1 unhealed: doc typ literal still falsified"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("typ  -- attr.type").unwrap_or(0);
        let window = &sidecar[at..sidecar.len().min(at + 160)];
        assert!(
            window.contains("0xdeadbeef"),
            "F-W25PE-REV-1 unhealed: sidecar typ literal still falsified"
        );
    }

    /// F-W25PE-REV-2 (nn): `gfb` literal falsified. Doc :59 +
    /// sidecar record `group_fd 77`; the persona passes `9999`
    /// (:335). Same door, same -9 on the wire. FIXED: the
    /// surfaces name `9999`.
    #[test]
    fn defect_n_w25pe_rev2_gfb_literal() {
        let doc = read_anchor(LANE_DOC);
        let gfb = doc.lines().find(|l| l.contains("`gfb`")).unwrap_or("");
        assert!(
            gfb.contains("9999"),
            "F-W25PE-REV-2 unhealed: doc gfb literal still falsified"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("gfb  --").unwrap_or(0);
        let window = &sidecar[at..sidecar.len().min(at + 200)];
        assert!(
            window.contains("9999"),
            "F-W25PE-REV-2 unhealed: sidecar gfb literal still falsified"
        );
    }

    /// F-W25PE-REV-3 (nn): the "bad-fd ioctl -> -EBADF folded
    /// into the same stage's own checked calls" claims a call
    /// that does not exist in the persona (5 ioctls ship = the
    /// wire's ioc=5; a folded sixth would read 6). Carried on
    /// doc, sidecar, and the TRACK-U row. FIXED: the surfaces
    /// drop the phantom call (or attribute it to the probe,
    /// where iocg rc=-9 actually lives).
    #[test]
    fn defect_n_w25pe_rev3_ioc_badfd_phantom() {
        let doc = read_anchor(LANE_DOC);
        let at = doc.find("`ioc`").unwrap_or(0);
        let window = &doc[at..doc.len().min(at + 320)];
        assert!(
            !window.contains("bad-fd ioctl"),
            "F-W25PE-REV-3 unhealed: doc still claims the phantom ioctl"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("ioc  --").unwrap_or(0);
        let window = &sidecar[at..sidecar.len().min(at + 320)];
        assert!(
            !window.contains("bad-fd ioctl"),
            "F-W25PE-REV-3 unhealed: sidecar still claims the phantom ioctl"
        );
        let tracker = read_anchor(TRACKER);
        let at = tracker.find("| w25-perf-event |").unwrap_or(0);
        let row = &tracker[at..tracker.len().min(at + 9000)];
        assert!(
            !row.contains("bad-fd ioctl"),
            "F-W25PE-REV-3 unhealed: TRACK-U row still claims the phantom ioctl"
        );
    }

    /// F-W25PE-REV-4 (nn): the pe=13 decomposition invents a
    /// "grp straggler" and omits `cex`. The real 13th
    /// `w25pe_pe(` call is cex's PERF_FLAG_FD_CLOEXEC open at
    /// init.c:427. Carried on doc :87, sidecar :157, and the
    /// impl pin's own comment (:286-288). FIXED: the
    /// decompositions name cex (and drop the straggler).
    #[test]
    fn defect_n_w25pe_rev4_cnt_straggler() {
        let doc = read_anchor(LANE_DOC);
        let at = doc.find("`cnt`").unwrap_or(0);
        let window = &doc[at..doc.len().min(at + 400)];
        assert!(
            window.contains("cex") && !window.contains("straggler"),
            "F-W25PE-REV-4 unhealed: doc cnt decomposition still invents the straggler"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("grp  --").unwrap_or(0);
        let window = &sidecar[at..sidecar.len().min(at + 700)];
        assert!(
            !window.contains("straggler"),
            "F-W25PE-REV-4 unhealed: sidecar still invents the straggler"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("straggler"),
            "F-W25PE-REV-4 unhealed: impl pin comment still invents the straggler"
        );
    }

    /// F-W25PE-REV-5 (nn): "9 tests" miscounts the committed
    /// pins. Doc :153 + the TRACK-U row record 9; the pin file
    /// carries 8 `#[test]`s and the sidecar itself says 8.
    /// F-W25BWP-REV-4 class. FIXED: both surfaces record 8.
    #[test]
    fn defect_n_w25pe_rev5_test_count() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("r_w25_perf_event.rs` (9 tests)"),
            "F-W25PE-REV-5 unhealed: doc still miscounts the pins"
        );
        let tracker = read_anchor(TRACKER);
        let at = tracker.find("| w25-perf-event |").unwrap_or(0);
        let row = &tracker[at..tracker.len().min(at + 9000)];
        assert!(
            row.contains("8 tests") && !row.contains("9 tests"),
            "F-W25PE-REV-5 unhealed: TRACK-U row still miscounts the pins"
        );
    }

    /// F-W25PE-REV-6 (nn): the sidecar maps `mmp` "on the
    /// leader fd". The code mmaps the MAIN fd (:565) after
    /// the leader `gl` was already closed in-stage (:538);
    /// the lane doc itself says "counter fd" (:81). FIXED:
    /// the sidecar names the real fd.
    #[test]
    fn defect_n_w25pe_rev6_mmp_fd() {
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar.find("mmp  --").unwrap_or(0);
        let window = &sidecar[at..sidecar.len().min(at + 400)];
        assert!(
            !window.contains("leader fd"),
            "F-W25PE-REV-6 unhealed: sidecar still maps mmp on the leader fd"
        );
        assert!(
            window.contains("main fd") || window.contains("counter fd"),
            "F-W25PE-REV-6 unhealed: sidecar does not name the real mmap fd"
        );
    }

    /// F-W25PE-REV-7 (nn): the stage_span clause over-measures
    /// by one page. The clause + doc + sidecar + TRACK-U all
    /// record "186 PT_LOAD pages (157+18+11) = demand 203" and
    /// "second LOAD 17 -> 18". The ELF is sha-byte-exact
    /// (`4ae386ad..` reproduced at `1a721ca83`), but under
    /// elf_load_pages' own arithmetic the same bytes measure
    /// 185 (157+17+11) = demand 202: LOAD2 grew +320 bytes
    /// inside its existing 17-page span (17 -> 17), and the
    /// real growth is LOAD1's +2 (155 -> 157). Armed
    /// `limit: 4091` sits one slot above the true minimum
    /// 4090 -- inside the fence, over-covering the real
    /// demand, so the production byte is safe; only the
    /// derivation record is falsified. Mirror of
    /// F-W25FA-REV-1 (critical there because it under-armed).
    /// FIXED: the clause records the true measure (and the
    /// downstream surfaces agree).
    #[test]
    fn defect_n_w25pe_rev7_stage_span_overmeasure() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("Re-aim (w25-perf-event"),
            "F-7 premise gone: lane clause missing"
        );
        // FIXED: the true decomposition is recorded.
        assert!(
            loader.contains("157+17+11") && loader.contains("demand 202"),
            "F-W25PE-REV-7 unhealed: loader clause still records 186/203"
        );
        assert!(
            !loader.contains("157+18+11"),
            "F-W25PE-REV-7 unhealed: falsified decomposition still recorded"
        );
        let tracker = read_anchor(TRACKER);
        let at = tracker.find("| w25-perf-event |").unwrap_or(0);
        let row = &tracker[at..tracker.len().min(at + 9000)];
        assert!(
            !row.contains("157+18+11"),
            "F-W25PE-REV-7 unhealed: TRACK-U row still records the falsified decomposition"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("157+18+11"),
            "F-W25PE-REV-7 unhealed: doc still records the falsified decomposition"
        );
    }
}
