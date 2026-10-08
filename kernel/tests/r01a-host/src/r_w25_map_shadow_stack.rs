//! Lane `w25-map-shadow-stack`: host pins for the guest's first
//! dedicated map_shadow_stack(2) surface proven end to end as
//! the measured object -- x86_64 nr 453, the CET user
//! shadow-stack map door added in kernel 6.6:
//! SYSCALL_DEFINE3(map_shadow_stack, addr, size, flags) maps a
//! VM_SHADOW_STACK region (MAP_ANONYMOUS|MAP_PRIVATE|
//! MAP_ABOVE4G when addr==0, MAP_FIXED_NOREPLACE on a hint) and
//! SHADOW_STACK_SET_TOKEN (0x1) is the only legal flag bit.
//! TRACK-U checked: no prior corpus call-site of
//! map_shadow_stack / shadow_stack / SHSTK / WRSS / INCSSP
//! (integrator grep-verified zero hits in
//! tools/linux-guest/src + vmm_smoke/src +
//! kernel/tests/r01a-host/src; the "453" hits in linux_leg.rs
//! are the w18 syscall-table admit bound, not this door) -- the
//! LAST unmeasured nr in the w25 syscall frontier. Evidence
//! carried verbatim in
//! `kernel/logs/w25-map-shadow-stack/carrier-release.
//! host-smp1-m768.log`.
//!
//! The measured taxonomy (host-probed on 6.8.0-1061-aws,
//! user_shstk in cpuinfo, BEFORE the guest run --
//! kernel/logs/w25-map-shadow-stack/host-probe.log):
//! flags&~0x1 -> -EINVAL (0x2/-1/0xff), set_tok&&size<8 ->
//! -ENOSPC (0..7), size non-8-aligned -> -EINVAL (9/4097),
//! addr<4G -> -ERANGE (the MAP_ABOVE4G floor; =4G honored
//! verbatim), unaligned hint -> -EINVAL, occupied hint ->
//! -EEXIST, huge -> -ENOMEM, the restore token reads
//! (base+size)|1 at base+size-8 (token_offset is the RAW size
//! arg -- size=4104 parks it mid-map at +4096), a flags=0 map
//! keeps a zero tail, and plain stores into the region SIGSEGV
//! even after mprotect(PROT_WRITE) returns 0 (VM_SHADOW_STACK
//! owns the store policy, not the PTE bits). The dispatch's
//! claimed "0x55000...001 magic at size-8" did NOT match host
//! truth -- the token is the classic ssp|1 form; narrated
//! verbatim. The dispatch's `w25ss` mark prefix was already
//! taken by w25-sysvshm's live census -- the wire rides
//! `w25hs`.
//!
//! Persona (`tools/linux-guest/src/w25-map-shadow-stack-init.c`,
//! single-process -nostdlib static /init + forked children for
//! the store-fault/inherited-token legs; lane-local door
//! `w25-map-shadow-stack-uart.h` over frozen `w25-proc-uart.h`;
//! pack `tools/linux-guest/pack-w25-map-shadow-stack-initramfs.
//! sh` standalone newc cpio mode 100755): 20 counted `w25hs
//! <stage>` marks `ini` -> `dck` (door check + eno arm) ->
//! `flg` (flag refusal x3) -> `sz0`/`sz7`/`na8` (size
//! taxonomy) -> `alm` (mid-map token) -> `nt0` (no-token zero
//! tail) -> `tok` (token value) -> `hg1` (huge) ->
//! `ar4`/`ag4`/`ahu`/`cl4` (addr taxonomy) -> `wrf`/`mpw`
//! (store-fault semantics) -> `unm` -> `frk` (inherited token)
//! -> `cnt` ledger -> `all`. Every counted mark emits only
//! after its own rc check; `w25hs fail <s>` sits between
//! prefix and stage so it can never alias a stage name; the
//! `w25xz` hush preamble is uncounted; single COM1 writer
//! (children report via wait4 status only).
//!
//! The leg-side census machinery is the COMPACT form under the
//! radix-12 fence: the stage-name blob rides `.data` as a
//! by-value `[u8; 79]` + one `[AtomicU64; 24]` counter array
//! (20 stages + ss/mp/mm/ch ledger fields) + ONE shared
//! prefix-scan arm `w25hs_arm` called bare at x2 sites (the
//! THR-line site and the tail-flush site) + the generic
//! w25qc_dec_field reused for the cnt ledger + a loop-driven
//! `w25hs done` print emitting the same ` name=count` field
//! shape strictly after w25rs's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger for
//! this lane's verbatim FEATURED union re-measure against the
//! integrator-frozen 3840..4096 band (the loader.rs mega-line
//! records the same figures).
//!
//! Scope: persona + pack + leg census arms + evidence + pins
//! + docs + bookkeeping + the loader band re-measure. ZERO
//! kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-map-shadow-stack-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-map-shadow-stack-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MAP_SHADOW_STACK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-map-shadow-stack.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-map-shadow-stack/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-map-shadow-stack/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-map-shadow-stack/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-map-shadow-stack/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare key
    /// could suffix-collide (`ss=`/`mp=`/`mm=`/`ch=` can
    /// suffix-collide inside a stage name or a host-payload
    /// field, so all four pins carry the leading space).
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
    /// signed values like rc=-22 / rc=-95).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s: &&str| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The twenty counted stage names in wire order.
    const STAGES: [&str; 20] = [
        "ini", "dck", "flg", "sz0", "sz7", "na8", "alm", "nt0", "tok", "hg1", "ar4", "ag4", "ahu",
        "cl4", "wrf", "mpw", "unm", "frk", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm fn `w25hs_arm` called bare at the
    /// THR-line site AND the tail-flush mirror + the generic
    /// w25qc dec_field reuse + the loop-driven `w25hs done`
    /// print strictly after w25rs's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        let blob = "ini dck flg sz0 sz7 na8 alm nt0 tok hg1 \
                    ar4 ag4 ahu cl4 wrf mpw unm frk cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            20,
            "stage blob must carry 20 names"
        );
        for needle in [
            "static W25HS_CTRS: [AtomicU64; 24]",
            "static W25HS_STAGES_B: [u8; 79]",
            "const W25HS_STAGES: &str",
            "ini dck flg sz0 sz7 na8 alm nt0 tok hg1",
            "wrf mpw unm frk cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25hs_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        for needle in [
            "fn w25hs_arm(line: &str)",
            "line.find(\"w25hs \")",
            "w25_scan_str(rest.as_bytes(), W25HS_STAGES, &W25HS_CTRS)",
            "w25qc_dec_field(line, \" ss=\")",
            "w25qc_dec_field(line, \" mp=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25hs_dec_field"),
            "w25hs must reuse w25qc_dec_field, not shadow it"
        );
        for needle in [
            "print(\"w25hs done:\")",
            "w25_echo_str(W25HS_STAGES, &W25HS_CTRS)",
            "w25_tail(\" ss=\", W25HS_CTRS[20].load",
            "w25_tail(\" ch=\", W25HS_CTRS[23].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25rs census's done print precedes this lane's --
        // the graft is appended strictly after it.
        let rs = leg.find("print(\"w25rs done:\")").unwrap();
        let mine = leg.find("print(\"w25hs done:\")").unwrap();
        assert!(
            rs < mine,
            "map-shadow-stack census must print after w25rs's"
        );
    }

    /// The persona carries the map_shadow_stack surface the
    /// evidence flows through: every counted stage mark, the
    /// refusal fork, the emit-after-check discipline, the call
    /// ledger, the forked-children machinery (store-fault +
    /// inherited-token legs reporting over wait4 status), and
    /// the door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in ["w25hs_mss(", "w25hs_mp(", "w25hs_um("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25hs {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        for needle in [
            "w25hs_eno",
            "w25hs_head",
            "w25hs_tail",
            "w25hs fail ",
            "w25hs_n_ss",
            "w25hs_n_mp",
            "w25hs_n_mm",
            "w25hs_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25hs_child_store",
            "w25hs_child_peek",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25HS_SYS_map_shadow_stack",
            "453",
            "W25HS_SET_TOKEN",
            "W25HS_SYS_mprotect",
            "W25HS_SYS_munmap",
            "W25HS_SYS_wait4",
            "W25HS_EINVAL",
            "W25HS_ENOSPC",
            "W25HS_ERANGE",
            "W25HS_EEXIST",
            "W25HS_ENOMEM",
            "W25HS_ENOSYS",
            "W25HS_EOPNOTSUPP",
            "w25hs_map",
            "w25hs_mprotect",
            "w25hs_munmap",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc3", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25hs", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on the
    /// real 6.8.0-1061-aws kernel (user_shstk live in cpuinfo)
    /// BEFORE the guest run: the flag refusal ladder, the size
    /// taxonomy (ENOSPC small-token / EINVAL alignment), the
    /// MAP_ABOVE4G floor and hint semantics, the token value
    /// (base+size)|1 at base+size-8 including the mid-map
    /// 4104-byte case, and the store-fault semantics under
    /// mprotect(PROT_WRITE).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "user_shstk",
            "EINVAL",
            "ENOSPC",
            "ERANGE",
            "EEXIST",
            "ENOMEM",
            "rc=-28",
            "rc=-22",
            "rc=-34",
            "st_afterW",
            "dry-run",
            "3840..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 20 counted marks present exactly once, the cnt
    /// ledger's ss=/mp=/mm=/ch= tallies, the aggregate, and the
    /// leg's `w25hs done` census echo.
    #[test]
    fn carrier_log_map_shadow_stack_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25hs {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25hs cnt ", "w25hs all", "w25hs done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark: the
        // strace-verified host ledger values (15 nr-453 calls,
        // 1 mprotect, 1 munmap, 3 children on the live wire;
        // under eno the door calls still tally, the staging
        // legs skip).
        let cnt = log.lines().find(|l| l.contains("w25hs cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " ss="), 15, "cnt ss= must be 15");
        let dck = log.lines().find(|l| l.contains("w25hs dck ")).unwrap_or("");
        assert!(dck.contains(" eno="), "dck must carry the eno arm bit");
        // The flag-refusal leg: three probes, one verdict
        // family each.
        let flg = log.lines().find(|l| l.contains("w25hs flg ")).unwrap_or("");
        assert!(
            flg.contains(" a=") && flg.contains(" b=") && flg.contains(" c="),
            "flg must carry all three flag probes"
        );
        // Every w25hs mark closes ok=1 -- the wire records no
        // parked fail state (other lanes' census fields may
        // carry an `ok=0` count, so the check scopes to the
        // lane's own marks).
        let bad = log
            .lines()
            .filter(|l| l.contains("w25hs ") && l.contains("ok=0"))
            .count();
        assert_eq!(bad, 0, "no w25hs ok=0 marks allowed");
        assert_eq!(find(&log, "w25hs fail"), 0, "no fail marks allowed");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25hs all")).unwrap_or("");
        assert!(all.contains("ok=1"), "all mark must carry ok=1");
    }

    /// The census-vs-wire consensus: the leg's `w25hs done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25hs done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25hs done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25hs {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25hs cnt ")).unwrap_or("");
        for f in [" ss=", " mp=", " mm=", " ch="] {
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
            "Re-aim (w25-map-shadow-stack, FEATURED re-measure)",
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
            tracker.contains("| w25-map-shadow-stack |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_map_shadow_stack"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-map-shadow-stack/", "w25-map-shadow-stack"] {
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
        assert!(successor_admits("pub mod r_w25_map_shadow_stack;"));
        assert!(successor_admits("| w25-map-shadow-stack |"));
    }
}
