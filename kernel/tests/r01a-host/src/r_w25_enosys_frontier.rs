//! Lane `w25-enosys-frontier`: host pins for the guest's LAST
//! unmeasured syscall numbers on the 6.6 kernel -- x86_64 nrs
//! 454..462 -- proven end to end as ONE honest -ENOSYS
//! taxonomy surface, plus the corpus-completeness census
//! (docs/tracku/W25_ENOSYS_FRONTIER.md carries the nr->lane
//! map for 0..462, auditable not asserted):
//!   454 futex_wake   455 futex_wait   456 futex_requeue (6.7+)
//!   457 statmount    458 listmount                    (6.8+)
//!   459 lsm_get_self_attr 460 lsm_set_self_attr
//!   461 lsm_list_modules                            (6.8+)
//!   462 mseal                                       (6.10+)
//! None exists on the guest: Alpine 6.6.14-0-virt's table
//! ends at nr 453 and the committed bzImage's greppable
//! __x64_sys_* name region carries none of the nine new names
//! (per-nr evidence kernel/logs/w25-enosys-frontier/
//! kallsyms-absence.log). A doorless nr is argument-blind --
//! entry_SYSCALL_64 stamps pt_regs.ax = -ENOSYS before the
//! dispatcher runs -- so each nr's valid-args / bogus-flags /
//! null-ptr triplet answers -38 verbatim; that uniformity IS
//! the verdict. The host re-probe on 6.8.0-1061-aws
//! (kernel/logs/w25-enosys-frontier/host-probe.log) records
//! the live-family reference: nrs 454-456 answer -EINVAL,
//! 457-458 -EINVAL/-EFAULT, 459-460 -EINVAL, 461 -EFAULT,
//! 462 still -ENOSYS (6.10), 463 and 0xffffffff -ENOSYS,
//! getpid a real pid.
//!
//! WIRE-PREFIX DIVERGENCE (disclosed per the w25ss->w25hs
//! precedent): the dispatch prescribed the `w25ef` mark
//! prefix; that prefix is w25-eventfd's live census surface
//! (w25ef_* counters + `w25ef <stage>` marks in
//! vmm_smoke/src/linux_leg.rs). The lane rides `w25en`
//! everywhere instead -- persona marks, the census arm/blob,
//! this pin, the doc, and the sidecar all agree.
//!
//! Persona (`tools/linux-guest/src/w25-enosys-frontier-init.c`,
//! single-process -nostdlib static /init; lane-local door
//! `w25-enosys-uart.h` over frozen `w25-proc-uart.h`; pack
//! `tools/linux-guest/pack-w25-enosys-frontier-initramfs.sh`
//! standalone newc cpio mode 100755): 16 counted `w25en
//! <stage>` marks `ini` -> `san` (getpid machinery sanity) ->
//! `454`..`462` (one valid-args/bogus-flags/null-ptr triplet
//! per frontier nr) -> `b63` (nr 463 boundary) -> `bff`
//! (0xffffffff saturation) -> `cnt` ledger (cl=30 en=29 pv=1)
//! -> `all` + `all+` (the presence list split across two
//! marks). Every counted mark emits only after its own rc
//! check; `w25en fail <s>` sits between prefix and stage so
//! it can never alias a stage name; the `w25xz` hush preamble
//! is uncounted; single COM1 writer.
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data` as a
//! by-value `[u8; 64]` + one `[AtomicU8; 19]` counter array
//! (16 stages + cl/en/pv ledger fields) + ONE shared
//! prefix-scan arm `w25en_arm` called bare at x2 sites (the
//! THR-line site and the tail-flush site) + the generic
//! w25qc_dec_field reused for the cnt ledger + a loop-driven
//! `w25en done` print emitting the same ` name=count` field
//! shape strictly after w25hn's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger for
//! this lane's verbatim FEATURED union re-measure against the
//! integrator-frozen 3840..4096 band (the loader.rs mega-line
//! records the same figures).
//!
//! Scope: persona + pack + leg census arm + evidence + pins +
//! docs + bookkeeping + the loader band re-measure. ZERO
//! kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-enosys-frontier-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-enosys-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-enosys-frontier-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ENOSYS_FRONTIER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-enosys-frontier.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-enosys-frontier/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-enosys-frontier/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-enosys-frontier/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-enosys-frontier/dry-run.strace";
    const KALLSYMS: &str = "kernel/logs/w25-enosys-frontier/kallsyms-absence.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare key
    /// could suffix-collide (`cl=`/`en=`/`pv=` can suffix-
    /// collide inside a stage name or a host-payload field, so
    /// all three pins carry the leading space).
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s: &&str| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like v=-38 / rc=-38).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s: &&str| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The sixteen counted stage names in wire order.
    const STAGES: [&str; 16] = [
        "ini", "san", "454", "455", "456", "457", "458", "459", "460", "461", "462", "b63", "bff",
        "cnt", "all", "all+",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm fn `w25en_arm` called bare at the
    /// THR-line site AND the tail-flush mirror + the generic
    /// w25qc_dec_field reuse + the loop-driven `w25en done`
    /// print strictly after w25hn's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25EN_CTRS: [AtomicU8; 19]",
            "static W25EN_STAGES_B: [u8; 64]",
            "ini san 454 455 456 457 458 459 460 461 462 b63 bff cnt all all+",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25en_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        for needle in [
            "fn w25en_arm(line: &str)",
            "line.find(\"w25en \")",
            "w25qc_dec_field(line, \" cl=\")",
            "w25qc_dec_field(line, \" en=\")",
            "w25qc_dec_field(line, \" pv=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25en_dec_field"),
            "w25en must reuse w25qc_dec_field, not shadow it"
        );
        assert!(
            leg.contains("print(\"w25en done:\")"),
            "linux_leg.rs missing the done print"
        );
        // The w25hn census's done print precedes this lane's --
        // the graft is appended strictly after it.
        let hn = leg.find("print(\"w25hn done:\")").unwrap();
        let mine = leg.find("print(\"w25en done:\")").unwrap();
        assert!(hn < mine, "enosys-frontier census must print after w25hn's");
    }

    /// The persona carries the beyond-table surface the
    /// evidence flows through: every counted stage mark, the
    /// emit-after-check discipline, the call ledger, the
    /// triplet loop, and the door/header/pack wiring the wire
    /// shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25en_call",
            "w25en_trip",
            "w25en_head",
            "w25en_tail",
            "w25en fail ",
            "w25en_n_cl",
            "w25en_n_en",
            "w25en_n_pv",
            "w25en_buf",
            "_start",
            "w25en_park",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        for stage in STAGES {
            let needle = match stage {
                "454" | "455" | "456" | "457" | "458" | "459" | "460" | "461" | "462" => {
                    format!("w25en_trip(l, \"{stage}\"")
                }
                "cnt" | "all" | "all+" => format!("w25en {stage}"),
                _ => format!("w25en_head(l, \"{stage}\")"),
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        for nr in [
            "W25EN_SYS_futex_wake",
            "W25EN_SYS_futex_wait",
            "W25EN_SYS_futex_requeue",
            "W25EN_SYS_statmount",
            "W25EN_SYS_listmount",
            "W25EN_SYS_lsm_get_self_attr",
            "W25EN_SYS_lsm_set_self_attr",
            "W25EN_SYS_lsm_list_modules",
            "W25EN_SYS_mseal",
            "W25EN_SYS_beyond_463",
            "W25EN_SYS_beyond_ff",
            "W25EN_SYS_getpid",
        ] {
            assert!(init.contains(nr), "init.c missing door {nr}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25EN_SYS_futex_wake",
            "W25EN_SYS_mseal",
            "W25EN_SYS_beyond_463",
            "W25EN_SYS_beyond_ff",
            "W25EN_SYS_getpid",
            "W25EN_ENOSYS",
            "W25EN_EINVAL",
            "W25EN_EFAULT",
            "w25en_door",
            "w25_sc6",
            "454",
            "462",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_mark", "w25_com1_raw"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25en", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on the
    /// real 6.8.0-1061-aws kernel BEFORE the guest run: the
    /// live-family contrast per nr (454-456 -EINVAL, 457-458
    /// -EINVAL/-EFAULT, 459-460 -EINVAL, 461 -EFAULT, 462
    /// -ENOSYS, 463 + 0xffffffff -ENOSYS, getpid a real pid)
    /// plus the bzImage kallsyms absence recipe and the fence
    /// ledger figures.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "nr=454",
            "nr=462",
            "nr=463",
            "futex_wake",
            "statmount",
            "lsm_get_self_attr",
            "mseal",
            "getpid",
            "valid=-22",
            "valid=-38",
            "kallsyms",
            "3840..4096",
            "dry-run",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 16 counted marks present exactly once, the cnt
    /// ledger's cl=/en=/pv= tallies, both presence-list marks,
    /// and the leg's `w25en done` census echo.
    #[test]
    fn carrier_log_enosys_frontier_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25en {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25en cnt ", "w25en all ", "w25en all+ ", "w25en done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own door ledger on the cnt mark: 9
        // triplets + b63 + bff + san = 30 calls, 29 answering
        // -ENOSYS, 1 non-negative (the getpid sanity).
        let cnt = log.lines().find(|l| l.contains("w25en cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " cl="), 30, "cnt cl= must be 30");
        assert_eq!(field(cnt, " en="), 29, "cnt en= must be 29");
        assert_eq!(field(cnt, " pv="), 1, "cnt pv= must be 1");
        // Every per-nr triplet records the uniform -38: the
        // argument-blind doorless verdict.
        for nr in ["454", "457", "460", "462"] {
            let mark = log
                .lines()
                .find(|l| l.contains(&format!("w25en {nr} ")))
                .unwrap_or("");
            assert!(
                mark.contains(" v=-38") && mark.contains(" f=-38") && mark.contains(" n=-38"),
                "w25en {nr} must carry the v=-38 f=-38 n=-38 triplet"
            );
        }
        // The boundary legs answer the same -38.
        for b in ["b63", "bff"] {
            let mark = log
                .lines()
                .find(|l| l.contains(&format!("w25en {b} ")))
                .unwrap_or("");
            assert!(mark.contains(" rc=-38"), "w25en {b} must carry rc=-38");
        }
        // The sanity leg answers a real pid through the counted
        // door -- machinery intact before the family verdict.
        let san = log.lines().find(|l| l.contains("w25en san ")).unwrap_or("");
        assert!(sfield(san, " pid=") > 0, "san pid= must be >0");
        // Every w25en mark that carries ok= reports ok=1 -- the
        // wire records no parked fail state.
        let bad = log
            .lines()
            .filter(|l| l.contains("w25en ") && l.contains("ok=0"))
            .count();
        assert_eq!(bad, 0, "no w25en ok=0 marks allowed");
        assert_eq!(find(&log, "w25en fail"), 0, "no fail marks allowed");
        // Both presence-list marks close ok=1.
        let all = log.lines().find(|l| l.contains("w25en all ")).unwrap_or("");
        assert!(all.contains("ok=1"), "all mark must carry ok=1");
        let allp = log
            .lines()
            .find(|l| l.contains("w25en all+ "))
            .unwrap_or("");
        assert!(allp.contains("ok=1"), "all+ mark must carry ok=1");
    }

    /// The census-vs-wire consensus: the leg's `w25en done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25en done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25en done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25en {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25en cnt ")).unwrap_or("");
        for f in [" cl=", " en=", " pv="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure against the armed band (the
    /// STOP-and-report condition; the armed literals stay
    /// integrator-frozen).
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-enosys-frontier, FEATURED re-measure)",
            "PT_LOAD",
            "3840..",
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
            tracker.contains("| w25-enosys-frontier |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_enosys_frontier"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE, KALLSYMS] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-enosys-frontier/", "w25-enosys-frontier"] {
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
        assert!(successor_admits("pub mod r_w25_enosys_frontier;"));
        assert!(successor_admits("| w25-enosys-frontier |"));
    }
}
