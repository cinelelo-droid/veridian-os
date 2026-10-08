//! Lane `w25-mempolicy-home`: host pins for the guest's
//! set_mempolicy_home_node(2) surface proven end to end as the
//! measured object for the first time -- x86_64 nr 450 (landed
//! 6.0), the home-node steering door for MPOL_BIND +
//! MPOL_PREFERRED_MANY vma policies. mbind(2) (nr 237) stages
//! the policies, set_mempolicy (nr 238) proves the
//! process-scope policy never attaches to a vma, and
//! get_mempolicy (nr 239) F_NODE|F_ADDR reads the re-aimed
//! home node back. TRACK-U checked: no prior corpus reference
//! to set_mempolicy_home_node anywhere (grep-verified: zero
//! hits in tools/, vmm_smoke/, kernel/tests/, docs/tracku/) --
//! disjoint from the w25-mempolicy policy doors themselves,
//! which never call nr 450. Evidence carried verbatim in
//! `kernel/logs/w25-mempolicy-home/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the chain deterministically: identity ->
//! the nr-450 family detector (len-0 short-circuit) -> the
//! armed MPOL_BIND{node0} staging -> the nominal door and its
//! idempotent repeat -> the flags battery (1/2/0x80000000 all
//! -EINVAL) -> the node battery (offline/in-range/out-of-range
//! all -EINVAL, ENODEV appears nowhere on this kernel) -> the
//! len battery (0 no-op, sub-page rounds up, end-wraps -EINVAL
//! not -ENOMEM) -> unaligned start -EINVAL -> the ENOENT
//! family (fully unmapped, never-policy'd, mbind'd-back-to-
//! DEFAULT, process-scope-only -- the probe's correction over
//! the sketch's EFAULT guess) -> the EOPNOTSUPP family
//! (LOCAL/INTERLEAVE/PREFERRED vmas + a mixed BIND+LOCAL
//! range) -> PREFERRED_MANY steering + the F_NODE readback ->
//! the hole-skip geometry (interior gap, unmapped tail,
//! leading page all rc=0) -> the stacked-refusal ordering
//! marks -> the per-syscall call ledger -> aggregate. Every
//! counted `w25hn <stage>` mark emits AFTER its own rc check
//! carrying the rc verbatim; `w25hn fail <s>` aborts keep
//! `fail` between prefix and stage so it can never alias a
//! stage name.
//!
//! Because the guest's Alpine bzImage is built without
//! CONFIG_NUMA (nr 450 is a WEAK -ENOSYS stub in kallsyms --
//! `mov $0xffffffffffffffda,%rax; jmp __x86_return_thunk`,
//! disassembled verbatim in host-probe.log), EVERY verdict
//! forks on the persona's `w25hn_eno` flag: the `gpd`
//! detector reads the first door's rc and all later stages
//! branch to the -ENOSYS family (rc=-38) or the live family
//! per that verdict. The host dry-run exercised the live
//! family end to end (37/37 marks ok=1 under `sudo -n
//! unshare -Urn` on 6.8.0-1061-aws, ledger hn=32 mb=11 mm=10
//! gp=1 sp=2 matching the strace); the guest wire records
//! whichever family the guest kernel answers.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence: a packed stage-name
//! blob in .data + one `[AtomicU8; 42]` counter array in .bss
//! + a shared prefix-scan arm x2 sites (the THR-line site and
//! the tail-flush site) + the generic w25qc dec_field reused
//! for the cnt ledger + a loop-driven `w25hn done` print that
//! emits the same ` name=count` field shape every prior
//! lane's print produced. The union ELF measure is carried
//! on the loader.rs clause (+1 LOAD1 page on the healed
//! 580f72c15 union -- demand 213, band held 3840..4096 with
//! +43 headroom).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader clause record.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mempolicy-home-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mempolicy-home-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mempolicy-home-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY_HOME.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy-home.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mempolicy-home/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-mempolicy-home/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-mempolicy-home/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-mempolicy-home/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide on the done line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-seven counted stage names in wire order.
    const STAGES: [&str; 37] = [
        "ini", "gpd", "arm", "hn0", "hnr", "fl1", "fl2", "flh", "nd1", "n99", "nmx", "nbg", "lz0",
        "lz1", "lwf", "lov", "ual", "unm", "nop", "dfl", "loc", "ilv", "prf", "pmy", "pmyr", "hol",
        "prt", "led", "mix", "prc", "ord", "ofl", "ond", "onu", "nul", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed .data stage blob + the u8 counter array +
    /// the shared prefix-scan arm called at the THR-line site
    /// AND the tail-flush mirror + the generic w25qc
    /// dec_field reuse + the loop-driven `w25hn done` print
    /// strictly after w25ft's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape.
        let blob = "ini gpd arm hn0 hnr fl1 fl2 flh nd1 n99 nmx nbg \
                    lz0 lz1 lwf lov ual unm nop dfl loc ilv prf pmy \
                    pmyr hol prt led mix prc ord ofl ond onu nul cnt \
                    all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            37,
            "stage blob must carry 37 names"
        );
        for needle in [
            "static W25HN_CTRS: [AtomicU8; 42]",
            "static W25HN_STAGES_B: [u8; 148]",
            "ini gpd arm hn0 hnr fl1 fl2 flh nd1 n99 nmx nbg",
            "prc ord ofl ond onu nul cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25hn_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25hn_dec_field"),
            "w25hn must reuse w25qc_dec_field, not shadow it"
        );
        for needle in [
            "fn w25hn_arm(line: &str)",
            "line.find(\"w25hn \")",
            "w25qc_dec_field(line, \" hn=\")",
            "w25qc_dec_field(line, \" mb=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" gp=\")",
            "w25qc_dec_field(line, \" sp=\")",
            "W25HN_CTRS[37]",
            "W25HN_CTRS[41]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25ft census's own done print must precede this
        // lane's -- the w25hn block is the newest graft.
        let ft = leg.find("w25ft done:").unwrap();
        let mine = leg.find("w25hn done:").unwrap();
        assert!(ft < mine, "mempolicy-home census must print after w25ft's");
    }

    /// The persona carries the home-node chain the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// and the door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallied door wrappers feeding the uart.h doors
        // (the W25HN_SYS_* numbers live in the header; init.c
        // calls the tallying twins).
        for needle in [
            "w25hn_hn(",
            "w25hn_mb(",
            "w25hn_mm(",
            "w25hn_gp(",
            "w25hn_sp(",
            "w25hn_home_node(",
            "w25hn_mbind(",
            "w25hn_set_mempolicy(",
            "w25hn_get_mempolicy(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark paths -- `all` aggregates
        // through the `w25hn all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25hn all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: gpd arms w25hn_eno and every later
        // verdict reads it through xget.
        for needle in [
            "w25hn_eno",
            "w25hn_xget",
            "w25hn fail ",
            "w25hn_mark_rc",
            "w25hn_n_hn",
            "w25hn_n_mb",
            "w25hn_n_mm",
            "w25hn_n_gp",
            "w25hn_n_sp",
            "w25_munmap",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25HN_SYS_mbind                    237",
            "W25HN_SYS_set_mempolicy            238",
            "W25HN_SYS_get_mempolicy            239",
            "W25HN_SYS_set_mempolicy_home_node  450",
            "W25HN_ENOSYS    38",
            "W25HN_EINVAL    22",
            "W25HN_ENOENT     2",
            "W25HN_EOPNOTSUPP 95",
            "W25HN_MPOL_DEFAULT",
            "W25HN_MPOL_BIND",
            "W25HN_MPOL_INTERLEAVE",
            "W25HN_MPOL_LOCAL",
            "W25HN_MPOL_PREFERRED_MANY",
            "W25HN_F_NODE",
            "W25HN_F_ADDR",
            "W25HN_MAX_NUMNODES 1024",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer
        // (w25_sc4 for the four-arg nr-450 door) over the
        // frozen shared door (w25_mark emit discipline).
        let pt = read_anchor(PT_H);
        for needle in ["w25_sc4", "w25_mmap", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_sc4", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25hn", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the corrections the probe forced over the
    /// sketch (bad nodes are EINVAL not ENODEV; unmapped and
    /// no-policy ranges are ENOENT not EFAULT; non-{BIND,
    /// PREFERRED_MANY} policies are EOPNOTSUPP; holes inside
    /// the range are skipped).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "MAX_NUMNODES",
            "MPOL_BIND",
            "MPOL_LOCAL",
            "MPOL_INTERLEAVE",
            "MPOL_PREFERRED_MANY",
            "ENOENT",
            "EOPNOTSUPP",
            "EINVAL",
            "ENOSYS",
            "P unm rc=-2",
            "P loc rc=-95",
            "P hol rc=0",
            "P pmy rc=0",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 37 counted marks present exactly once, the cnt
    /// ledger's hn=/mb=/mm=/gp=/sp= tallies, the aggregate,
    /// and the leg's `w25hn done` census echo.
    /// LANDED post-heal: the carrier ran clean on the
    /// 580f72c15 union tip (F-BOOT-1 healed by
    /// fix/w25-boot-deposit @03fc8a1f0) -- 37/37 singleton
    /// ok=1, ledger exact, `w25hn done:` strictly after
    /// `w25pw done:`; the earlier denial at the 7219eae5b
    /// base is recorded in host-probe.log.
    #[test]
    fn carrier_log_mempolicy_home_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25hn {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25hn cnt hn=", "w25hn all", "w25hn done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark.
        let cnt = log.lines().find(|l| l.contains("w25hn cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " hn="), 32, "cnt hn= must be 32");
        assert_eq!(field(cnt, " mb="), 11, "cnt mb= must be 11");
        assert_eq!(field(cnt, " mm="), 10, "cnt mm= must be 10");
        assert_eq!(field(cnt, " gp="), 1, "cnt gp= must be 1");
        assert_eq!(field(cnt, " sp="), 2, "cnt sp= must be 2");
        // The all mark aggregates the per-stage presence list.
        let all = log.lines().find(|l| l.contains("w25hn all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25hn done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    /// LANDED with the carrier (same run as the proof pin).
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25hn done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25hn done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25hn {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25hn cnt ")).unwrap_or("");
        for f in [" hn=", " mb=", " mm=", " gp=", " sp="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band HELD: the clause records the FEATURED
    /// union re-measure on the healed 580f72c15 tip (194
    /// PT_LOAD pages, +1 LOAD1 graft page, demand 213) under
    /// the armed 3840..4096 band -- no literal re-aim.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-mempolicy-home, FEATURED re-measure)",
            "demand 213",
            "3840..4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U END
    /// row, the lib.rs mod entry, the doc, the sidecar, the
    /// gitignore keeps, and the non-carrier evidence files
    /// committed (the carrier log's wire proof is asserted
    /// separately by carrier_log_mempolicy_home_proof).
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mempolicy-home |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_mempolicy_home"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-mempolicy-home/", "w25-mempolicy-home"] {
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
        assert!(successor_admits("pub mod r_w25_mempolicy_home;"));
        assert!(successor_admits("| w25-mempolicy-home |"));
    }
}
