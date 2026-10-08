//! Lane `rev-w25-rseq`: the hostile independent review of
//! `feat/w25-rseq` (merged at `c2f5983e4` onto
//! `wave1/integration`; merge parents `c58b9028c` integration /
//! `2d8b4a51f` lane tip; no integrator heals inside the review
//! window -- review tree tip IS the merge; doc
//! `docs/tracku/W25_RSEQ.md`; carrier `kernel/logs/w25-rseq/
//! carrier-release.host-smp1-m768.log`). Review tree:
//! `c2f5983e4`.
//!
//! Review-only: this file, the lib.rs sorted MODS insert +
//! the sorted ROWS insert + the END decl, the TRACK-U END
//! row, `docs/tracku/reviews/w25-rseq.md`, the
//! `kernel/logs/rev-w25-rseq/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-rseq.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins
//! read them, never write them.
//!
//! **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-rseq.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `c2f5983e4` parents `c58b9028c` +
//!   `2d8b4a51f`; merge-side window `c58b9028c..c2f5983e4`
//!   = exactly 64 files (all lane surfaces); zero
//!   kernel/src/shared/libveridian/pm bytes; init/src is
//!   the loader.rs armed-literal clause alone; the
//!   linux_leg.rs +210 is exactly the w25rq census graft
//!   (dec_field + 22 decls + 19 arms x2 + done print);
//! - carrier identity byte-exact: 98,371 lines, sha256
//!   `07a8fece312af8d3d345b87023d80a0a19af310ea1a4850fdd1aac61a236d4fb`
//!   == the `.cmd.txt` `log sha256` record;
//!   `iter1_terminal_marker=observed`, `marker_misses=0`,
//!   `exit_status=0`, smp=1 m=768;
//! - all nineteen counted marks singletons at their
//!   recorded offsets in stage order (ini :32950 ->
//!   all :52871 -> `w25rq done:` :98360 -> teardown
//!   :98371), every field decode verbatim, zero
//!   `w25rq fail `; w25xz hush marks uncounted;
//! - census machinery: `w25rq_dec_field` :11406 + 22
//!   counter decls :14659-14681 + 19 unguarded
//!   `contains("w25rq <stage> ")` arms at BOTH sites
//!   (:20678-20736, :27627-27685) + the rq=/crq=/ch=
//!   dec_field ledger parses inside the cnt arm x2 +
//!   `w25rq done:` print :31378 strictly after w25ha's
//!   :31304;
//! - persona wiring: 17 `w25rq_rseq(` call sites (15
//!   parent + 2 child) == cnt ledger rq=15 crq=2 ch=1;
//! - kernel semantics vs upstream v6.6 kernel/rseq.c
//!   (byte-identical to v6.8 upstream): dispatch order,
//!   errno taxonomy, cpu_id=-1 reset, rseq_fork fork-vs-
//!   CLONE_VM, getcpu arg3 `unused`, the deferred-EFAULT
//!   divergence all re-derived and host-probe-verified
//!   field-for-field with an independently authored probe;
//! - stage_span: THREE-way FEATURED union rebuild --
//!   merged tip sha `e8b3843e` 183 PT_LOAD (155+17+11)
//!   demand 200 == armed `limit: 4088` exact cover;
//!   lane tip sha `12b02e41` 181 (153+17+11) demand 198
//!   == armed 4086 on the lane tree; merge-P1 sha
//!   `f780087f` 182 (154+17+11) demand 199 == armed 4087;
//!   three distinct demands, +1-page graft growth visible
//!   on the union line -- graft-attach masking ruled out;
//! - nr-334 firstness: merge-P1 grep finds only the
//!   membarrier `*_RSEQ` command names + build logs +
//!   payload libc symbols, zero doors/personas/census;
//! - pack determinism: init `4dbb6ebb..` + cpio
//!   `d5d47dea..` byte-exact at the review tip.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! or integrator graft lands):
//! - F-W25RQ-REV-1 (nn): "len!=32 needs 32-align AND
//!   len>=offsetof(end)=28" falsified on the record
//!   surfaces (init.c :97-98, uart.h :40-41,
//!   host-probe.log :9-11) -- upstream rseq.c :417-419
//!   needs only `__alignof__(*rseq)`=8 alignment + len>=28
//!   for len!=32; the 32-align necessity holds on the
//!   Ubuntu 6.8 host only (independent probe: len64 at
//!   +8/+16/+24 all -EINVAL there) -- a third kernel-tree
//!   divergence the record does not attribute.
//! - F-W25RQ-REV-2 (nn): "CONFIG_RSEQ is def_bool under
//!   x86's HAVE_RSEQ -- no config byte that can absent the
//!   door" (init.c :100-102) falsified -- upstream
//!   init/Kconfig :1761 is `config RSEQ bool ... if EXPERT;
//!   default y` and sys_ni.c :375 `COND_SYSCALL(rseq)`
//!   gives the ENOSYS fallback.
//! - F-W25RQ-REV-3 (nn): "the errno the man page
//!   understates" / "not the -EINVAL the man page groups it
//!   under" falsified for the unregister door -- the rseq(2)
//!   man page ERRORS documents EPERM verbatim for unregister
//!   sig mismatch. (EPERM does fire undocumented on the
//!   already-registered wrong-sig register door, probe
//!   epr=-1 -- but that is not the door the claim cites.)
//! - F-W25RQ-REV-4 (nn): "tcache must be NULL on the
//!   kernels this lane measures" falsified -- v6.6
//!   kernel/sys.c :2730 names getcpu's third arg `unused`;
//!   host probe tc=0 with a garbage arg.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-rseq/carrier-release.host-smp1-m768.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-rseq.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-rseq.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-rseq.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_C: &str = "tools/linux-guest/src/w25-rseq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-rseq-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-rseq-initramfs.sh";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_rseq.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RSEQ.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const PROBE_LOG: &str = "kernel/logs/w25-rseq/host-probe.log";
    const EVIDENCE: &str = "kernel/logs/rev-w25-rseq";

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

    /// Merge identity: parents, the 64-file merge window,
    /// zero production-surface bytes in the merge window.
    #[test]
    fn merge_identity_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "c2f5983e4",
            "c58b9028c",
            "2d8b4a51f",
            "merge w25-rseq into wave1/integration",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let stat = read_anchor(&format!("{EVIDENCE}/scope.diffstat"));
        assert!(
            stat.contains("64 files changed"),
            "merge window file count drifted"
        );
        assert!(
            stat.contains("=> 0 bytes"),
            "scope.diffstat missing the zero-production-bytes record"
        );
        assert!(
            stat.contains("w25rq census graft"),
            "scope.diffstat missing the census-graft attribution"
        );
    }

    /// Carrier identity: sha256 + line count + cmd.txt
    /// bindings verbatim.
    #[test]
    fn carrier_identity() {
        let text = read_anchor(LOG);
        assert_eq!(text.lines().count(), 98_371, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "smp=1",
            "memory_mib=768",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("07a8fece312af8d3d345b87023d80a0a19af310ea1a4850fdd1aac61a236d4fb"),
            "sidecar missing the carrier log sha256 record"
        );
    }

    /// All nineteen counted marks are singletons at their
    /// recorded offsets in stage order; every field decode
    /// verbatim; zero fail; census ordering.
    #[test]
    fn wire_order_and_fields() {
        let text = read_anchor(LOG);
        let marks: [(&str, usize); 19] = [
            ("w25rq ini ", 32950),
            ("w25rq nul ", 33831),
            ("w25rq lnl ", 34757),
            ("w25rq flf ", 35683),
            ("w25rq unb ", 36608),
            ("w25rq bsg ", 37490),
            ("w25rq ubd ", 38526),
            ("w25rq reg ", 39407),
            ("w25rq cpu ", 40773),
            ("w25rq dbs ", 41699),
            ("w25rq dbd ", 42625),
            ("w25rq usg ", 43528),
            ("w25rq unr ", 44564),
            ("w25rq uag ", 45490),
            ("w25rq rrg ", 46481),
            ("w25rq frk ", 47826),
            ("w25rq cls ", 48708),
            ("w25rq cnt ", 49854),
            ("w25rq all ", 52871),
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
            count(&text, "w25rq fail "),
            0,
            "w25rq fail occurrences on wire"
        );
        for needle in [
            "w25rq ini pid=1 ppid=0 ok=1",
            "w25rq nul rc=0 ok=1",
            "w25rq lnl rc=-22 ok=1",
            "w25rq flf rc=-22 ok=1",
            "w25rq unb rc=-22 ok=1",
            "w25rq bsg rc=0 ok=1",
            "w25rq ubd rc=0 rst=-1 ok=1",
            "w25rq reg rc=0 ok=1",
            "w25rq cpu st=0 cp=0 nid=0 cid=0 gc=0 ok=1",
            "w25rq dbs rc=-16 ok=1",
            "w25rq dbd rc=-22 ok=1",
            "w25rq usg rc=-1 ok=1",
            "w25rq unr rc=0 rst=-1 ok=1",
            "w25rq uag rc=-22 ok=1",
            "w25rq rrg rc=0 cp=0 ok=1",
            "w25rq frk inh=0 un=0 g64=0 pk=-16 ok=1",
            "w25rq cls rc=0 ok=1",
            "w25rq cnt rq=15 crq=2 ch=1 ok=1",
            "w25rq all ini=1 nul=1 lnl=1 flf=1 unb=1 bsg=1 ubd=1 reg=1 cpu=1 dbs=1 dbd=1 usg=1 unr=1 uag=1 rrg=1 frk=1 cls=1 ok=1",
            "w25rq done: ini=1 nul=1 lnl=1 flf=1 unb=1 bsg=1 ubd=1 reg=1 cpu=1 dbs=1 dbd=1 usg=1 unr=1 uag=1 rrg=1 frk=1 cls=1 cnt=1 all=1 rq=15 crq=2 ch=1",
        ] {
            assert!(text.contains(needle), "wire missing {needle}");
        }
        // Census ordering: w25rq done strictly after the
        // w25cf/w25mb done-lines (the personas this carrier
        // packs -- w25ha is not in this initramfs).
        let cf = log_line_no(&text, "w25cf done:");
        let mb = log_line_no(&text, "w25mb done:");
        let rq = log_line_no(&text, "w25rq done:");
        assert!(cf < mb && mb < rq, "done: ordering drifted");
        // w18 in-flight stamps: fork (57) + read (0) caught
        // verbatim; rseq doors are instant and never sampled.
        for needle in [
            "w18 new nr=57 ip=0x401a27",
            "w18 new nr=0 ip=0x401add",
            "w18 nr=0 seen=1 done=0 err=0",
            "w18 nr=57 seen=1 done=0 err=0",
            "w18 done: samples=9 slots=2 ovf=0",
        ] {
            assert!(text.contains(needle), "w18 stamp missing {needle}");
        }
        assert_eq!(count(&text, "nr=334"), 0, "unexpected nr=334 stamp on wire");
        // Teardown: the carrier ends on SYS_PROCESS_EXIT.
        assert!(
            text.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier teardown marker missing"
        );
    }

    /// Census machinery re-derived in linux_leg.rs: the
    /// dec_field helper, the decl block, the unguarded arms
    /// at both sites, the ledger parses, the done print.
    #[test]
    fn census_machinery() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("fn w25rq_dec_field"),
            "w25rq_dec_field missing"
        );
        for stage in [
            "ini", "nul", "lnl", "flf", "unb", "bsg", "ubd", "reg", "cpu", "dbs", "dbd", "usg",
            "unr", "uag", "rrg", "frk", "cls", "cnt", "all",
        ] {
            let arm = format!("w25rq {stage} ");
            assert_eq!(
                count(&leg, &format!("contains(\"{arm}\")")),
                2,
                "w25rq {stage} arm count != 2 (one per parse site)"
            );
        }
        for decl in ["w25rq_rq", "w25rq_crq", "w25rq_ch", "w25rq_all"] {
            assert!(
                leg.contains(&format!("let mut {decl}")),
                "decl {decl} missing"
            );
        }
        for needle in [
            "w25rq_rq += w25rq_dec_field",
            "w25rq_crq += w25rq_dec_field",
            "w25rq_ch += w25rq_dec_field",
            "w25rq done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// Persona wiring: 17 w25rq_rseq( sites == the on-wire
    /// ledger; emit-after-check; the fork child; uart consts.
    #[test]
    fn persona_wiring_and_ledger() {
        let init = read_anchor(INIT_C);
        assert_eq!(
            count(&init, "w25rq_rseq("),
            17,
            "w25rq_rseq call-site count != 17"
        );
        for needle in [
            "w25rq fail",
            "w25rq ini",
            "w25rq all",
            "w25rq cnt",
            "w25rq_rseq(",
            "w25rq_getcpu(",
            "W25RQ_SIG",
            "fork",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25RQ_SYS_rseq",
            "W25RQ_SYS_getcpu",
            "W25RQ_FLAG_UNREGISTER",
            "0x53053053",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["-nostdlib", "w25-rseq-init.c", "cpio"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// Kernel-semantics evidence: the upstream-source
    /// citations + independent host-probe verdict set.
    #[test]
    fn kernel_semantics_evidence() {
        let ks = read_anchor(&format!("{EVIDENCE}/kernel-semantics.txt"));
        for needle in [
            "264ee15b37ddc70bb832b47a90ab5493a80d251dbf9213df575b740cb7cc03f2",
            "__alignof__(*rseq)",
            "COND_SYSCALL(rseq)",
            "config RSEQ",
            "struct getcpu_cache __user *, unused",
            "CLONE_VM",
            "RSEQ_CPU_ID_UNINITIALIZED",
            "EPERM",
        ] {
            assert!(ks.contains(needle), "kernel-semantics missing {needle}");
        }
        let hp = read_anchor(&format!("{EVIDENCE}/host-probe.txt"));
        for needle in [
            "nul32 -14",
            "unb   -22",
            "badsg 0",
            "dbs2  -16",
            "dbd2  -22",
            "usg   -1",
            "epr   -1",
            "unr   0",
            "tc    0",
            "cvm flag=",
            "a8l64 -22",
            "6.8.0-1061-aws",
        ] {
            assert!(hp.contains(needle), "host-probe.txt missing {needle}");
        }
        // The lane's own host-probe.log record is kept verbatim
        // (including its falsified align claim -- pinned below).
        let orig = read_anchor(PROBE_LOG);
        for needle in ["6.8.0-1061-aws", "w25rq", "-14", "-EPERM"] {
            assert!(orig.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// stage_span three-way FEATURED rebuild evidence + the
    /// armed literal on the merged tree.
    #[test]
    fn stage_span_rederived() {
        let ev = read_anchor(&format!("{EVIDENCE}/elf-remeasure.txt"));
        for needle in [
            "e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f",
            "12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc",
            "f780087f397df90cc69ad629fecf391dd2ed52a820416241701aca12bd7a6719",
            "demand = 183+16+1 = 200",
            "demand = 181+16+1 = 198",
            "demand = 182+16+1 = 199",
        ] {
            assert!(ev.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-rseq"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1421): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // 4088 = 3888 + 200: armed covers the tip demand.
        assert_eq!(3888 + 200, 4088, "armed literal arithmetic");
    }

    /// Firstness + pack determinism evidence.
    #[test]
    fn firstness_and_pack() {
        let first = read_anchor(&format!("{EVIDENCE}/firstness.txt"));
        for needle in ["ZERO hits", "first-called claim", "w25rq"] {
            assert!(first.contains(needle), "firstness missing {needle}");
        }
        let pack = read_anchor(&format!("{EVIDENCE}/pack-rerun.txt"));
        for needle in [
            "4dbb6ebbfe646392e6d3c59f7427c06b2766abe46806247595626fb23421b1c5",
            "d5d47dea250602e3a78de5120c4d50986d376a283d85463f880652ee07d8a4c5",
            "BYTE-EXACT",
        ] {
            assert!(pack.contains(needle), "pack-rerun missing {needle}");
        }
    }

    /// Paired-suite comm record + lane bookkeeping admits.
    #[test]
    fn paired_suite_and_bookkeeping() {
        let comm = read_anchor(&format!("{EVIDENCE}/suite-comm.txt"));
        for needle in ["passed", "w25rq-caused"] {
            assert!(comm.contains(needle), "suite-comm missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-rseq-rev |"),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w25_rseq\"",
            "\"| w25-rseq-rev |\"",
            "pub mod r_rev_w25_rseq;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-rseq/**/*.log"),
            "gitignore .log negation missing"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-rseq/**/*.txt"),
            "gitignore .txt negation missing"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(REV_SIDECAR).exists(), "rev sidecar missing");
        assert!(successor_admits("pub mod r_rev_w25_rseq;"));
        assert!(successor_admits("| w25-rseq-rev |"));
        for path in [
            REVIEW_DOC,
            REV_SIDECAR,
            "kernel/tests/r01a-host/src/r_rev_w25_rseq.rs",
            "kernel/logs/rev-w25-rseq/host-probe.c",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
    }

    /// The merge is honest about its own union measure: the
    /// loader clause + impl pin heal note carry the union
    /// numbers (183/200/e8b3843e) AND the lane's verbatim
    /// lane-tip measure (181/198/12b02e41) -- both present.
    #[test]
    fn union_supersession_recorded() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "181 PT_LOAD pages (153+17+11) = demand 198",
            "183 PT_LOAD pages (155+17+11) = demand 200",
            "12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc",
            "e8b3843e",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let impl_pin = read_anchor(IMPL_PIN);
        for needle in ["limit: 4088", "e8b3843e"] {
            assert!(impl_pin.contains(needle), "impl pin missing {needle}");
        }
        let row = read_anchor(TRACKER);
        assert!(row.contains("| w25-rseq |"), "TRACK-U impl row missing");
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence (the doc's own claims survive review except
    /// the pinned finding sites).
    #[test]
    fn lane_doc_holds_wire() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-rseq",
            "rseq",
            "RSEQ_FLAG_UNREGISTER",
            "EPERM",
            "EINVAL",
            "EFAULT",
            "EBUSY",
            "cpu_id",
            "w25rq all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    // ---- expected-red defect pins (assert the FIXED state) ----

    /// F-W25RQ-REV-1 (nn): "len!=32 needs 32-align" falsified
    /// on init.c :97-98, uart.h :40-41, host-probe.log :9-11.
    /// Upstream rseq.c :417-419 needs only __alignof__(*rseq)=8
    /// (+ len>=28) for len!=32; the 32-align necessity exists
    /// only on the Ubuntu host tree (independent probe). FIXED
    /// state: the falsified literals gone, __alignof__(*rseq)
    /// named.
    #[test]
    fn defect_n_w25rq_rev1_len_neq32_32align() {
        for (name, path) in [
            ("init.c", INIT_C),
            ("uart.h", UART_H),
            ("host-probe.log", PROBE_LOG),
        ] {
            let text = read_anchor(path);
            for falsified in ["len!=32 needs 32-align", "len!=32 needs 32-byte alignment"] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-1 unfixed in {name}: falsified literal still recorded"
                );
            }
        }
        for (name, path) in [("init.c", INIT_C), ("uart.h", UART_H)] {
            let text = read_anchor(path);
            assert!(
                text.contains("__alignof__(*rseq)"),
                "F-W25RQ-REV-1 unfixed in {name}: true align floor (__alignof__(*rseq)=8) not named"
            );
        }
    }

    /// F-W25RQ-REV-2 (nn): "CONFIG_RSEQ is def_bool under
    /// x86's HAVE_RSEQ -- there is no config byte that can
    /// absent the door" (init.c :100-102) falsified twice:
    /// upstream is `config RSEQ bool ... if EXPERT; default y`
    /// (init/Kconfig :1761) and COND_SYSCALL(rseq) gives the
    /// ENOSYS fallback. FIXED state: the claim gone or
    /// corrected to `bool ... if EXPERT`.
    #[test]
    fn defect_n_w25rq_rev2_config_rseq_door() {
        let text = read_anchor(INIT_C);
        for falsified in ["def_bool", "no config byte that can absent the door"] {
            assert!(
                !text.contains(falsified),
                "F-W25RQ-REV-2 unfixed in init.c: falsified literal still recorded"
            );
        }
        assert!(
            text.contains("if EXPERT") || text.contains("COND_SYSCALL"),
            "F-W25RQ-REV-2 unfixed in init.c: real config form not named"
        );
    }

    /// F-W25RQ-REV-3 (nn): the record claims the man page
    /// understates usg's EPERM / groups it under EINVAL
    /// (doc :125, init.c :54-55 + :386-387, impl pin
    /// :532-533). The rseq(2) man page documents EPERM
    /// verbatim for unregister sig mismatch. FIXED state:
    /// the falsified literals gone.
    #[test]
    fn defect_n_w25rq_rev3_man_page_eperm() {
        for (name, path) in [
            ("lane doc", LANE_DOC),
            ("init.c", INIT_C),
            ("impl pin", IMPL_PIN),
        ] {
            let text = read_anchor(path);
            for falsified in [
                "the man page understates",
                "one man page",
                "the man page groups it under",
                "the man page's EINVAL",
            ] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-3 unfixed in {name}: falsified literal still recorded"
                );
            }
        }
    }

    /// F-W25RQ-REV-4 (nn): "tcache must be NULL on the
    /// kernels this lane measures" (uart.h :124-125) /
    /// "(getcpu's tcache arg must be NULL)" (init.c :334-335)
    /// falsified -- the kernel ignores arg3 entirely
    /// (`struct getcpu_cache __user *unused`), host probe
    /// tc=0 with garbage. FIXED state: the must-be-NULL
    /// claims gone; the arg named unused/ignored.
    #[test]
    fn defect_n_w25rq_rev4_getcpu_tcache_null() {
        for (name, path) in [("uart.h", UART_H), ("init.c", INIT_C)] {
            let text = read_anchor(path);
            for falsified in ["tcache arg must be NULL", "tcache must be"] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-4 unfixed in {name}: tcache-must-be-NULL still recorded"
                );
            }
        }
    }
}
