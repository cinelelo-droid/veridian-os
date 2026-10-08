//! Lane `w25-sched-attr`: host pins for the guest's first
//! dedicated sched_setattr(2)/sched_getattr(2) surface --
//! x86_64 nr 314 sched_setattr, nr 315 sched_getattr, the
//! negotiated-size `struct sched_attr` ABI door. TRACK-U
//! checked: the w25-sched union covered nr 24 + the
//! 140-148/203-204 doors only, w25-sched-affinity owned the
//! cpumask door, and zero prior sched_setattr/sched_getattr/
//! sched_attr callers exist anywhere in the corpus
//! (grep-verified: zero hits in tools/, vmm_smoke/,
//! kernel/tests/, docs/tracku/) -- the door is corpus-virgin.
//! Evidence carried verbatim in
//! `kernel/logs/w25-sched-attr/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the chain deterministically: identity ->
//! the get door's negotiated-size readout + its EINVAL size
//! taxonomy (0 < VER0 < size <= VER1 ok, size > 4096,
//! size-in-(48,4096]) + the get door's flags/EFAULT/ESRCH/
//! pid<0 refusals -> the set door's baseline round-trips
//! (OTHER, the nice weaken/raise and BOTH clamp edges
//! [-20,+19] -- clamp never EINVALs, the host probe's first
//! correction), BATCH/IDLE/the nice-blind IDLE set ->
//! FIFO/RR RT round-trips -> the EINVAL family (FIFO prio
//! 0/100, OTHER/IDLE nonzero prio, policy 4/7/0xffffffff)
//! -> the DEADLINE
//! detector + the runtime/deadline/period malformed refusals
//! -> RESET_ON_FORK fork inheritance (the child reads
//! pol=0/nice=0 -- the probe's finding that ROF reverts only
//! the privileged params, positive nice legitimately
//! inherits) -> the cross-pid fixture doors (get/set on a
//! parked child) + the reaped-pid -ESRCH pair -> the flag
//! edge taxonomy (reserved bit 16, KEEP_POLICY, KEEP_PARAMS
//! -- the probe's finding that KEEP_PARAMS also keeps the
//! POLICY since __setscheduler_params is skipped wholesale,
//! KEEP_POLICY|KEEP_PARAMS legality, RECLAIM + DL_OVERRUN
//! no-ops) -> the util-clamp detector + apply/restore/EINVAL
//! -> the set door's own size taxonomy (size=0 resets to
//! defaults, size-in-(0,48) E2BIG -- the probe's asymmetry
//! finding vs the get door's EINVAL, size>4096 E2BIG,
//! 64-byte zero-tail ok / nonzero-tail E2BIG) -> the EFAULT
//! + flags!=0 pairs -> the unused-field counter -> the
//! sa/ga/fx/ch ledger -> aggregate. Every counted `w25at
//! <stage>` mark emits AFTER its own rc check carrying the
//! rc verbatim; `w25at fail <s>` aborts keep `fail` between
//! prefix and stage so it can never alias a stage name;
//! the 66-name presence list overflows the 240-byte line
//! bound so `all` + an `all+` continuation ship it (the `+`
//! terminator byte can never alias a census stage).
//!
//! Because the host probe only predicts the family, every
//! conditional stage's bind is a live-family fork: DEADLINE
//! arm `dlf` and its read-back `dlr` bind the dl flag the
//! first probe records; `sfr`/`srr` bind the RT policies
//! when they land; `ucf`/`ucr` bind the uclamp family the
//! uci EINVAL edge confirms. The host dry-run exercised the
//! full wire end to end (66/66 stages ok=1 under
//! `sudo -n unshare --fork --pid --mount-proc` on
//! 6.8.0-1061-aws); the guest wire records whichever family
//! the 6.6.14-0-virt payload answers -- the carried log is
//! the live family end to end.
//!
//! The leg-side census machinery is the COMPACT form the
//! radix-12 fence demands: a packed stage-name blob + one
//! `[AtomicU64; 70]` counter array (66 stage counters + the
//! cnt ledger's four door tallies) + a shared prefix-scan
//! arm x2 sites (the THR-line site and the tail-flush
//! mirror) + the generic w25qc dec_field reused for the cnt
//! ledger + a loop-driven `w25at done` print strictly after
//! `w25mp done`. The union ELF measure is carried on the
//! loader.rs mega-line (demand 207 = 188 PT_LOAD
//! (160+17+11) + 18 stack + DDENV, band held 3888..4096
//! fence-exact).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band clause.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-attr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sched-attr-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sched-attr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED_ATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sched-attr.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sched-attr/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-sched-attr/host-probe.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The sixty-six counted stage names in wire order.
    const STAGES: [&str; 66] = [
        "ini", "gdf", "gpz", "gsz", "gsn", "gs4", "gsg", "gsb", "gfl", "gfk", "gft", "gpd", "gpn",
        "sot", "sni", "snr", "sne", "snl", "sbt", "sid", "sim", "sor", "sfr", "srr", "sro", "sfz",
        "sfx", "sfo", "sip", "sp4", "sp7", "spn", "dlf", "dlr", "dlz", "dli", "dlp", "dpo", "drn",
        "rof", "inh", "xpg", "xps", "xpr", "esr", "spd", "efl", "ekp", "ekm", "ekb", "erc", "edo",
        "ucf", "ucr", "uc0", "uci", "esz", "es1", "esb", "ebt", "ebz", "eft", "sfa", "cls", "cnt",
        "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm in the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25at done` print strictly after w25mp's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // corr-w25-bpf convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini gdf gpz gsz gsn gs4 gsg gsb gfl gfk gft \
                    gpd gpn sot sni snr sne snl sbt sid sim sor \
                    sfr srr sro sfz sfx sfo sip sp4 sp7 spn dlf \
                    dlr dlz dli dlp dpo drn rof inh xpg xps xpr \
                    esr spd efl ekp ekm ekb erc edo ucf ucr uc0 \
                    uci esz es1 esb ebt ebz eft sfa cls cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            66,
            "stage blob must carry 66 names"
        );
        for needle in [
            "static W25AT_CTRS: [AtomicU64; 70]",
            "static W25AT_STAGES: &str",
            "ini gdf gpz gsz gsn gs4 gsg gsb gfl gfk gft",
            "eft sfa cls cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("{site}.find(\"w25at \")");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
            let d = format!("w25qc_dec_field({site}, \" sa=\")");
            assert!(leg.contains(&d), "linux_leg.rs missing {d}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25at_dec_field"),
            "w25at must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25mp's own done print.
        for needle in [
            "w25at done:",
            "w25_scan_str(rest.as_bytes(), W25AT_STAGES, &W25AT_CTRS)",
            "w25_echo_str(W25AT_STAGES, &W25AT_CTRS)",
            "W25AT_CTRS[66]",
            "W25AT_CTRS[69]",
            "print(name);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let mp = leg.find("w25mp done:").unwrap();
        let mine = leg.find("w25at done:").unwrap();
        assert!(mp < mine, "sched-attr census must print after w25mp's");
    }

    /// The persona carries the sched_attr chain the evidence
    /// flows through: every counted stage mark, the
    /// emit-after-check discipline, the call ledger, the
    /// all/all+ split, and the door/header/pack wiring the
    /// wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The three tallying door wrappers feeding the uart.h
        // sysc doors plus the struct field readouts.
        for needle in [
            "w25at_s(",
            "w25at_g(",
            "w25at_gsz(",
            "w25at_setattr(",
            "w25at_getattr(",
            "w25at_base(",
            "w25at_fields(",
            "w25at_hush(",
            "w25at fail ",
            "w25at_n_sa",
            "w25at_n_ga",
            "w25at_n_fx",
            "w25at_n_ch",
            "w25at_dl",
            "w25at_uc",
            "w25_fork",
            "w25_wait4",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check path -- `all` aggregates through
        // the `w25at all` presence-list literal with the
        // `w25at all+` overflow continuation.
        for stage in STAGES {
            let needle = format!("\"{stage}\"");
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        assert!(
            init.contains("\"all+\""),
            "init.c missing all+ continuation"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "W25AT_SYS_sched_setattr  314",
            "W25AT_SYS_sched_getattr  315",
            "W25AT_EPERM   1",
            "W25AT_ESRCH   3",
            "W25AT_E2BIG   7",
            "W25AT_EFAULT  14",
            "W25AT_EINVAL  22",
            "W25AT_ENOSYS  38",
            "W25AT_EOPNOTSUPP 95",
            "W25AT_POL_OTHER",
            "W25AT_POL_FIFO",
            "W25AT_POL_RR",
            "W25AT_POL_BATCH",
            "W25AT_POL_IDLE",
            "W25AT_POL_DEADLINE",
            "W25AT_FL_RESET_ON_FORK",
            "W25AT_FL_RECLAIM",
            "W25AT_FL_DL_OVERRUN",
            "W25AT_FL_KEEP_POLICY",
            "W25AT_FL_KEEP_PARAMS",
            "W25AT_FL_UTIL_MIN",
            "W25AT_FL_UTIL_MAX",
            "W25AT_ATTR_VER0",
            "W25AT_ATTR_BYTES",
            "struct w25at_attr",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides the frozen shared door
        // (w25_mark emit discipline + the sc3/sc4 call gates).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_sc4", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25at", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the corrections the probe forced over the
    /// sketch (nice clamps never EINVALs, the set door's size
    /// taxonomy is E2BIG where the get door's is EINVAL,
    /// KEEP_PARAMS keeps the policy too, and RESET_ON_FORK
    /// reverts only the privileged params).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "sched_setattr",
            "sched_getattr",
            "SCHED_DEADLINE",
            "SCHED_ISO",
            "FIFO",
            "BATCH",
            "IDLE",
            "KEEP_POLICY",
            "KEEP_PARAMS",
            "RESET_ON_FORK",
            "UTIL_CLAMP",
            "CORRECTION",
            "E2BIG",
            "EFAULT",
            "EINVAL",
            "EPERM",
            "ESRCH",
            "UTIL_CLAMP_MIN|MAX",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 66 counted marks present at least once, the cnt
    /// ledger's sa=/ga=/fx=/ch= tallies, the aggregate pair,
    /// and the leg's `w25at done` census echo.
    #[test]
    fn carrier_log_sched_attr_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25at {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25at cnt sa=", "w25at all ", "w25at all+ ", "w25at done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the live-family counts the host dry-run predicted.
        let cnt = log.lines().find(|l| l.contains("w25at cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " sa="), 45, "cnt sa= must be 45");
        assert_eq!(field(cnt, " ga="), 35, "cnt ga= must be 35");
        assert_eq!(field(cnt, " fx="), 12, "cnt fx= must be 12");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch= must be 1");
        // The all mark + the all+ overflow line aggregate the
        // per-stage presence list and carry the ok bit.
        let all = log.lines().find(|l| l.contains("w25at all ")).unwrap_or("");
        let allp = log
            .lines()
            .find(|l| l.contains("w25at all+ "))
            .unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        assert!(allp.contains("ok="), "all+ line must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25at done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25at done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25at done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25at {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25at cnt ")).unwrap_or("");
        for f in [" sa=", " ga=", " fx=", " ch="] {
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
            "Re-aim (w25-sched-attr, FEATURED re-measure)",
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
            tracker.contains("| w25-sched-attr |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_sched_attr"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, CARRIER_LOG] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-sched-attr/", "w25-sched-attr"] {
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
        assert!(successor_admits("pub mod r_w25_sched_attr;"));
        assert!(successor_admits("| w25-sched-attr |"));
    }
}
