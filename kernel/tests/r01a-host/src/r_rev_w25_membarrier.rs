//! Lane `rev-w25-membarrier`: the hostile independent
//! review of `feat/w25-membarrier` (merged at `4588e2cac`
//! onto `wave1/integration`; merge parents `d92f5989c`
//! integration / `f2aacaffa` lane tip; integrator heal
//! `14f74b26f` re-aimed the ambient cascade and is the
//! review tree tip; doc `docs/tracku/W25_MEMBARRIER.md`;
//! carrier `kernel/logs/w25-membarrier/carrier-release.
//! host-smp2-m768.log`). Review tree: merged tip
//! `14f74b26f`.
//!
//! Review-only: this file, the lib.rs sorted MODS insert +
//! the pair-adjacent ROWS insert + the END decl, the TRACK-U
//! END row, `docs/tracku/reviews/w25-membarrier.md`, the
//! `kernel/logs/rev-w25-membarrier/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-membarrier.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/2nn** (see
//! `docs/tracku/reviews/w25-membarrier.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `4588e2cac` parents `d92f5989c` +
//!   `f2aacaffa`; merge-side window `d92f5989c..4588e2cac`
//!   = exactly 19 files (all lane surfaces); zero
//!   kernel/src/shared/libveridian/pm +
//!   vmm_smoke/init/tools bytes in both windows;
//! - carrier identity byte-exact: the committed log is
//!   107,274 lines, sha256
//!   `9928d5830572f58f4d745edce107399eae39aca16dd5ccdc4f271bfc44fac783`,
//!   identical to the `.cmd.txt`'s `iter1_log_sha256`;
//!   `iter1_terminal_marker=observed`, `marker_misses=0`,
//!   `exit_status=0`, smp=2 m=768;
//! - all twenty-eight counted marks singletons at their
//!   recorded offsets in order (ini :32942 -> all :61776 ->
//!   `w25mb done:` :107266 -> teardown :107274), every
//!   field decode verbatim (qry m=1023 cp=1023; the -22
//!   refusal set ufl/unk+nb/mlt/glf/pxf/rqf/grf; the
//!   -EPERM trio pxp/sxp/rqp -1; the 0-success set
//!   glb/gxp/rge/gxe/rpe/pxe/rsc/sxs/rrs/rqx; rqc rc=0
//!   bc=0; grg 340; ord crt=374 it=128 forb=0; cls u=3;
//!   cnt mb=155 it=128 thr=1; all 26-field ok=1); zero
//!   `w25mb fail ` occurrences; the three `w25xz` hush
//!   marks clean at :30197/:31112/:31884 uncounted;
//! - census machinery: `w25mb_dec_field` :11375 + 31
//!   counter decls :14561-14591 + 28 unguarded
//!   `contains("w25mb <stage> ")` arms at BOTH the THR-line
//!   drain and the tail-flush mirror + the mb/it/thr
//!   dec_field parses x2 + `w25mb done:` print :30813
//!   strictly after `w25cf done:` :30743;
//! - persona wiring: 28 `w25mb_mb(` call sites == 27 fixed
//!   doors + 1 litmus-loop site (`mb=155` = 27 + 128);
//!   emit-after-check everywhere; `all` re-derives every
//!   v_* verdict; the clone = CLONE_VM|FS|FILES|SIGHAND|
//!   SYSVSEM|THREAD|PARENT_SETTID|CHILD_CLEARTID with the
//!   two-phase CAS ctid publish and the shared-mm futex
//!   rendezvous; every -EPERM probe precedes its REGISTER
//!   door in wire order;
//! - kernel semantics vs v6.6 kernel/sched/membarrier.c:
//!   flags!=0 -> -EINVAL except RSEQ (FLAG_CPU only);
//!   flags==0 -> cpu_id forced -1; GLOBAL_EXPEDITED carries
//!   NO READY gate -> 0 unregistered (the real-kernel
//!   correction vs the man page's -EPERM shape is TRUE);
//!   private doors gate per-family READY bits -> -EPERM;
//!   bad/offline cpu_id -> goto out -> silent 0;
//!   GET_REGISTRATIONS masks to the REGISTER_* bits
//!   (4|16|64|256 = 340); SYNC_CORE skips the
//!   mm_users==1/UP early return;
//! - stage_span: armed `base: 3840` / `limit: 4085` covers
//!   the true merged-tip demand 197 exactly
//!   (3888+197=4085). BOTH clause shas reproduce
//!   byte-exact on their own trees: merged tip builds
//!   `2ca05d26..` (180 PT_LOAD 152+17+11 = demand 197) and
//!   merge-P1 `d92f5989c` builds `22c154eb..` (178 PT_LOAD
//!   150+17+11 = demand 195 -> prior armed 4083) -- the
//!   graft is honest on both trees;
//! - host-kernel probe on this box's 6.8.0-1061-aws:
//!   30/30 MATCH field-for-field with the guest wire;
//! - nr-324 firstness: `git grep -i membarrier` on
//!   merge-P1 = 6 hits, all HDRINST build-log lines;
//! - pack determinism: init sha256 `e5a8a782..` + cpio
//!   `a12006b9..` reproduce byte-exact on the merged tip.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! or integrator graft lands):
//! - F-W25MB-REV-1 (nn): the `rqc` bad-cpu record rides
//!   the mm_users==1 early return -- the named `goto out`
//!   no-op path is never exercised (both FLAG_CPU calls
//!   precede the clone; the host probe is single-threaded;
//!   the wire is consistent with either mechanism);
//! - F-W25MB-REV-2 (nn): uart.h:18 records
//!   "GET_REGISTRATIONS joined the uapi at 6.4" -- the
//!   uapi commit 544a4f2ecd45 shipped in v6.3.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.cmd.txt";
    const HOST_PROBE: &str = "kernel/logs/w25-membarrier/host-probe.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-membarrier.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-membarrier.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-membarrier.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_C: &str = "tools/linux-guest/src/w25-membarrier-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-membarrier-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-membarrier-initramfs.sh";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_membarrier.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMBARRIER.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The carrier log's exact mark offset (line number,
    /// 1-based).
    fn log_line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("log missing {needle}"))
    }

    /// Merge identity: parents, the 19-file merge window,
    /// zero production-surface bytes in both windows.
    #[test]
    fn merge_identity_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["4588e2cac", "d92f5989c", "f2aacaffa", "14f74b26f"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let stat = read_anchor("kernel/logs/rev-w25-membarrier/scope.diffstat");
        assert!(
            stat.contains("19 files changed"),
            "merge window file count drifted"
        );
        for needle in [
            "kernel/src+shared+libveridian+pm bytes:",
            "lane-window prod bytes:",
        ] {
            assert!(stat.contains(needle), "scope.diffstat missing {needle}");
        }
        // Both windows carry zero production bytes: the two
        // prod-bytes sections each print a bare `0` line.
        let bare_zeros = stat.lines().filter(|l| *l == "0").count();
        assert!(bare_zeros >= 2, "production bytes nonzero in a window");
    }

    /// Carrier identity: sha256 + line count + cmd.txt
    /// bindings verbatim.
    #[test]
    fn carrier_identity() {
        let text = read_anchor(LOG);
        assert_eq!(text.lines().count(), 107_274, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=9928d5830572f58f4d745edce107399eae39aca16dd5ccdc4f271bfc44fac783",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=2",
            "-smp 2",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
    }

    /// Wire order + field-exactness: every mark a singleton
    /// at its recorded offset, in order.
    #[test]
    fn wire_order_and_fields() {
        let text = read_anchor(LOG);
        let marks: [(&str, usize); 28] = [
            ("w25mb ini ", 32942),
            ("w25mb qry ", 34043),
            ("w25mb ufl ", 34969),
            ("w25mb unk ", 36049),
            ("w25mb mlt ", 36975),
            ("w25mb glb ", 37966),
            ("w25mb glf ", 38892),
            ("w25mb gxp ", 39774),
            ("w25mb rge ", 40655),
            ("w25mb gxe ", 41537),
            ("w25mb pxf ", 42462),
            ("w25mb pxp ", 43366),
            ("w25mb rpe ", 44248),
            ("w25mb pxe ", 45129),
            ("w25mb sxp ", 46033),
            ("w25mb rsc ", 46915),
            ("w25mb sxs ", 47796),
            ("w25mb rqp ", 48700),
            ("w25mb rrs ", 49581),
            ("w25mb rqx ", 50463),
            ("w25mb rqf ", 51389),
            ("w25mb rqc ", 52380),
            ("w25mb grg ", 53306),
            ("w25mb grf ", 54232),
            ("w25mb ord ", 55499),
            ("w25mb cls ", 56358),
            ("w25mb cnt ", 57570),
            ("w25mb all ", 61776),
        ];
        let mut prev = 0usize;
        for (m, off) in marks {
            assert_eq!(count(&text, m), 1, "mark {m} not a singleton");
            let at = log_line_no(&text, m);
            assert_eq!(at, off, "mark {m} at {at}, recorded {off}");
            assert!(at > prev, "mark {m} out of order");
            prev = at;
        }
        assert_eq!(
            count(&text, "w25mb fail "),
            0,
            "w25mb fail occurrences on wire"
        );
        for needle in [
            "w25mb ini pid=1 ppid=0 ok=1",
            "w25mb qry m=1023 cp=1023 ok=1",
            "w25mb ufl rc=-22 ok=1",
            "w25mb unk rc=-22 nb=-22 ok=1",
            "w25mb mlt rc=-22 ok=1",
            "w25mb glb rc=0 cp=0 ok=1",
            "w25mb glf rc=-22 ok=1",
            "w25mb gxp rc=0 ok=1",
            "w25mb rge rc=0 ok=1",
            "w25mb gxe rc=0 ok=1",
            "w25mb pxf rc=-22 ok=1",
            "w25mb pxp rc=-1 ok=1",
            "w25mb rpe rc=0 ok=1",
            "w25mb pxe rc=0 ok=1",
            "w25mb sxp rc=-1 ok=1",
            "w25mb rsc rc=0 ok=1",
            "w25mb sxs rc=0 ok=1",
            "w25mb rqp rc=-1 ok=1",
            "w25mb rrs rc=0 ok=1",
            "w25mb rqx rc=0 ok=1",
            "w25mb rqf rc=-22 ok=1",
            "w25mb rqc rc=0 bc=0 ok=1",
            "w25mb grg rc=340 ok=1",
            "w25mb grf rc=-22 ok=1",
            "w25mb ord crt=374 it=128 forb=0 ok=1",
            "w25mb cls u=3 ok=1",
            "w25mb cnt mb=155 it=128 thr=1 ok=1",
            "w25mb all ini=1 qry=1 ufl=1 unk=1 mlt=1 glb=1 glf=1 gxp=1 rge=1 gxe=1 pxf=1 pxp=1 rpe=1 pxe=1 sxp=1 rsc=1 sxs=1 rqp=1 rrs=1 rqx=1 rqf=1 rqc=1 grg=1 grf=1 ord=1 cls=1 ok=1",
            "w25mb done: ini=1 qry=1 ufl=1 unk=1 mlt=1 glb=1 glf=1 gxp=1 rge=1 gxe=1 pxf=1 pxp=1 rpe=1 pxe=1 sxp=1 rsc=1 sxs=1 rqp=1 rrs=1 rqx=1 rqf=1 rqc=1 grg=1 grf=1 ord=1 cls=1 cnt=1 all=1 mb=155 it=128 thr=1",
        ] {
            assert!(text.contains(needle), "wire missing {needle}");
        }
        // The three w25xz hush marks ride clean and uncounted.
        for needle in [
            "w25xz printk-mute rc=1",
            "w25xz echo-off n/a",
            "w25xz mounts=0",
        ] {
            assert_eq!(count(&text, needle), 1, "hush mark {needle} drifted");
        }
        // Census tail position: w25mb done after w25cf done.
        let cf_done = log_line_no(&text, "w25cf done:");
        let mb_done = log_line_no(&text, "w25mb done:");
        assert!(mb_done > cf_done, "w25mb census precedes w25cf");
    }

    /// Census machinery on the merged tip: dec_field, decls,
    /// dual-site arms, ledger parses, done-print ordering.
    #[test]
    fn census_machinery() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("fn w25mb_dec_field"),
            "w25mb_dec_field missing"
        );
        for stage in [
            "ini", "qry", "ufl", "unk", "mlt", "glb", "glf", "gxp", "rge", "gxe", "pxf", "pxp",
            "rpe", "pxe", "sxp", "rsc", "sxs", "rqp", "rrs", "rqx", "rqf", "rqc", "grg", "grf",
            "ord", "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25mb {stage} \")");
            assert_eq!(
                count(&leg, &arm),
                2,
                "arm w25mb {stage} not at both census sites"
            );
        }
        for fld in [" mb=", " it=", " thr="] {
            assert_eq!(
                count(&leg, &format!("w25mb_dec_field(uart.line(n), \"{fld}\")"))
                    + count(
                        &leg,
                        &format!("w25mb_dec_field(uart.line(uart.pending()), \"{fld}\")")
                    ),
                2,
                "w25mb {fld} dec_field sites"
            );
        }
        let cf_pos = leg.find("w25cf done:").expect("w25cf done print missing");
        let mb_pos = leg.find("w25mb done:").expect("w25mb done print missing");
        assert!(mb_pos > cf_pos, "w25mb done print precedes w25cf");
    }

    /// Persona wiring: the 28-call-site ledger == mb=155;
    /// emit-after-check; the clone machinery literals.
    #[test]
    fn persona_call_sites_and_emit_order() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25mb_mb("), 28, "mb call sites");
        // 27 fixed + 1 litmus-loop site => 27 + 128 = 155.
        assert!(
            init.contains("n_mb == (unsigned long)(27 + W25MB_ITER)"),
            "cnt ledger premise missing"
        );
        assert!(init.contains("it == W25MB_ITER"), "it ledger missing");
        assert!(init.contains("thr"), "thr ledger missing");
        // Emit-after-check: every stage mark's flush lands
        // after its verdict computation; the abort line is a
        // distinct `w25mb fail <stage>` (alias-impossible).
        let mut checked = 0;
        for block in init.split("w25_ln_flush(&ln)") {
            if block.contains("veridian-ldd guest: w25mb ") && block.contains("v_") {
                checked += 1;
            }
        }
        assert!(checked >= 28, "emit-after-check coverage {checked} < 28");
        assert!(
            init.contains("w25mb fail"),
            "abort line missing (alias-impossible discipline)"
        );
        // The clone machinery: CLONE_VM thread + PARENT_SETTID
        // + CHILD_CLEARTID + two-phase CAS + futex rendezvous.
        for needle in [
            "W25_CLONE_VM",
            "W25_CLONE_THREAD",
            "W25_CLONE_PARENT_SETTID",
            "W25_CLONE_CHILD_CLEARTID",
            "__sync_val_compare_and_swap(&w25mb_ctid, -1,",
            "W25_FUTEX_WAKE_PRIVATE",
            "W25_FUTEX_WAIT_PRIVATE",
            "w25mb_dispatch",
            "forb",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every -EPERM probe precedes its REGISTER door in
        // source order (pxp<rpe, sxp<rsc, rqp<rrs).
        let pos = |n: &str| init.find(n).unwrap_or_else(|| panic!("{n} missing"));
        assert!(pos("W25MB_CMD_PEXP, 0, 0") < pos("W25MB_CMD_RPEXP, 0, 0"));
        assert!(pos("W25MB_CMD_PSC, 0, 0") < pos("W25MB_CMD_RPSC, 0, 0"));
        assert!(pos("W25MB_CMD_RSEQ, 0, 0") < pos("W25MB_CMD_RRSEQ, 0, 0"));
        // Door table real: nr 324 + the ten cmds + FLAG_CPU +
        // errno literals.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MB_SYS_membarrier 324",
            "W25MB_CMD_QUERY",
            "W25MB_CMD_GLOBAL",
            "W25MB_CMD_GEXP",
            "W25MB_CMD_RGEXP",
            "W25MB_CMD_PEXP",
            "W25MB_CMD_RPEXP",
            "W25MB_CMD_PSC",
            "W25MB_CMD_RPSC",
            "W25MB_CMD_RSEQ",
            "W25MB_CMD_RRSEQ",
            "W25MB_CMD_GETREG",
            "W25MB_FLAG_CPU",
            "W25MB_EPERM  1",
            "W25MB_EINVAL 22",
            "static long w25mb_mb(int cmd",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // cnt emit names the three ledgers.
        for needle in ["mb=", "it=", "thr="] {
            assert!(init.contains(needle), "cnt emit missing {needle}");
        }
    }

    /// The kernel-semantics pins the doc corrects on: the
    /// v6.6 dispatch's REAL shape is recorded in the persona
    /// + door header (unregistered GLOBAL_EXPEDITED -> 0;
    /// the private family's -EPERM gate; cpu_id silently
    /// ignored without FLAG_CPU; bad-cpu -> silent 0).
    #[test]
    fn kernel_semantics_recorded() {
        let uart = read_anchor(UART_H);
        for needle in ["NO registration gate", "REGISTER_*", "cpu_id"] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let init = read_anchor(INIT_C);
        // The unregistered-GLOBAL_EXPEDITED -> 0 stage exists
        // and asserts rc==0 (the real-kernel correction).
        assert!(init.contains("W25MB_CMD_GEXP, 0, 0"), "GEXP door missing");
        // The -EPERM probes precede the REGISTER doors (the
        // wire order pins in wire_order_and_fields).
        let doc = read_anchor(LANE_DOC);
        for needle in ["GLOBAL_EXPEDITED", "no READY", "-EPERM", "silent"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// stage_span: the armed cell covers the true demand on
    /// the merged tip and BOTH clause shas are recorded in
    /// loader.rs and reproduced in the evidence file.
    #[test]
    fn stage_span_dual_sha_honest() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-membarrier, FEATURED re-measure)",
            "180 PT_LOAD",
            "152+17+11",
            "demand 197",
            "2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1385): limit: 4085->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let meas = read_anchor("kernel/logs/rev-w25-membarrier/elf-remeasure.txt");
        for needle in [
            "2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1",
            "22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8",
            "demand = 180+16+1 = 197",
            "PT_LOAD: 178",
        ] {
            assert!(meas.contains(needle), "elf-remeasure missing {needle}");
        }
    }

    /// Host-kernel probe: the lane's own probe file is
    /// committed and all 30 doors MATCH.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(HOST_PROBE);
        assert_eq!(count(&probe, "MATCH"), 30, "probe MATCH count drifted");
        for needle in [
            "qry   rc=1023",
            "gxp   rc=0",
            "pxp   rc=-1",
            "rqc0  rc=0",
            "rqcb  rc=0",
            "rqcn  rc=0",
            "grg   rc=340",
        ] {
            assert!(probe.contains(needle), "host probe missing {needle}");
        }
    }

    /// nr-324 firstness: the evidence file records the
    /// merge-P1 grep result (6 hits, all HDRINST).
    #[test]
    fn firstness_recorded() {
        let f = read_anchor("kernel/logs/rev-w25-membarrier/firstness.txt");
        for needle in ["HDRINST", "membarrier", "First claim stands"] {
            assert!(f.contains(needle), "firstness.txt missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("first membarrier"),
            "lane doc first claim missing"
        );
    }

    /// Lane bookkeeping intact at merged tip: END row, x3
    /// admits, gitignore negations, sidecar present, impl
    /// pin count, US-ASCII surfaces.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-membarrier |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w25_membarrier\""), "MODS admit missing");
        assert!(lib.contains("\"| w25-membarrier |\""), "ROWS admit missing");
        assert!(
            lib.contains("pub mod r_w25_membarrier;"),
            "END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-membarrier/**/*.log",
            "!kernel/logs/w25-membarrier/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar missing");
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
        for path in [LANE_DOC, INIT_C, UART_H, IMPL_PIN, PACK_SH] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_membarrier;"));
        assert!(successor_admits("| w25-membarrier |"));
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
    }

    /// Review bookkeeping: this lane's own surfaces are
    /// admitted (doc, MODS/ROWS/END decl, gitignore,
    /// sidecar, evidence dir, TRACK-U -rev row).
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-membarrier-rev |"),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w25_membarrier\""),
            "rev MODS admit missing"
        );
        assert!(
            lib.contains("\"| w25-membarrier-rev |\""),
            "rev ROWS admit missing"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_membarrier;"),
            "rev END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-membarrier/**/*.log",
            "!kernel/logs/rev-w25-membarrier/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(REV_SIDECAR).exists(), "rev sidecar missing");
        for f in [
            "kernel/logs/rev-w25-membarrier/scope.diffstat",
            "kernel/logs/rev-w25-membarrier/wire-slices.txt",
            "kernel/logs/rev-w25-membarrier/call-sites.txt",
            "kernel/logs/rev-w25-membarrier/kernel-semantics.txt",
            "kernel/logs/rev-w25-membarrier/elf-remeasure.txt",
            "kernel/logs/rev-w25-membarrier/pack-rerun.txt",
            "kernel/logs/rev-w25-membarrier/firstness.txt",
            "kernel/logs/rev-w25-membarrier/suite-comm.txt",
        ] {
            assert!(anchor_path(f).exists(), "evidence {f} missing");
        }
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_membarrier.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    /// Paired-suite records: both legs' FAILED lists exist,
    /// the comm file carries the head-only decomposition,
    /// and no w25mb-caused failure appears.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/rev-w25-membarrier/base-failed.txt");
        assert!(!base.trim().is_empty(), "base FAILED list empty");
        let head = read_anchor("kernel/logs/rev-w25-membarrier/head-failed.txt");
        assert!(!head.trim().is_empty(), "head FAILED list empty");
        assert!(
            !head.contains("r_w25_membarrier::"),
            "w25mb impl pin red at head"
        );
        let comm = read_anchor("kernel/logs/rev-w25-membarrier/suite-comm.txt");
        assert!(comm.contains("head-only"), "comm missing head-only section");
        for needle in [
            "defect_n_w25mb_rev1_flag_cpu_early_return_shadow",
            "defect_n_w25mb_rev2_getreg_uapi_version",
        ] {
            assert!(comm.contains(needle), "comm missing defect pin {needle}");
        }
        assert!(
            comm.contains("ZERO w25mb-caused"),
            "comm missing the no-w25mb-caused verdict"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25MB-REV-1 (nn): the `rqc` record names the
    /// bad-cpu `goto out` no-op path, but both FLAG_CPU
    /// calls (init.c :544/:546) precede the `ord` clone
    /// (:606) so `mm_users==1` and the
    /// `flags != MEMBARRIER_FLAG_SYNC_CORE && (mm_users==1
    /// || num_online_cpus()==1)` early return answers 0
    /// before cpu_id is consulted; the host probe is
    /// single-threaded on the same shadow. The wire's bc=0
    /// is consistent with either mechanism -- the cpu_id
    /// gate is unexercised. FIXED: the record qualifies the
    /// mechanism (the observed 0 via the single-mm early
    /// return; cpu_id path unexercised) or the persona
    /// re-stages a FLAG_CPU call inside the clone-live
    /// window.
    #[test]
    fn defect_n_w25mb_rev1_flag_cpu_early_return_shadow() {
        // Premise: the two FLAG_CPU calls precede the clone.
        let init = read_anchor(INIT_C);
        init.find("W25MB_FLAG_CPU, 0)")
            .expect("rqc self-cpu call missing");
        let bad_call = init
            .find("W25MB_FLAG_CPU, 9999)")
            .expect("rqc bad-cpu call missing");
        let clone_at = init
            .find("w25_clone(W25_CLONE_VM")
            .expect("clone site missing");
        let join_at = init
            .find("w25_munmap((unsigned long)stk")
            .expect("join site missing");
        // Premise: the calls and the clone/join sites exist.
        // (Ordering is the defect state, not the premise --
        // a corr fix may restage the calls inside the
        // clone-live window.)
        // FIXED state (either arm):
        //  a) the bad-cpu FLAG_CPU call inside the clone-live
        //     window (clone < call < munmap-join) exercises
        //     the cpu_id path under mm_users==2;
        //  b) the record qualifies the observed mechanism.
        let restaged = bad_call > clone_at && bad_call < join_at;
        let doc = read_anchor(LANE_DOC);
        let qualified = doc.contains("mm_users")
            || doc.contains("single-mm early return")
            || doc.contains("cpu_id gate is unexercised")
            || doc.contains("cpu_id path is unexercised");
        assert!(
            restaged || qualified,
            "F-W25MB-REV-1 unhealed: rqc's bc=0 still attributes the cpu_id no-op the early return shadows"
        );
    }

    /// F-W25MB-REV-2 (nn): uart.h:18 records
    /// "GET_REGISTRATIONS (bit 9) joined the uapi at 6.4" --
    /// the uapi commit 544a4f2ecd45 (sched/membarrier:
    /// Introduce MEMBARRIER_CMD_GET_REGISTRATIONS) shipped
    /// in v6.3 (kernelnewbies Linux_6.3 changelog). FIXED:
    /// the comment names the correct version.
    #[test]
    fn defect_n_w25mb_rev2_getreg_uapi_version() {
        let uart = read_anchor(UART_H);
        // Premise: the provenance comment exists at all.
        assert!(
            uart.contains("GET_REGISTRATIONS (bit 9) joined the uapi"),
            "premise gone: provenance comment removed entirely"
        );
        assert!(
            !uart.contains("joined the uapi at 6.4"),
            "F-W25MB-REV-2 unhealed: GET_REGISTRATIONS still dated 6.4 (real: 6.3)"
        );
    }
}
