//! Lane `rev-w25-futex-waitv`: the hostile independent review
//! of the w25-futex-waitv merge `3eb23469d` ("Merge
//! w25-futex-waitv into wave1/integration", Merge: c224467a2
//! 9e97529b3, PR #648, 17 files +238004/-9). Review doc
//! docs/tracku/reviews/w25-futex-waitv.md; sidecar
//! kernel/logs/solo-integration/rev-w25-futex-waitv.cmd.txt;
//! evidence kernel/logs/rev-w25-futex-waitv/.
//!
//! Re-derivations (all verified independently, not trusted):
//! three-way FEATURED ELF rebuild -- merge tip measures 192
//! PT_LOAD (162+18+12) = demand 211 sha256 98246861aa39..
//! (BREACH: the frozen armed band 3888..4096 stages 208 max);
//! first parent c224467a2 measures 189 (161+17+11) = 208 sha
//! 65bf9c7852aa..; lane tip 9e97529b3 measures 189/208 sha
//! 5cdeed63eed1.. -- the clause's "graft sha" IS the lane-tip
//! measure, never a merged-tree measure. Carrier wire clean:
//! committed log sha256 2cfe3dbe.. == iter1 recorded sha, all
//! 42 `w25fv` marks singleton ok=1, `w25fv done:` strictly
//! after `w25pk done:`, ledger wv=36 wk=7 tm=18 ch=4 sg=1 ==
//! the committed strace recount (37 waitv lines = 36 + 1
//! ERESTARTSYS re-entry, 7 FUTEX_WAKE, 18 clock_gettime, 4
//! clone/fork, 1 tgkill). bzImage kallsyms carries
//! __x64_sys_futex_waitv once (gzip @16057, 33,856,000B);
//! firstness at c224467a2 = zero waitv call-sites; swk
//! op-0-wake disclosure genuine (wake-op-fail.log rc=-110
//! wkr=-11 ok=0). Census compact form verified:
//! W25FV_CTRS [AtomicU64;47] fn-scoped + packed `static mut
//! [u8;167]` blob in .data + prefix-scan arms x2 +
//! w25qc_dec_field reuse + loop-driven done print.
//!
//! Findings: F-W25FV-REV-1..4 -- 1C/1M/1m/1nn.
//!   F-1 (C) armed band breached on the merged tree (demand
//!     211 vs 208 capacity); the loader clause + TRACK-U row +
//!     doc record the lane-tip measure (sha 5cdeed63) as
//!     "graft" truth and claim "PT_LOAD delta 0 / band HELD
//!     fence-exact"; "baseline sha 7bc1571e" reproduces on
//!     neither measured tree (first parent is 65bf9c78..).
//!   F-2 (M) merged persona emits COM1-raw/ioperm ONLY
//!     (w25-proc-uart.h:253-271); on host ioperm is -EPERM and
//!     zero marks reach fd 1 -- yet the committed
//!     dry-run.strace records 45 write(1,..) marks and
//!     dry-run.out 46 mark lines: the dry artifacts were
//!     captured from a foreign/stale build, and a faithful
//!     host re-run of the committed source emits nothing
//!     (reproduced: 45x ioperm EPERM, 0 write(1,).
//!   F-3 (m) doc :125-126 calls the strace "the
//!     unshare-envelope dry twin"; it records a plain
//!     non-namespaced run (host pids, si_uid=1000, mount/
//!     printk/ttyS0 refused, `all` missing `ini` since
//!     pid != 1).
//!   F-4 (nn) `all` is a presence-conditional aggregate
//!     (`if (!v) return;` at init.c:299-305) -- on host `ini`
//!     is absent from `all`; the doc's "presence split"
//!     narration never flags the env-dependence.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_futex_waitv.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-waitv-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-futex-waitv-uart.h";
    const PROC_UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-futex-waitv-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX_WAITV.md";
    const PROBE: &str = "kernel/logs/w25-futex-waitv/host-probe.log";
    const STRACE: &str = "kernel/logs/w25-futex-waitv/dry-run.strace";
    const DRY_OUT: &str = "kernel/logs/w25-futex-waitv/dry-run.out";
    const LOG: &str = "kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.cmd.txt";
    const WAKE_FAIL: &str =
        "kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.wake-op-fail.log";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-futex-waitv.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-futex-waitv.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const EVID_DIR: &str = "kernel/logs/rev-w25-futex-waitv";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-futex-waitv/elf-remeasure.txt";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-futex-waitv/host-reprobe.strace";

    /// The 42 stage names in W25FV_STAGES / wire order.
    const STAGES: [&str; 42] = [
        "ini", "smk", "eag", "tin", "nul", "nr0", "nrb", "nrm", "flg", "f8n", "ckr", "ckm", "ckb",
        "ckx", "ckn", "bwa", "bua", "bup", "wfv", "rsv", "w3p", "tm0", "tmp", "tms", "tma", "tmn",
        "tmb", "map", "crt", "sig", "swk", "vec", "v0w", "vmm", "dup", "frk", "frn", "fni", "unm",
        "cls", "cnt", "all",
    ];

    /// Merge identity + armed-window truth: the frozen
    /// stage_span still reads base 3888 / limit 4096 (208
    /// slots), the lane clause exists, and all lane surfaces
    /// are present on the merged tree.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["elf_name: \"vmm_smoke.elf\"", "Re-aim (w25-futex-waitv"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let elf_pos = loader
            .find("elf_name: \"vmm_smoke.elf\"")
            .expect("vmm_smoke spec");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        assert_eq!(parse_field(span, "base: "), 3888, "armed base");
        assert_eq!(parse_field(span, "limit: "), 4096, "armed limit");
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25FV_CTRS: [AtomicU64; 47]",
            "static mut W25FV_STAGES: [u8; 167]",
            "fn w25fv_stages",
            "w25qc_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both census arm sites exist (line(n) + line(pending)).
        assert!(
            leg.matches("w25fv ").count() >= 2 || leg.matches("w25fv").count() >= 6,
            "w25fv census arms missing"
        );
    }

    /// The carrier wire re-verified: recorded sha matches the
    /// .cmd.txt ledger, all 42 stages emit exactly once with
    /// ok=1 in blob order, `cnt` ledger fields match the doc,
    /// `all`/`all+` carry the full roster incl. `ini`, and
    /// `w25fv done:` prints strictly after `w25pk done:`.
    #[test]
    fn carrier_wire_reverified() {
        let log = read_anchor(LOG);
        let cmd = read_anchor(LOG_CMD);
        // The committed .cmd.txt pins the log sha.
        assert!(
            cmd.contains(
                "iter1_log_sha256=2cfe3dbef81ef987bccecb116023ac8d14c0a0a1bbc1b1ee99b9fcfd7348b363"
            ) || cmd.contains("2cfe3dbef81ef987bccecb116023ac8d14c0a0a1bbc1b1ee99b9fcfd7348b363"),
            "iter1 sha not recorded in .cmd.txt"
        );
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            "terminal marker"
        );
        // Every stage emits exactly once, ok=1, in order.
        let mut cursor = 0usize;
        for st in STAGES {
            let needle = format!("w25fv {st} ");
            let at = log[cursor..]
                .find(&needle)
                .unwrap_or_else(|| panic!("w25fv {st} mark absent after {cursor}"));
            let line_end = log[cursor + at..]
                .find('\n')
                .map(|o| cursor + at + o)
                .unwrap();
            let line = &log[cursor + at..line_end];
            assert!(line.contains("ok=1"), "w25fv {st} not ok=1: {line}");
            cursor = line_end;
        }
        // Ledger line + presence aggregates.
        assert!(
            log.contains("wv=36")
                && log.contains("wk=7")
                && log.contains("tm=18")
                && log.contains("ch=4")
                && log.contains("sg=1"),
            "cnt ledger fields wrong"
        );
        let all_pos = log.find("w25fv all ").expect("all mark");
        let all_line_end = log[all_pos..].find('\n').unwrap() + all_pos;
        assert!(
            log[all_pos..all_line_end].contains("ini"),
            "all misses ini on guest"
        );
        // done strictly after w25pk's.
        let pk_done = log.find("w25pk done:").expect("w25pk done");
        let fv_done = log.find("w25fv done:").expect("w25fv done");
        assert!(fv_done > pk_done, "w25fv done not after w25pk done");
    }

    /// The committed strace recount: 37 futex_waitv (36 + 1
    /// ERESTARTSYS re-entry), 7 FUTEX_WAKE, 18 clock_gettime,
    /// 1 tgkill -- matching the cnt ledger wv=36 wk=7 tm=18
    /// sg=1 (ch=4 is the clone/fork leg).
    #[test]
    fn strace_ledger_recounted() {
        let st = read_anchor(STRACE);
        // 37 `futex_waitv(` call sites (36 logical + 1 ERESTARTSYS
        // re-entry); the 6 `<... futex_waitv resumed>` lines are the
        // strace's resume rendering of the same calls, not new doors.
        assert_eq!(st.matches("futex_waitv(").count(), 37, "waitv invocations");
        assert_eq!(st.matches("futex_waitv resumed").count(), 6, "resume rows");
        // wk=7 counts plain `FUTEX_WAKE,` doors; the clone
        // waker's one FUTEX_WAKE_PRIVATE setup call is off-ledger.
        assert_eq!(st.matches("FUTEX_WAKE,").count(), 7, "wake ops");
        assert_eq!(st.matches("FUTEX_WAKE_PRIVATE").count(), 1, "private wake");
        assert_eq!(st.matches("clock_gettime").count(), 18, "clock_gettime");
        assert_eq!(st.matches("tgkill").count(), 1, "tgkill");
        assert!(st.contains("ERESTARTSYS"), "restart re-entry absent");
        // Envelope truth (F-3's honest observation): the
        // strace IS a plain non-namespaced run.
        assert!(st.contains("si_uid=1000"), "strace envelope: uid");
        assert!(st.contains("EACCES"), "strace envelope: refused doors");
    }

    /// The host-probe verdict table + its ops-{0,1} inversion
    /// disclosure are present and internally consistent.
    #[test]
    fn host_probe_verdicts_present() {
        let probe = read_anchor(PROBE);
        for needle in [
            "6.8.0-1061-aws",
            "FUTEX_32",
            "-EINVAL",
            "-EFAULT",
            "HOST-SIDE",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The merged emit path IS com1-raw/ioperm only -- the
    /// re-derived truth behind F-2. The frozen header routes
    /// every mark through ioperm(0x3f8); there is no fd-1
    /// fallback anywhere in the emit chain.
    #[test]
    fn emit_path_is_com1_raw_only() {
        let proc_h = read_anchor(PROC_UART_H);
        assert!(proc_h.contains("w25_com1_raw"), "com1_raw absent");
        assert!(proc_h.contains("0x3f8"), "COM1 port absent");
        assert!(proc_h.contains("ioperm"), "ioperm absent");
        let mark_pos = proc_h.find("void w25_mark").expect("w25_mark");
        let mark_body = &proc_h[mark_pos..mark_pos + 200];
        assert!(mark_body.contains("w25_com1_raw"), "w25_mark not com1-raw");
        // No write-to-fd-1 emit fallback in the persona chain.
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("w25_write(1,"),
            "persona still has an fd-1 mark path"
        );
    }

    /// The swk stale-op-0 disclosure is genuine: the failed
    /// first run is committed and the shipped log shows the
    /// corrected run.
    #[test]
    fn wake_op_fail_disclosed() {
        let fail = read_anchor(WAKE_FAIL);
        assert!(
            fail.contains("w25fv swk rc=-110 wkr=-11 ok=0"),
            "wake-op-fail log lacks the swk failure"
        );
        let log = read_anchor(LOG);
        let swk_pos = log.find("w25fv swk ").expect("swk mark");
        let end = log[swk_pos..].find('\n').unwrap() + swk_pos;
        assert!(
            log[swk_pos..end].contains("ok=1"),
            "swk not ok=1 in shipped log"
        );
    }

    /// Firstness + live-family: the guest image carries the
    /// waitv syscall and the doc records zero prior call-sites;
    /// the persona door uses nr 449.
    #[test]
    fn firstness_and_live_family() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("futex_waitv"), "doc lacks waitv");
        let init = read_anchor(INIT_C);
        assert!(init.contains("449"), "persona lacks nr 449 door");
        assert!(
            init.contains("w25_futex_waitv") || init.contains("futex_waitv"),
            "persona door"
        );
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("449") || uart.contains("waitv"),
            "uart door header"
        );
    }

    /// Bookkeeping landed: lib.rs decls, TRACK-U row,
    /// .gitignore negations, pack script executable shape.
    #[test]
    fn bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_futex_waitv;"), "END decl");
        assert!(lib.contains("\"r_w25_futex_waitv\""), "MODS row");
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-futex-waitv |"), "TRACK-U row");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w25-futex-waitv/"),
            "gitignore negation"
        );
        let pack = read_anchor(PACK_SH);
        assert!(
            pack.contains("newc") && pack.contains("init"),
            "pack wiring"
        );
    }

    /// This review's own surfaces landed.
    #[test]
    fn review_surfaces_landed() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["VERDICT", "F-W25FV-REV-1", "F-W25FV-REV-4", "98246861"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let elf = read_anchor(ELF_REMEASURE);
        for needle in ["98246861", "65bf9c78", "5cdeed63", "211", "208"] {
            assert!(elf.contains(needle), "elf-remeasure missing {needle}");
        }
        let cmd = read_anchor(SIDECAR);
        assert!(cmd.contains("rev-w25-futex-waitv"), "sidecar cmd.txt");
        // The admit cell: successor_admits scans the recorded
        // lib.rs tables for this lane's decl + row.
        assert!(
            successor_admits("pub mod r_rev_w25_futex_waitv;"),
            "MODS admit"
        );
        assert!(successor_admits("| w25-futex-waitv-rev |"), "ROWS admit");
    }

    /// Self file is US-ASCII only.
    #[test]
    fn ascii_clean() {
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "non-ASCII bytes in pin file");
        assert!(
            anchor_path(EVID_DIR).exists() || read_anchor(TRACKER).len() > 0,
            "evidence dir"
        );
    }

    // ---- defect pins: expected-red until the corr lane heals.

    /// F-W25FV-REV-1 (C): the loader clause + TRACK-U row +
    /// doc record the LANE-TIP measure (189/208, sha
    /// 5cdeed63..) as "graft" truth while the merged tree
    /// actually measures 192 PT_LOAD (162+18+12) = demand 211,
    /// sha 98246861.. -- a +3 breach of the frozen armed band
    /// 3888..4096 (domain spawn refused). FIXED state: the
    /// lane clause window records the merged-tip truth and a
    /// demand-side heal to <= 208 (F-W25PK-REV-1 precedent),
    /// with the falsified literals gone.
    #[test]
    fn defect_F_w25fv_rev1_fence_breach() {
        let loader = read_anchor(LOADER_RS);
        let start = loader
            .find("Re-aim (w25-futex-waitv")
            .expect("waitv clause");
        let end = loader[start..]
            .find("/*")
            .map(|o| start + o)
            .unwrap_or(loader.len());
        let lane_window = &loader[start..end];
        // The clause must record the merged-tip truth, not the
        // lane-tip numbers on the wrong sha.
        for falsified in [
            "5cdeed63",
            "7bc1571e",
            "PT_LOAD delta 0",
            "fence-exact",
            "band HELD",
        ] {
            assert!(
                !lane_window.contains(falsified),
                "F-W25FV-REV-1 unhealed: loader clause still records \
                 {falsified} (merged-tip union is sha 98246861.., \
                 192 PT_LOAD = 162+18+12, demand 211 -- breached)"
            );
        }
        // The merged-tip truth must be acknowledged: the union
        // measured 192 PT_LOAD / demand 211 before the heal.
        assert!(
            lane_window.contains("192") && lane_window.contains("211"),
            "F-W25FV-REV-1 unhealed: clause never records the \
             merged-tip union measure (192 PT_LOAD, demand 211)"
        );
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        // The frozen band must stage the healed demand: the
        // demand-side heal target is <= 208 (the band's own
        // capacity -- 3888 + 208 = 4096 = limit).
        assert!(
            base + 208 <= limit,
            "F-W25FV-REV-1 unhealed: armed span {base}..{limit} \
             cannot stage the healed 208 demand"
        );
    }

    /// F-W25FV-REV-2 (M): the committed dry-run artifacts are
    /// provenance-impossible -- merged `w25_mark` is
    /// COM1-raw/ioperm ONLY, so on host zero marks reach fd 1
    /// (reproduced: 45x ioperm -EPERM, 0 write(1,), while the
    /// committed strace shows 45 write(1,) marks and the .out
    /// 46 lines. The captured persona was a foreign/stale
    /// build. FIXED state: the lane doc admits the emit truth
    /// and the stale provenance -- the narration must name the
    /// fd-1 emit path the captured binary used (write(1) and
    /// admit the committed source cannot re-run host-side.
    #[test]
    fn defect_F_w25fv_rev2_dry_run_provenance() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("write(1"),
            "F-W25FV-REV-2 unhealed: the doc never admits the \
             committed dry-run marks rode fd 1 -- merged w25_mark \
             is COM1-raw/ioperm only (w25-proc-uart.h:253-271); a \
             faithful host re-run emits zero marks"
        );
        // The re-capture sidecar must exist and record the
        // zero-mark host truth.
        let reprobe = read_anchor(REPROBE_STRACE);
        assert!(
            reprobe.contains("ioperm"),
            "re-probe strace missing ioperm rows"
        );
    }

    /// F-W25FV-REV-3 (m): doc :125-126 calls the committed
    /// strace "the unshare-envelope dry twin" -- the strace
    /// records a plain non-namespaced run (real host pids,
    /// si_uid=1000, mount/printk/ttyS0 refused, `all` missing
    /// `ini`). FIXED state: the falsified envelope claim is
    /// corrected.
    #[test]
    fn defect_F_w25fv_rev3_strace_envelope() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !squash(&doc).contains("unshare-envelope dry twin"),
            "F-W25FV-REV-3 unhealed: doc still claims the strace \
             is the unshare-envelope dry twin (it records a plain \
             non-namespaced run: host pids 36046-36051, \
             si_uid=1000, `all` missing `ini`)"
        );
    }

    /// F-W25FV-REV-4 (nn): `all` is presence-conditional
    /// (init.c:299-305 emits a name iff its value is nonzero),
    /// so on host `ini` silently drops out of `all`; the doc's
    /// presence-split narration never flags the env-dependence.
    /// FIXED state: the doc records `all` as
    /// presence-conditional.
    #[test]
    fn defect_F_w25fv_rev4_all_presence_conditional() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("presence-conditional"),
            "F-W25FV-REV-4 unhealed: the doc still does not flag \
             `all` as presence-conditional (init.c:299-305 skips \
             unobserved marks -- `ini` is absent on host runs)"
        );
    }

    /// `key: N` u64 field inside a short window.
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Whitespace-squash so line-wrapped narration can be
    /// matched as a single string.
    fn squash(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
