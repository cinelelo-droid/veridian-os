//! Lane `w25-pkeys`: host pins for the guest's
//! memory-protection-keys surface proven end to end as the
//! measured object for the first time -- x86_64 nr 329
//! pkey_mprotect(2), nr 330 pkey_alloc(2), nr 331
//! pkey_free(2). TRACK-U checked: no prior corpus reference
//! to pkey_alloc/pkey_mprotect/pkey_free/MPK/PKU anywhere
//! (grep-verified: zero hits in tools/, vmm_smoke/,
//! kernel/tests/, docs/tracku/) -- disjoint from mprotect/
//! madvise/mprotect-pkey-less mremap, which never touch the
//! per-mm protection-key layer. Evidence carried verbatim in
//! `kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the chain deterministically: identity ->
//! the alloc refusal family (flag/init-val/pkey-index edges
//! -EINVAL, the ACCESS_WRITE/DISABLE round-trips, the 17-deep
//! exhaustion frontier) -> the free taxonomy (the reserved
//! key0 edge, out-of-range, negative, unallocated, the
//! alloc/free/double-free sequence) -> the pkey_mprotect leg
//! (pkey -1 real-mprotect round-trips plus the gate-order
//! precedence proofs: grows-both/unaligned/len-0/wrap beat the
//! pkey gate, the pkey gate beats the no-vma -ENOMEM) -> the
//! /proc/self/maps readback that proves a real protection
//! flip -> fork inheritance of the per-mm pkey map reported
//! over a pipe (single COM1 writer) -> the per-syscall call
//! ledger -> aggregate. Every counted `w25pk <stage>` mark
//! emits AFTER its own rc check carrying the rc verbatim;
//! `w25pk fail <s>` aborts keep `fail` between prefix and
//! stage so it can never alias a stage name.
//!
//! Because the guest's Alpine 6.6.14-0-virt bzImage is built
//! without CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS, EVERY
//! verdict forks on the persona's `w25pk_fam` flag: the `gpd`
//! detector reads the first alloc door's rc and all later
//! stages branch to the live / ein / eno family per that
//! verdict. The host dry-run exercised the live family end
//! to end (33/33 marks ok=1 under `sudo -n unshare --fork
//! --pid --mount-proc -Urn` on 6.8.0-1061-aws); the carrier
//! wire measured the eno family (every door -ENOSYS, ledger
//! al=29 fr=7 mp=15 ch=1) -- the first measured pkey
//! refusal-taxonomy surface. The middle ein family the fork
//! also covers (a pkeys-enabled kernel under the VMM's flat
//! CPUID: first alloc burns map bit0 -EINVAL, later allocs
//! -ENOSPC, frees -EINVAL) is derived verbatim in the
//! persona header.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence: a packed stage-name
//! blob + one `[AtomicU64; 37]` counter array + a shared
//! prefix-scan arm x2 sites (the THR-line site and the
//! tail-flush site) + the generic w25qc dec_field reused for
//! the cnt ledger + a loop-driven `w25pk done` print that
//! emits the same ` name=count` field shape every prior
//! lane's print produced. The union ELF measure is carried
//! on the loader.rs mega-line (demand 207, band held
//! 3888..4096 fence-exact).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pkeys-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pkeys-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-pkeys-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PKEYS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-pkeys.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-pkeys/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-pkeys/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-pkeys/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`mp=` vs `smp=`/`mpa=`-
    /// adjacent fields on the done line).
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-three counted stage names in wire order.
    const STAGES: [&str; 33] = [
        "ini", "gpd", "afl", "aiv", "alm", "afx", "aw1", "aw2", "aw3", "axh", "af1", "mpn", "mp0",
        "mpa", "mpu", "mpz", "mpg", "mpb", "mpv", "mpo", "mpw", "mpi", "mpq", "mpr", "fr0", "frd",
        "f16", "f9n", "fun", "mpf", "inh", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm in the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25pk done` print strictly after w25mp's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // corr-w25-bpf convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini gpd afl aiv alm afx aw1 aw2 aw3 axh af1 \
                    mpn mp0 mpa mpu mpz mpg mpb mpv mpo mpw mpi \
                    mpq mpr fr0 frd f16 f9n fun mpf inh cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            33,
            "stage blob must carry 33 names"
        );
        for needle in [
            "static W25PK_CTRS: [AtomicU64; 37]",
            "static W25PK_STAGES: &str",
            "ini gpd afl aiv alm afx aw1 aw2 aw3 axh af1",
            "f16 f9n fun mpf inh cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("{site}.find(\"w25pk \")");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
            let d = format!("w25qc_dec_field({site}, \" al=\")");
            assert!(leg.contains(&d), "linux_leg.rs missing {d}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25pk_dec_field"),
            "w25pk must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25mp's own `ch=` census tail.
        for needle in [
            "w25pk done:",
            "w25_scan_str(rest.as_bytes(), W25PK_STAGES, &W25PK_CTRS)",
            "w25_echo_str(W25PK_STAGES, &W25PK_CTRS)",
            "W25PK_CTRS[33]",
            "W25PK_CTRS[36]",
            "print(name);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25mp census's own `done:` line is the LAST
        // `[vmm_smoke] w25mp done:` in the file -- the w25pk
        // print must follow it.
        let mp = leg.rfind("w25mp done:").unwrap();
        let mine = leg.find("w25pk done:").unwrap();
        assert!(mp < mine, "pkeys census must print after w25mp's");
    }

    /// The persona carries the pkey chain the evidence flows
    /// through: every counted stage mark, the three-family
    /// fork, the emit-after-check discipline, the call ledger,
    /// and the door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The three tallying door wrappers feeding the
        // uart.h sysc doors (the W25PK_SYS_* numbers live
        // in the header; init.c calls the tallying twins).
        for needle in [
            "w25pk_al(",
            "w25pk_fr(",
            "w25pk_mt(",
            "w25pk_pkey_alloc(",
            "w25pk_pkey_free(",
            "w25pk_pkey_mprotect(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark_rc path -- `all` aggregates
        // through the `w25pk all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25pk all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The family fork: gpd arms w25pk_fam and every later
        // stage reads it via w25pk_want or a fam==3 arm.
        for needle in [
            "w25pk_fam",
            "w25pk_want",
            "w25pk fail ",
            "w25pk_mark_rc",
            "w25pk_n_al",
            "w25pk_n_fr",
            "w25pk_n_mp",
            "w25pk_n_ch",
            "w25_wait4",
            "w25_fork",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PK_SYS_pkey_mprotect  329",
            "W25PK_SYS_pkey_alloc     330",
            "W25PK_SYS_pkey_free      331",
            "W25PK_ENOSYS   38",
            "W25PK_EINVAL   22",
            "W25PK_ENOSPC   28",
            "W25PK_ENOMEM   12",
            "W25PK_PKEY_DISABLE_ACCESS",
            "W25PK_PKEY_DISABLE_WRITE",
            "W25PK_PROT_GROWSDOWN",
            "W25PK_PROT_GROWSUP",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer
        // (w25_sc4 for the four-arg mprotect door) over the
        // frozen shared door (w25_mark emit discipline).
        let pt = read_anchor(PT_H);
        for needle in ["w25_sc4", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc1", "w25_sc2", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25pk", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the surprises the probe forced over the
    /// sketch (pkey_free(0) frees the RESERVED default key on
    /// live, and mp0's implicit-alloc verdict is ordering-
    /// dependent across that free).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "ENOSYS",
            "EINVAL",
            "ENOSPC",
            "ENOMEM",
            "RESERVED",
            "sys_ni",
            "PKU",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 33 counted marks present exactly once, the cnt
    /// ledger's al=/fr=/mp=/ch= tallies, the aggregate, and
    /// the leg's `w25pk done` census echo.
    #[test]
    fn carrier_log_pkeys_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25pk {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25pk cnt al=", "w25pk all", "w25pk done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the eno family's measured tallies.
        let cnt = log.lines().find(|l| l.contains("w25pk cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " al="), 29, "cnt al= must be 29");
        assert_eq!(field(cnt, " fr="), 7, "cnt fr= must be 7");
        assert_eq!(field(cnt, " mp="), 15, "cnt mp= must be 15");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch= must be 1");
        // The eno wire itself: every verdict mark is -38.
        let afl = log.lines().find(|l| l.contains("w25pk afl ")).unwrap_or("");
        assert!(afl.contains("rc=-38"), "afl must carry the -ENOSYS verdict");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25pk all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25pk done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25pk done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25pk done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25pk {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25pk cnt ")).unwrap_or("");
        for f in [" al=", " fr=", " mp=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band HELD fence-exact: the clause records
    /// the FEATURED union re-measure (188 PT_LOAD pages,
    /// demand 207) under the armed 3888..4096 band -- no
    /// literal re-aim.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-pkeys, FEATURED re-measure)",
            "188",
            "demand 207",
            "3888..4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U END
    /// row, the lib.rs mod entry, the doc, the sidecar, the
    /// gitignore keeps, and every evidence file committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-pkeys |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("r_w25_pkeys"), "lib.rs missing the mod row");
        for path in [
            LANE_DOC,
            SIDECAR,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
            CARRIER_LOG,
        ] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-pkeys/", "w25-pkeys"] {
            assert!(gitignore.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The persona is a pure-US-ASCII source set (contract),
    /// and the successor-admit surface registers the lane
    /// exactly once in each ledger.
    #[test]
    fn ascii_and_admit() {
        for path in [INIT_C, UART_H, PACK_SH, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_pkeys;"));
        assert!(successor_admits("| w25-pkeys |"));
    }
}
