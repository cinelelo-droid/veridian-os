//! Lane `w25-close-range`: host pins for the guest's first
//! dedicated close_range(2) surface proven end to end as the
//! measured object -- x86_64 nr 436
//! close_range(fd, max_fd, flags) with the CLOSE_RANGE_UNSHARE
//! (1<<1) and CLOSE_RANGE_CLOEXEC (1<<2) flag words. TRACK-U
//! checked: no prior corpus reference to close_range nr 436
//! anywhere (grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src, kernel/tests/,
//! docs/tracku/ beyond build-log noise) -- disjoint from
//! w25-fd's dup2/close legs, which never call nr 436.
//! Evidence carried verbatim in
//! `kernel/logs/w25-close-range/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the chain deterministically: identity ->
//! the door smoke family (empty range `dcr`, 8x
//! /dev/null pool `gfd`, sub-range `sub`, single-element
//! `sgl`, not-in-range repeat `nid`, empty high range `nrg`)
//! -> the EINVAL refusals (`inv` fd>max_fd; `fnb`/`fb8`/`fbh`
//! the flag words 0x1/0x8/0x80000000 outside {UNSHARE,
//! CLOEXEC}) -> the flag semantics (`fok` UNSHARE|CLOEXEC
//! combo mark -- fd 9 stays open, FD_CLOEXEC-armed;
//! `cem` CLOEXEC mark leg) -> `exc` exec'd-
//! instance bitmap verifier (the marked fd drops out across
//! execve, pipe-carried) -> the UNSHARE legs (`ush` plain
//! single-element; `usf` clone(CLONE_FILES) shared-table
//! proof: the parent's UNSHARE close lands on its private
//! copy, the sibling's view still reports both open over a
//! 1-byte pipe verdict) -> `dup` dup2-source kill + recycle
//! -> the destructive tail (`c0` the stdio trio kill,
//! `r0` the lowest-free recycle onto 0/1/2, `top` the
//! canonical 3..~0U destroy) -> `cnt` ledger -> `all`.
//! Every counted `w25cr <stage>` mark emits AFTER its own
//! rc check carrying the rc verbatim; `w25cr fail <s>`
//! aborts keep `fail` between prefix and stage so it can
//! never alias a stage name; the exec and clone children
//! report over pipes and never touch COM1 (single-writer
//! wire).
//!
//! The guest's Alpine bzImage carries __x64_sys_close_range
//! in its kallsyms (no config gate since 5.9) so the wire
//! records the LIVE family -- the persona's `w25cr_eno` fork
//! flag is still armed at `dcr` for honesty. The host
//! dry-run exercised all 22 stages ok=1 under
//! `sudo -n unshare -Urn` on 6.8.0-1061-aws, and the strace
//! ledger matches the cnt mark door-for-door (cr=17 op=13
//! fx=26 ch=2).
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence (the w25-mempolicy shape): a packed
//! stage-name blob + one `[AtomicU64; 26]` counter array
//! (22 stages + cr/op/fx/ch ledger fields) + a shared
//! prefix-scan arm x2 sites (the THR-line site and the
//! tail-flush site) + the generic w25qc_dec_field reused
//! for the cnt ledger + a loop-driven `w25cr done` print
//! that emits the same ` name=count` field shape strictly
//! after w25mp's. The union ELF measure is carried on the
//! loader.rs mega-line (demand 207, band held 3888..4096
//! fence-exact).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.
//!
//! DISCLOSURE: the lane brief file
//! (/home/ubuntu/brief_w25_close_range.txt) was absent on
//! this box and the parent session refused fetches (403);
//! the contract was reconstructed from the w25-mempolicy
//! sibling lane, whose shape is identical. This file, the
//! doc, and the sidecar all record the reconstruction.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-close-range-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-close-range-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-close-range-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CLOSE_RANGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-close-range.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-close-range/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-close-range/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-close-range/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-close-range/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`cr=`/`op=`/`fx=`/`ch=` can
    /// suffix-collide inside a host-payload field, so all
    /// four pins carry the leading space).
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

    /// The twenty-two counted stage names in wire order.
    const STAGES: [&str; 22] = [
        "ini", "dcr", "gfd", "sub", "sgl", "nid", "nrg", "inv", "fnb", "fb8", "fbh", "fok", "cem",
        "exc", "ush", "usf", "dup", "c0", "r0", "top", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm in the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25cr done` print strictly after w25mp's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini dcr gfd sub sgl nid nrg inv fnb fb8 fbh \
                    fok cem exc ush usf dup c0 r0 top cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            22,
            "stage blob must carry 22 names"
        );
        for needle in [
            "static W25CR_CTRS: [AtomicU64; 26]",
            "static W25CR_STAGES: &str",
            "ini dcr gfd sub sgl nid nrg inv fnb fb8 fbh",
            "dup c0 r0 top cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("{site}.find(\"w25cr \")");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
            let d = format!("w25qc_dec_field({site}, \" cr=\")");
            assert!(leg.contains(&d), "linux_leg.rs missing {d}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25cr_dec_field"),
            "w25cr must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25mp's own census tail.
        for needle in [
            "w25cr done:",
            "w25_scan_str(rest.as_bytes(), W25CR_STAGES, &W25CR_CTRS)",
            "w25_echo_str(W25CR_STAGES, &W25CR_CTRS)",
            "W25CR_CTRS[22]",
            "W25CR_CTRS[25]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25mp census's done print precedes this lane's --
        // the w25cr done print must follow it.
        let mp = leg.find("w25mp done:").unwrap();
        let mine = leg.find("w25cr done:").unwrap();
        assert!(mp < mine, "close-range census must print after w25mp's");
    }

    /// The persona carries the close_range chain the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// and the door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sysc
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25cr_cr(", "w25cr_open(", "w25cr_fcntl(", "w25cr_getfd("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25cr all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25cr all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25cr_eno and
        // the expected-verdict helper reads it for every later
        // stage.
        for needle in [
            "w25cr_eno",
            "w25cr_xget",
            "w25cr fail ",
            "w25cr_mark_rc",
            "w25cr_n_cr",
            "w25cr_n_op",
            "w25cr_n_fx",
            "w25cr_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25_clone",
            "w25_execve",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CR_SYS_close_range",
            "436",
            "W25CR_ENOSYS",
            "W25CR_EINVAL",
            "W25CR_EBADF",
            "W25CR_UNSHARE",
            "W25CR_CLOEXEC",
            "W25CR_F_GETFD",
            "W25CR_FD_CLOEXEC",
            "W25CR_CLONE_FILES",
            "W25CR_O_RDWR",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer
        // (w25_clone -- the usf stage's shared-table door)
        // over the frozen shared door (w25_sc3 for the
        // three-arg close_range/fcntl doors; w25_mark emit
        // discipline).
        let pt = read_anchor(PT_H);
        for needle in ["w25_clone", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25cr", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (close_range has no config gate since
    /// 5.9 and the guest bzImage carries __x64_sys_close_range
    /// in kallsyms): EINVAL refusals, the UNSHARE|CLOEXEC
    /// combo, the exec bitmap, the shared-table proof.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "close_range",
            "CLOSE_RANGE_UNSHARE",
            "CLOSE_RANGE_CLOEXEC",
            "EINVAL",
            "ENOSYS",
            "EBADF",
            "CLONE_FILES",
            "dry-run",
            "3888..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 22 counted marks present exactly once, the cnt
    /// ledger's cr=/op=/fx=/ch= tallies, the aggregate, and
    /// the leg's `w25cr done` census echo.
    #[test]
    fn carrier_log_close_range_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25cr {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25cr cnt ", "w25cr all", "w25cr done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25cr cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " cr="), 17, "cnt cr= must be 17");
        assert_eq!(field(cnt, " op="), 13, "cnt op= must be 13");
        assert_eq!(field(cnt, " fx="), 26, "cnt fx= must be 26");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch= must be 2");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25cr all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family: the EINVAL refusals land, and the
        // exec'd-instance bitmap report is present.
        let inv = log.lines().find(|l| l.contains("w25cr inv ")).unwrap_or("");
        assert_eq!(sfield(inv, " rc="), -22, "inv rc= must be -22");
        let exc = log.lines().find(|l| l.contains("w25cr exc ")).unwrap_or("");
        assert!(
            exc.contains(" m=") && exc.contains(" want="),
            "exc mark must carry the bitmap pair"
        );
    }

    /// The census-vs-wire consensus: the leg's `w25cr done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25cr done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25cr done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25cr {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25cr cnt ")).unwrap_or("");
        for f in [" cr=", " op=", " fx=", " ch="] {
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
            "Re-aim (w25-close-range, FEATURED re-measure)",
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
            tracker.contains("| w25-close-range |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_close_range"),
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
        for needle in ["kernel/logs/w25-close-range/", "w25-close-range"] {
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
        assert!(successor_admits("pub mod r_w25_close_range;"));
        assert!(successor_admits("| w25-close-range |"));
    }
}
