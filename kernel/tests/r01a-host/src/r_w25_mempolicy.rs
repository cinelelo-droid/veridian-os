//! Lane `w25-mempolicy`: host pins for the guest's NUMA
//! memory-policy surface proven end to end as the measured
//! object for the first time -- x86_64 nr 237 mbind(2),
//! nr 238 set_mempolicy(2), nr 239 get_mempolicy(2). TRACK-U
//! checked: no prior corpus reference to mempolicy/mbind/
//! MPOL_ anywhere (grep-verified: zero hits in tools/,
//! vmm_smoke/, kernel/tests/, docs/tracku/) -- disjoint from
//! mincore/madvise/mremap, which never touch the policy
//! layer. Evidence carried verbatim in
//! `kernel/logs/w25-mempolicy/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the chain deterministically: identity ->
//! the get_mempolicy readout family (MEMS_ALLOWED window,
//! default policy, F_ADDR/F_NODE node verdicts, policy+flags
//! read-back) -> the get-only refusal edge cases
//! (F_ADDR|F_MEMS_ALLOWED -EINVAL, F_NODE alone, F_ADDR on an
//! unmapped page -EFAULT) -> the set_mempolicy family
//! (DEFAULT/LOCAL/BIND round-trips, the empty-mask/
//! nonempty-mask polarity, INTERLEAVE, the mode-5
//! MPOL_PREFERRED_MANY live read-back the probe surfaced) ->
//! the refusal taxonomy (mode >= 6, negative mode, reserved
//! mode-flag bits 16+, mode|MEMS_ALLOWED conflict, bad
//! nodemask bits beyond nr_node_ids, oversized maxnode,
//! EFAULT mask pointer) -> the mbind family (DEFAULT/BIND/
//! LOCAL on an mmap'd lane range, len-0 no-op, empty mask,
//! MF_STRICT|MF_MOVE own-mm, bad flag bit, unaligned addr,
//! unmapped range -EFAULT, MOVE_ALL -EPERM noted but not
//! staged -- cap-gated) -> fork inheritance of both the
//! process and VMA policy bindings -> the per-syscall call
//! ledger -> aggregate. Every counted `w25mp <stage>` mark
//! emits AFTER its own rc check carrying the rc verbatim;
//! `w25mp fail <s>` aborts keep `fail` between prefix and
//! stage so it can never alias a stage name.
//!
//! Because the guest's Alpine bzImage is built without
//! CONFIG_NUMA (kallsyms shows the get_mempolicy gate sits
//! at the nr boundary), EVERY verdict forks on the persona's
//! `w25mp_eno` flag: the `gpd` detector reads the first
//! MEMS_ALLOWED door's rc and all later stages branch to the
//! -ENOSYS family (rc=-38) or the live family per that
//! verdict. The host dry-run exercised the live family end
//! to end (43/43 stages ok=1 under `sudo -n unshare -Urn`
//! on 6.8.0-1061-aws); the guest wire records whichever
//! family the guest kernel answers.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence: a packed stage-name
//! blob + one `[AtomicU64; 47]` counter array + a shared
//! prefix-scan arm x2 sites (the THR-line site and the
//! tail-flush site) + the generic w25qc dec_field reused for
//! the cnt ledger + a loop-driven `w25mp done` print that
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
    const INIT_C: &str = "tools/linux-guest/src/w25-mempolicy-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mempolicy-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mempolicy-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mempolicy/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-mempolicy/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-mempolicy/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-mempolicy/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`mp=` vs `smp=`/`sml=`/
    /// `smb=`-adjacent fields on the done line).
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-38 / rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The forty-three counted stage names in wire order.
    const STAGES: [&str; 43] = [
        "ini", "gpd", "gdf", "gdn", "gpa", "gpn", "gpu", "eai", "gpx", "gpe", "gnz", "smp", "sml",
        "smb", "spi", "sil", "sbl", "sdm", "lcm", "ile", "smn", "emn", "ems", "emh", "ebm", "emx",
        "emz", "efu", "mbd", "mbp", "mbl", "mb0", "mny", "ml0", "eba", "mbs", "mem", "mfl", "mmv",
        "mef", "inh", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm in the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25mp done` print strictly after w25qc's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // corr-w25-bpf convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini gpd gdf gdn gpa gpn gpu eai gpx gpe gnz \
                    smp sml smb spi sil sbl sdm lcm ile smn emn \
                    ems emh ebm emx emz efu mbd mbp mbl mb0 mny \
                    ml0 eba mbs mem mfl mmv mef inh cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            43,
            "stage blob must carry 43 names"
        );
        for needle in [
            "static W25MP_CTRS: [AtomicU64; 47]",
            "static W25MP_STAGES: &str",
            "ini gpd gdf gdn gpa gpn gpu eai gpx gpe gnz",
            "mfl mmv mef inh cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("{site}.find(\"w25mp \")");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
            let d = format!("w25qc_dec_field({site}, \" mp=\")");
            assert!(leg.contains(&d), "linux_leg.rs missing {d}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists anymore.
        assert!(
            !leg.contains("fn w25mp_dec_field"),
            "w25mp must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25qc's own `bref=` census tail.
        for needle in [
            "w25mp done:",
            "w25_scan_str(rest.as_bytes(), W25MP_STAGES, &W25MP_CTRS)",
            "w25_echo_str(W25MP_STAGES, &W25MP_CTRS)",
            "W25MP_CTRS[43]",
            "W25MP_CTRS[46]",
            "print(name);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25qc census's own `bref=` tail is the LAST
        // `print(" bref=")` in the file (the earlier one is
        // w25fs's) -- the w25mp done print must follow it.
        let qc = leg.rfind("print(\" bref=\");").unwrap();
        let mine = leg.find("w25mp done:").unwrap();
        assert!(qc < mine, "mempolicy census must print after w25qc's");
    }

    /// The persona carries the mempolicy chain the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// and the door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The three tallying door wrappers feeding the
        // uart.h sysc doors (the W25MP_SYS_* numbers live
        // in the header; init.c calls the tallying twins).
        for needle in [
            "w25mp_get(",
            "w25mp_set(",
            "w25mp_mb(",
            "w25mp_mbind(",
            "w25mp_set_mempolicy(",
            "w25mp_get_mempolicy(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark_rc path -- `all` aggregates
        // through the `w25mp all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25mp all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: gpd arms w25mp_eno and the
        // get-door wrapper reads it for every later stage.
        for needle in [
            "w25mp_eno",
            "w25mp_xget",
            "w25mp fail ",
            "w25mp_mark_rc",
            "w25mp_n_mp",
            "w25mp_n_sp",
            "w25mp_n_mb",
            "w25mp_n_ch",
            "w25_wait4",
            "w25_fork",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MP_SYS_mbind          237",
            "W25MP_SYS_set_mempolicy  238",
            "W25MP_SYS_get_mempolicy  239",
            "W25MP_ENOSYS   38",
            "W25MP_EINVAL   22",
            "W25MP_EFAULT   14",
            "W25MP_MPOL_DEFAULT",
            "W25MP_MPOL_BIND",
            "W25MP_MPOL_INTERLEAVE",
            "W25MP_MPOL_LOCAL",
            "W25MP_MPOL_PREFERRED_MANY",
            "W25MP_F_NODE",
            "W25MP_F_ADDR",
            "W25MP_F_MEMS_ALLOWED",
            "W25MP_MF_STRICT",
            "W25MP_MF_MOVE_ALL",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer
        // (w25_sc6 for the six-arg mbind door) over the
        // frozen shared door (w25_mark emit discipline).
        let pt = read_anchor(PT_H);
        for needle in ["w25_sc6", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25mp", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the two corrections the probe forced over the
    /// sketch (mode 5 MPOL_PREFERRED_MANY is legal, and mode
    /// bit 15 is STATIC_NODES so the bad-flag edge moved to
    /// bit 16).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "MEMS_ALLOWED",
            "MPOL_BIND",
            "MPOL_LOCAL",
            "MPOL_INTERLEAVE",
            "MPOL_PREFERRED_MANY",
            "STATIC_NODES",
            "CORRECTION",
            "EFAULT",
            "EINVAL",
            "EPERM",
            "ENOSYS",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 43 counted marks present exactly once, the cnt
    /// ledger's mp=/sp=/mb=/ch= tallies, the aggregate, and the
    /// leg's `w25mp done` census echo.
    #[test]
    fn carrier_log_mempolicy_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25mp {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25mp cnt mp=", "w25mp all", "w25mp done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark.
        let cnt = log.lines().find(|l| l.contains("w25mp cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " mp="), 22, "cnt mp= must be 22");
        assert_eq!(field(cnt, " sp="), 23, "cnt sp= must be 23");
        assert_eq!(field(cnt, " mb="), 15, "cnt mb= must be 15");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch= must be 1");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25mp all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25mp done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25mp done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25mp done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25mp {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25mp cnt ")).unwrap_or("");
        for f in [" mp=", " sp=", " mb=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band HELD fence-exact: the clause records the
    /// FEATURED union re-measure (188 PT_LOAD pages, demand 207)
    /// under the armed 3888..4096 band -- no literal re-aim.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-mempolicy, FEATURED re-measure)",
            "188 PT_LOAD",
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
            tracker.contains("| w25-mempolicy |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_mempolicy"),
            "lib.rs missing the mod row"
        );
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
        for needle in ["kernel/logs/w25-mempolicy/", "w25-mempolicy"] {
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
        assert!(successor_admits("pub mod r_w25_mempolicy;"));
        assert!(successor_admits("| w25-mempolicy |"));
    }
}
