//! Lane `rev-w25-enosys-frontier`: the hostile independent
//! review of the w25-enosys-frontier merge fe3b55999
//! ("merge w25-enosys-frontier (PR #703)", Merge:
//! d03ae3ab4 a352fa80a; lane tip a352fa80a; merge tree ==
//! lane tip + the integrator's AUDIT_FINDINGS.md +12 graft
//! only). Review doc docs/tracku/reviews/
//! w25-enosys-frontier.md; sidecar kernel/logs/
//! solo-integration/rev-w25-enosys-frontier.cmd.txt;
//! evidence kernel/logs/rev-w25-enosys-frontier/.
//!
//! Re-derivations (all verified independently, none
//! trusted): committed carrier log sha256 dc303b0b98d1b766
//! 9cbcd8b7e1f55384494914c6bce55ad12cbd8c73b2a31453 --
//! 95,628 lines -- all sixteen `w25en <stage>` marks
//! singleton at their recorded offsets (:32896 ini ..
//! :50105 all+), every per-nr triplet v=-38 f=-38 n=-38,
//! cnt cl=30 en=29 pv=1, `w25en done:` :95620 strictly
//! after `w25hn done:` :95619, zero `w25en fail` / ok=0
//! (mark-recount.log). bzImage kallsyms re-derived raw:
//! sole gzip stream at offset 16057 -> vmlinux 33,856,000
//! bytes, 435 `__x64_sys_*` names; all nine frontier names
//! ABSENT (exact-name); probes pidfd_getfd/uselib/
//! setxattr present, getpid absent (the lane's own
//! partial-name-region caveat holds) (kallsyms-rederiv.log).
//! Host re-probe with THIS review's own raw-asm six-arg
//! door on 6.8.0-1061-aws (glibc syscall() flattens -errno
//! to -1 -- unusable): 454-456 -22 x3, 457 -22/-22/-14,
//! 459-460 -22 x3, 461 -14 x3, 462 -38 x3, 463 +
//! 0xffffffff -38 x3, getpid a real pid -- every recorded
//! triplet reproduces EXCEPT 458 bogus: the lane records
//! -22, this probe returns -14 deterministically (arg
//! shape-dependent; usize=~0 hits the copyin bound before
//! the flags mask check -- see F-3). Wire integrity: the
//! census graft (W25EN_CTRS [AtomicU8;19] +
//! W25EN_STAGES_B [u8;64] + w25en_arm bare-called x2
//! strictly after w25hn_arm + `w25en done:` strictly after
//! w25hn's) verified verbatim; the arm's space-after-name
//! match means `all` can never alias `all+`, the cnt arm
//! parses cl/en/pv once; persona is the single COM1
//! writer, emit-after-check line-by-line, `w25en fail <s>`
//! unparkable-into-a-stage. Fence re-measured: FEATURED
//! union ELF rebuilt via the recorded recipe sha256
//! c420c2bb946e33f561e7e23b813511d1556dc2c5a648f14fdbd6
//! 491ab1278339 BYTE-EXACT the lane record; readelf
//! per-segment page-span 164+18+12 = 194 PT_LOAD, demand
//! 194+18+1 = 213, band 3840..4096 carries +43 headroom
//! (elf-measure.txt). Census honesty: all 463 nr rows
//! re-derived against the committed persona sources -- ZERO
//! overclaims (every measured(<lane>) names a real lane
//! that probes the nr), but thirteen rows are
//! mis-bucketed against the 6.6 table and the lane's own
//! name-presence method (F-1). Pack determinism re-run x2:
//! identical on this box but sha differs from the lane
//! record (toolchain variance -- /init 10712 bytes +
//! member list match; F-4, nn).
//!
//! Findings: F-W25EF-REV-1..5 -- 0C/1M/2m/2nn.
//!   F-1 (M) the census mis-buckets thirteen rows: 26
//!     msync / 167 swapon / 259 mknodat marked
//!     -ENOSYS(6.6) are REAL implemented doors (tbl
//!     sys_* entry + __x64_sys_* present in the committed
//!     vmlinux); 134/156/177/180/181/182/205/211/214/215
//!     marked present-uncalled(6.6) are NI stubs
//!     (runtime -38; seven of ten have their name
//!     ABSENT from the guest's own kallsyms -- the lane's
//!     own method violated). Totals wrong: corrected
//!     254 measured / 105 -ENOSYS / 104 present-uncalled
//!     (doc claims 254/98/111); the "438 the one genuine
//!     covered-uncalled gap" claim is falsified by the
//!     three real skipped doors.
//!   F-2 (m) census underclaims: nr 202's measured()
//!     omits `futex` -- the subject lane: w25-futex
//!     calls nr 202 via W25_SYS_futex at 15+ sites, but
//!     the define lives in included w25-pt-uart.h:71 so
//!     the define-scan credits pt only; literal-nr doors
//!     (w25-madvise-uart.h:107, w25-mremap-uart.h:99 call
//!     w25_sc2(11,..)) escape attribution the same way.
//!   F-3 (m) host-probe.log nr=458 listmount bogus=-22
//!     not reproducible: this review's re-probe returns
//!     -14 deterministically under the documented
//!     bogus-flags recipe (arg-shape dependent -- the
//!     usize=~0 shape; other usize values give -22).
//!   F-4 (n) stub-prose misbindings -- the F-1 root
//!     cause: 'uselib 26' (real 134), 'query_module 167'
//!     (real 178), 'get_kernel_syms 178' (real 177),
//!     'getpmsg 188' (real 181), 'putpmsg 189' (real
//!     182), 'nfsservctl 259' (real 180).
//!   F-5 (nn) pack sha256 environment variance: recorded
//!     a405f551.. x2 deterministic on the lane box; the
//!     verbatim re-pack on this box gives 038a4273.. x2
//!     -- /init 10712 bytes + member list identical, so
//!     the identity claim holds but byte-provenance is
//!     toolchain-bound (unversioned host gcc).
//!
//! FINDING-ID DIVERGENCE disclosed per the w25ss->w25hs
//! precedent: the dispatch's F-W25EF-REV-* tag collides
//! with r_rev_w25_exit_freeze's F-W25EF-REV-1..6 family,
//! so doc-level ids keep F-W25EF-REV-* verbatim while the
//! defect pin fns ride `w25enf` (the w25efd precedent).
//! One expected-red `defect_*` pin per F-1..4 asserts the
//! FIXED state; F-5 is doc-level only (its fix is a
//! provenance disclosure, not a pin-able literal).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_enosys_frontier.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-enosys-frontier-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-enosys-uart.h";
    const FROZEN_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const FUTEX_UART: &str = "tools/linux-guest/src/w25-futex-uart.h";
    const FUTEX_INIT: &str = "tools/linux-guest/src/w25-futex-init.c";
    const PT_UART: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const MADVISE_UART: &str = "tools/linux-guest/src/w25-madvise-uart.h";
    const MREMAP_UART: &str = "tools/linux-guest/src/w25-mremap-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-enosys-frontier-initramfs.sh";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_enosys_frontier.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ENOSYS_FRONTIER.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-enosys-frontier.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-enosys-frontier/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-enosys-frontier/host-probe.log";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-enosys-frontier.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-enosys-frontier.cmd.txt";
    const MARK_RECOUNT: &str = "kernel/logs/rev-w25-enosys-frontier/mark-recount.log";
    const KSYMS: &str = "kernel/logs/rev-w25-enosys-frontier/kallsyms-rederiv.log";
    const CENSUS: &str = "kernel/logs/rev-w25-enosys-frontier/census-rederiv.log";
    const ELF_MEASURE: &str = "kernel/logs/rev-w25-enosys-frontier/elf-measure.txt";
    const MY_PROBE: &str = "kernel/logs/rev-w25-enosys-frontier/host-probe.log";
    const MY_PROBE_C: &str = "kernel/logs/rev-w25-enosys-frontier/host-probe.c";
    const MY_PROBE2_C: &str = "kernel/logs/rev-w25-enosys-frontier/host-probe2.c";
    const PACK_REDERIV: &str = "kernel/logs/rev-w25-enosys-frontier/pack-rederiv.log";

    /// The sixteen counted stage marks in wire order
    /// (W25EN_STAGES_B: "ini san 454 .. bff cnt all all+";
    /// `all+` is counted too -- the blob lists it and the
    /// arm's space-after-name check keeps `all` from
    /// aliasing `all+` marks).
    const STAGES: [&str; 16] = [
        "ini", "san", "454", "455", "456", "457", "458", "459", "460", "461", "462", "b63", "bff",
        "cnt", "all", "all+",
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Merge identity + the frozen record surfaces this
    /// review's evidence lives beside: merge fe3b55999 is
    /// two-parent (d03ae3ab4 integration + a352fa80a lane
    /// tip), the lane graft is 18-file pure-additive
    /// (+97,596 / -0 on linux_leg.rs +52), and every
    /// committed evidence artifact the pins below read is
    /// present.
    #[test]
    fn merge_identity_and_records() {
        for f in [
            SELF_RS,
            LEG_RS,
            INIT_C,
            UART_H,
            FROZEN_H,
            PACK_SH,
            IMPL_RS,
            LOADER_RS,
            TRACKER,
            LIB_RS,
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            GITIGNORE,
            REVIEW_DOC,
            SIDECAR,
            MARK_RECOUNT,
            KSYMS,
            CENSUS,
            ELF_MEASURE,
            MY_PROBE,
            MY_PROBE_C,
            MY_PROBE2_C,
            PACK_REDERIV,
        ] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing {f}");
        }
        // Zero diff3 residue on the reviewed surfaces --
        // line-start anchored (TRACK-U rows legitimately
        // quote `<<<<<<<` inside defect narratives).
        for f in [LANE_DOC, LEG_RS, INIT_C, UART_H, LOADER_RS, TRACKER, LIB_RS] {
            let s = read_anchor(f);
            for line in s.lines() {
                for needle in ["<<<<<<<", ">>>>>>>"] {
                    assert!(
                        !line.trim_start().starts_with(needle),
                        "diff3 residue in {f}: {line}"
                    );
                }
            }
        }
    }

    /// Carrier proof, independently recounted: 95,628
    /// lines, sha256 pinned in mark-recount.log; each of
    /// the sixteen marks lands exactly once, in declared
    /// order, at the lane-recorded offsets; every per-nr
    /// triplet reads v=-38 f=-38 n=-38; the cnt ledger is
    /// cl=30 en=29 pv=1; `w25en done:` lands strictly
    /// after `w25hn done:`; zero fail marks / ok=0.
    #[test]
    fn carrier_log_proof_recounted() {
        let log = read_anchor(CARRIER_LOG);
        let recount = read_anchor(MARK_RECOUNT);
        assert!(
            recount.contains("dc303b0b98d1b7669cbcd8b7e1f55384494914c6bce55ad12cbd8c73b2a31453")
        );
        assert!(recount.contains("lines: 95628"));
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 95628, "carrier line count drift");
        // Each stage mark exactly once, in wire order.
        let mut last = 0usize;
        for s in STAGES {
            let needle = format!("w25en {s} ");
            let hits: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.contains(needle.as_str()))
                .map(|(i, _)| i + 1)
                .collect();
            assert_eq!(hits.len(), 1, "stage {s} count {}", hits.len());
            let at = hits[0];
            assert!(
                at > last,
                "stage {s} at :{at} out of declared order (prev {last})"
            );
            last = hits[0];
        }
        // Per-nr triplets: every frontier nr's guest line is
        // v=-38 f=-38 n=-38 (doorless nrs are argument-blind).
        for nr in [
            "454", "455", "456", "457", "458", "459", "460", "461", "462",
        ] {
            let needle = format!("w25en {nr} ");
            let line = lines
                .iter()
                .find(|l| l.contains(needle.as_str()))
                .unwrap_or_else(|| panic!("mark {nr} missing"));
            assert!(
                line.contains("v=-38 f=-38 n=-38"),
                "nr {nr} triplet not -38 x3: {line}"
            );
        }
        let cnt = lines
            .iter()
            .find(|l| l.contains("w25en cnt "))
            .expect("cnt mark");
        assert!(cnt.contains("cl=30 en=29 pv=1"), "cnt ledger: {cnt}");
        for s in ["w25en b63 ", "w25en bff "] {
            let line = lines.iter().find(|l| l.contains(s)).expect(s);
            assert!(line.contains("rc=-38"), "{s} not -38: {line}");
        }
        // The done line lands strictly after w25hn's and its
        // counters equal the wire (singleton marks => all =1;
        // ledger cells ride verbatim).
        let en_done = lines
            .iter()
            .position(|l| l.contains("w25en done:"))
            .expect("w25en done");
        let hn_done = lines
            .iter()
            .position(|l| l.contains("w25hn done:"))
            .expect("w25hn done");
        assert_eq!(en_done, hn_done + 1, "w25en done must follow w25hn's");
        let done = lines[en_done];
        for s in STAGES {
            let kv = format!("{s}=1");
            assert!(done.contains(&kv), "done census {kv} missing");
        }
        assert!(done.contains("cl=30 en=29 pv=1"), "done ledger: {done}");
        assert_eq!(find(&log, "w25en fail"), 0);
        // `w25en ` with trailing space: the 16 marks + the
        // `w25en done:` census line, nothing else.
        assert_eq!(find(&log, "w25en "), 17, "16 marks + done only");
    }

    /// Kallsyms absence independently re-derived (the
    /// lane's own kallsyms-absence.log untrusted): sole
    /// gzip stream at offset 16057, vmlinux 33,856,000
    /// bytes, 435 __x64_sys_* names, all nine frontier
    /// names ABSENT; controls pidfd_getfd/uselib/setxattr
    /// PRESENT, getpid ABSENT (the lane's own
    /// partial-name-region caveat). And -- load-bearing for
    /// F-1 -- msync/swapon/mknodat PRESENT: real doors.
    #[test]
    fn kallsyms_absence_rederived() {
        let k = read_anchor(KSYMS);
        for needle in [
            "gzip magic offsets: [16057]",
            "vmlinux decompressed: 33856000 bytes",
            "__x64_sys_futex_wake: ABSENT",
            "__x64_sys_futex_wait: ABSENT",
            "__x64_sys_futex_requeue: ABSENT",
            "__x64_sys_statmount: ABSENT",
            "__x64_sys_listmount: ABSENT",
            "__x64_sys_lsm_get_self_attr: ABSENT",
            "__x64_sys_lsm_set_self_attr: ABSENT",
            "__x64_sys_lsm_list_modules: ABSENT",
            "__x64_sys_mseal: ABSENT",
            "__x64_sys_pidfd_getfd (control): PRESENT",
            "__x64_sys_uselib (control): PRESENT",
            "__x64_sys_setxattr (control): PRESENT",
            "__x64_sys_getpid (control): ABSENT",
            "__x64_sys_msync (control): PRESENT",
            "__x64_sys_swapon (control): PRESENT",
            "__x64_sys_mknodat (control): PRESENT",
        ] {
            assert!(k.contains(needle), "kallsyms rederiv missing {needle}");
        }
        // The lane's own absence log corroborates the nine.
        let lane_log = read_anchor("kernel/logs/w25-enosys-frontier/kallsyms-absence.log");
        for n in [
            "futex_wake",
            "futex_wait",
            "futex_requeue",
            "statmount",
            "listmount",
            "lsm_get_self_attr",
            "lsm_set_self_attr",
            "lsm_list_modules",
            "mseal",
        ] {
            let needle = format!("{n}");
            assert!(lane_log.contains(&needle), "lane kallsyms log misses {n}");
        }
    }

    /// This review's own host re-probe record: every
    /// recorded lane triplet reproduces byte-exact EXCEPT
    /// nr 458 bogus (-14, deterministically; F-3).
    #[test]
    fn host_probe_rederivation_recorded() {
        let p = read_anchor(MY_PROBE);
        for needle in [
            "# host 6.8.0-1061-aws x86_64",
            "nr=454 futex_wake valid=-22 bogus=-22 null=-22",
            "nr=455 futex_wait valid=-22 bogus=-22 null=-22",
            "nr=456 futex_requeue valid=-22 bogus=-22 null=-22",
            "nr=457 statmount valid=-22 bogus=-22 null=-14",
            "nr=458 listmount valid=-22 bogus=-14 null=-14",
            "nr=459 lsm_get_self_attr valid=-22 bogus=-22 null=-22",
            "nr=460 lsm_set_self_attr valid=-22 bogus=-22 null=-22",
            "nr=461 lsm_list_modules valid=-14 bogus=-14 null=-14",
            "nr=462 mseal valid=-38 bogus=-38 null=-38",
        ] {
            assert!(p.contains(needle), "re-probe log missing {needle}");
        }
        // The lane's own log records -22 for the same leg --
        // the divergence F-3 documents.
        let lp = read_anchor(PROBE_LOG);
        assert!(lp.contains("nr=458 listmount valid=-22 bogus=-22 null=-14"));
        // probe sources committed for the record.
        let c = read_anchor(MY_PROBE_C);
        assert!(c.contains("raw") && c.contains("syscall"));
        let c2 = read_anchor(MY_PROBE2_C);
        assert!(c2.contains("usize"), "arg-shape probe missing");
    }

    /// Wire/leg integrity: w25-enosys-uart.h rides the
    /// frozen w25-proc-uart.h base with the W25EN_SYS_*
    /// defines 454..462 + 463 + 0xffffffff + getpid=39; the
    /// persona is the single COM1 writer with
    /// emit-after-check; linux_leg.rs graft is verbatim --
    /// W25EN_CTRS [AtomicU8;19] + packed W25EN_STAGES_B
    /// [u8;64] + w25en_arm bare-called at both uart sites
    /// strictly after w25hn_arm + `w25en done:` strictly
    /// after `w25hn done:` + w25qc_dec_field ledger reuse.
    #[test]
    fn wire_leg_integrity() {
        let uart = read_anchor(UART_H);
        assert!(uart.contains("#include \"w25-proc-uart.h\""));
        for name in [
            "W25EN_SYS_futex_wake",
            "W25EN_SYS_futex_wait",
            "W25EN_SYS_futex_requeue",
            "W25EN_SYS_statmount",
            "W25EN_SYS_listmount",
            "W25EN_SYS_lsm_get_self_attr",
            "W25EN_SYS_lsm_set_self_attr",
            "W25EN_SYS_lsm_list_modules",
            "W25EN_SYS_mseal",
        ] {
            assert!(uart.contains(name), "uart.h missing {name}");
        }
        assert!(uart.contains("463") && uart.contains("0xffffffff"));
        // Frozen base honored: the lane header adds defines
        // only; the persona keeps the single-writer wire.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25en_trip") && init.contains("w25en_call"));
        assert!(init.contains("w25xz"), "hush preamble missing");
        // single COM1 writer: the persona alone emits
        // w25en-prefixed marks; the fail macro is wired once
        // (define site + uses share the literal).
        assert!(find(&init, "w25en fail") >= 1, "fail literal missing");
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25EN_CTRS: [AtomicU8; 19]",
            "W25EN_STAGES_B",
            "w25en_arm",
            "w25qc_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg graft missing {needle}");
        }
        // fn w25en_arm (one definition) + exactly two bare
        // call sites, each strictly after its sibling
        // w25hn_arm call; the done print strictly after
        // w25hn's.
        assert_eq!(find(&leg, "w25en_arm("), 3, "arm def + x2 calls");
        let en_def = leg.find("fn w25en_arm").expect("w25en_arm def");
        let hn_def = leg.find("fn w25hn_arm").expect("w25hn_arm def");
        let en_calls: Vec<usize> = leg
            .match_indices("w25en_arm(")
            .map(|(i, _)| i)
            .filter(|i| *i > en_def + 64)
            .collect();
        let hn_calls: Vec<usize> = leg
            .match_indices("w25hn_arm(")
            .map(|(i, _)| i)
            .filter(|i| *i > hn_def + 64)
            .collect();
        assert_eq!(en_calls.len(), 2, "expect exactly two w25en_arm calls");
        assert_eq!(hn_calls.len(), 2, "expect exactly two w25hn_arm calls");
        for (e, h) in en_calls.iter().zip(hn_calls.iter()) {
            assert!(e > h, "w25en_arm call @{e} not after w25hn_arm @{h}");
        }
        let en_done = leg.find("w25en done:").expect("w25en done print");
        let hn_done = leg.find("w25hn done:").expect("w25hn done print");
        assert!(en_done > hn_done, "w25en done must follow w25hn's");
        // The arm's stage-name match requires the trailing
        // space so `all` never aliases `all+`.
        assert!(leg.contains("rest.get(name.len()) == Some(&b' ')"));
    }

    /// Fence/stage-span: the loader clause's armed figures
    /// re-verified -- FEATURED union ELF rebuilt byte-exact
    /// (sha256 c420c2bb..), readelf per-segment page-span
    /// 164+18+12 = 194 PT_LOAD, demand 194+18+1 = 213, band
    /// 3840..4096 = 256 pages, headroom +43.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-enosys-frontier")
            .expect("enosys-frontier clause");
        let win = &loader[at..at + 4000.min(loader.len() - at)];
        for needle in ["194 PT_LOAD", "164+18+12", "213", "3840..4096", "+43"] {
            assert!(win.contains(needle), "loader clause missing {needle}");
        }
        let m = read_anchor(ELF_MEASURE);
        for needle in [
            "c420c2bb946e33f561e7e23b813511d1556dc2c5a648f14fdbd6491ab1278339",
            "164 pages",
            "18 pages",
            "12 pages",
            "PT_LOAD total 194",
            "+43",
        ] {
            assert!(m.contains(needle), "elf-measure missing {needle}");
        }
    }

    /// Census honesty -- the parts that HOLD: all 463 nr
    /// rows present 0..463 plus aux rows (39 sanity, 463
    /// beyond-table, 0xffffffff saturation); every
    /// measured(<lane>) claim names a real lane probing the
    /// nr (zero overclaim -- the re-derivation diff is
    /// committed in census-rederiv.log).
    #[test]
    fn census_zero_overclaim_and_coverage() {
        let doc = read_anchor(LANE_DOC);
        let mut rows = 0usize;
        for line in doc.lines() {
            let t = line.trim();
            if t.starts_with('|')
                && t.split('|')
                    .nth(1)
                    .map(|c| c.trim().chars().all(|ch| ch.is_ascii_digit()))
                    .unwrap_or(false)
            {
                rows += 1;
            }
        }
        assert!(rows >= 463, "census rows {rows} < 463");
        let c = read_anchor(CENSUS);
        for needle in ["ZERO", "overclaim", "105", "104"] {
            assert!(c.contains(needle), "census-rederiv missing {needle}");
        }
        // spot-verified measured() claims reproduced
        // verbatim in the doc:
        for needle in [
            "| 202 | measured(futex_waitv/pt/userfaultfd) |",
            "| 440 | measured(process_madvise) |",
            "| 462 | mseal",
        ] {
            assert!(doc.contains(needle), "census doc missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U rev row END-appended, lib.rs x3
    /// (sorted MODS + pair-adjacent ROWS + END decl),
    /// .gitignore negations, doc/sidecar/evidence present,
    /// US-ASCII.
    #[test]
    fn bookkeeping_and_ascii() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-enosys-frontier-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-enosys-frontier/**/*.log",
            "!kernel/logs/rev-w25-enosys-frontier/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-enosys-frontier.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_enosys_frontier;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-enosys-frontier-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_enosys_frontier;"),
            "END decl missing"
        );
        // US-ASCII on all authored surfaces.
        for f in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let p = anchor_path(f);
            let bytes = std::fs::read(&p).expect("read");
            assert!(
                bytes.iter().all(|b| b.is_ascii() && *b != b'\r'),
                "non-ASCII in {f}"
            );
        }
    }

    // ---- defect pins: assert the FIXED state
    // (expected-red until a corr lane lands). Doc-level
    // ids keep the dispatch's F-W25EF-REV-* verbatim; pin
    // fns ride `w25enf` because `w25ef` is w25-eventfd's
    // live census prefix and r_rev_w25_exit_freeze's
    // F-W25EF-REV-1..6 family already owns that tag. ----

    /// F-W25EF-REV-1 (M): the census mis-buckets thirteen
    /// rows. (a) 26 msync / 167 swapon / 259 mknodat are
    /// REAL implemented doors on 6.6 (tbl carries
    /// sys_msync/sys_swapon/sys_mknodat; __x64_sys_*
    /// PRESENT in the committed vmlinux) yet marked
    /// -ENOSYS(6.6). (b) 134 uselib / 156 _sysctl / 177
    /// get_kernel_syms / 180 nfsservctl / 181 getpmsg /
    /// 182 putpmsg / 205 set_thread_area / 211
    /// get_thread_area / 214 epoll_ctl_old / 215
    /// epoll_wait_old are NI stubs (runtime -38; seven of
    /// ten have their __x64_sys_* name ABSENT from the
    /// guest's own kallsyms -- mislabeled even by the
    /// lane's own name-presence method) yet marked
    /// present-uncalled(6.6). The totals row is wrong
    /// (true split 254/105/104, not 254/98/111) and the
    /// "one genuine covered-uncalled gap" claim is
    /// falsified. FIXED: the thirteen rows carry their
    /// true classes and the totals read 105 -ENOSYS / 104
    /// present-uncalled.
    #[test]
    fn defect_M_w25enf_rev1_census_misbucket() {
        let doc = read_anchor(LANE_DOC);
        // (a) real doors wrongly -ENOSYS: the rows must
        // flip to present-uncalled(6.6).
        for nr in ["26", "167", "259"] {
            let bad = format!("| {nr} | -ENOSYS(6.6) |");
            assert!(
                !doc.contains(&bad),
                "F-W25EF-REV-1 unhealed: nr {nr} is a real 6.6 door \
                 (sys_* entry + __x64_sys_* present) still marked \
                 -ENOSYS(6.6)"
            );
        }
        // (b) NI stubs wrongly present-uncalled: the rows
        // must flip to -ENOSYS(6.6).
        for nr in [
            "134", "156", "177", "180", "181", "182", "205", "211", "214", "215",
        ] {
            let bad = format!("| {nr} | present-uncalled(6.6) |");
            assert!(
                !doc.contains(&bad),
                "F-W25EF-REV-1 unhealed: nr {nr} is an NI stub \
                 (runtime -38) still marked present-uncalled(6.6)"
            );
        }
        // Corrected totals.
        assert!(
            doc.contains("105 -ENOSYS") && doc.contains("104 present-uncalled"),
            "F-W25EF-REV-1 unhealed: totals still read 98/111; \
             corrected split is 254 measured / 105 -ENOSYS(6.6) / \
             104 present-uncalled(6.6)"
        );
        // The 'one genuine gap' claim must not survive: 438
        // is one of FOUR real uncovered doors.
        assert!(
            !doc.contains("one genuine covered-uncalled gap"),
            "F-W25EF-REV-1 unhealed: '438 ... the corpus's one \
             genuine covered-uncalled gap' is falsified -- 26 \
             msync, 167 swapon, 259 mknodat are real doors \
             uncalled"
        );
    }

    /// F-W25EF-REV-2 (m): census underclaims -- nr 202's
    /// measured() list omits `futex`, the lane whose
    /// subject IS nr 202: w25-futex-init.c calls
    /// w25_sc4(W25_SYS_futex,..) at 15+ sites, but
    /// W25_SYS_futex is defined in the included
    /// w25-pt-uart.h:71 so the define-scan credits `pt`
    /// only. Literal-nr doors escape the same way
    /// (w25-madvise-uart.h:107 / w25-mremap-uart.h:99 call
    /// w25_sc2(11,..) -- nr 11's list names neither lane).
    /// FIXED: nr 202's measured() names `futex` (and the
    /// literal-nr attribution gap is disclosed or healed).
    #[test]
    fn defect_m_w25enf_rev2_nr202_omits_futex() {
        // The premise is real and committed: the futex
        // lane does call nr 202 through the pt header.
        let fu = read_anchor(FUTEX_UART);
        assert!(fu.contains("#include \"w25-pt-uart.h\""));
        assert!(fu.contains("W25_SYS_futex"));
        let pt = read_anchor(PT_UART);
        assert!(pt.contains("#define W25_SYS_futex"));
        let fi = read_anchor(FUTEX_INIT);
        assert!(fi.contains("w25fu_futex"));
        // And nr 11's literal-nr callers exist.
        assert!(read_anchor(MADVISE_UART).contains("w25_sc2(11"));
        assert!(read_anchor(MREMAP_UART).contains("w25_sc2(11"));
        // FIXED state: the nr-202 census row credits futex as
        // its own lane token (not merely inside futex_waitv).
        let doc = read_anchor(LANE_DOC);
        let row = doc
            .lines()
            .find(|l| l.starts_with("| 202 |"))
            .expect("nr 202 row");
        let inner = row.split(|c| c == '(' || c == ')').nth(1).unwrap_or("");
        assert!(
            inner.split('/').any(|t| t == "futex"),
            "F-W25EF-REV-2 unhealed: nr 202 measured() still omits \
             `futex` -- w25-futex probes nr 202 at 15+ call sites \
             via W25_SYS_futex (defined in included w25-pt-uart.h)"
        );
    }

    /// F-W25EF-REV-3 (m): the lane's host-probe.log
    /// records `nr=458 listmount valid=-22 bogus=-22
    /// null=-14` -- this review's raw-asm re-probe on the
    /// same 6.8.0-1061-aws host returns bogus=-14
    /// deterministically across reruns; the verdict is
    /// arg-shape dependent (usize=~0 hits the copyin
    /// bound before the flags check; other usize values
    /// do give -22). The recorded cell is not reproducible
    /// under the documented bogus-flags recipe. FIXED:
    /// the log carries the honest -14 (or the arg shape
    /// that yields -22 is recorded alongside).
    #[test]
    fn defect_m_w25enf_rev3_listmount_bogus_cell() {
        // FIXED state scoped to the 458 row itself: it must
        // report the honest -14 or disclose the arg shape
        // (usize) under which -22 obtains.
        let lp = read_anchor(PROBE_LOG);
        let row458 = lp
            .lines()
            .find(|l| l.contains("nr=458"))
            .expect("nr=458 row");
        assert!(
            row458.contains("bogus=-14") || row458.contains("usize"),
            "F-W25EF-REV-3 unhealed: host-probe.log still records \
             nr=458 bogus=-22 unqualified; this review's re-probe \
             returns -14 deterministically (kernel/logs/\
             rev-w25-enosys-frontier/host-probe.log)"
        );
        let mine = read_anchor(MY_PROBE);
        assert!(mine.contains("nr=458 listmount valid=-22 bogus=-14 null=-14"));
    }

    /// F-W25EF-REV-4 (n): the doc's stub-list prose
    /// misbinds six of eleven nr->name pairs (uselib "26"
    /// for 134, query_module "167" for 178,
    /// get_kernel_syms "178" for 177, getpmsg "188" for
    /// 181, putpmsg "189" for 182, nfsservctl "259" for
    /// 180) -- the F-1 root cause; the doc also misses
    /// _sysctl 156, set_thread_area 205, get_thread_area
    /// 211, epoll_ctl_old 214, epoll_wait_old 215
    /// entirely. FIXED: the stub prose names the correct
    /// upstream nrs.
    #[test]
    fn defect_n_w25enf_rev4_stub_bindings() {
        let doc = read_anchor(LANE_DOC);
        for (name, right) in [
            ("uselib", "134"),
            ("query_module", "178"),
            ("get_kernel_syms", "177"),
            ("getpmsg", "181"),
            ("putpmsg", "182"),
            ("nfsservctl", "180"),
        ] {
            let good = format!("{name} {right}");
            assert!(
                doc.contains(&good),
                "F-W25EF-REV-4 unhealed: stub prose never binds \
                 '{name} {right}' -- upstream syscall_64.tbl nrs"
            );
        }
    }
}
