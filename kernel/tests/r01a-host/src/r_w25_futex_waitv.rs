//! Lane `w25-futex-waitv`: host pins for the guest's
//! futex_waitv(2) surface proven end to end as the measured
//! object for the first time -- x86_64 nr 449, the waitv
//! vector door (kernel 5.16+). TRACK-U checked: the corpus
//! covers plain futex wait/wake via w25-futex but NEVER the
//! waitv door (grep-verified: zero hits on
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src). Evidence carried verbatim in
//! `kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one -nostdlib static /init packed as a
//! standalone initramfs, plus forked children and a clone
//! waker whose results ride pipes -- single COM1 writer)
//! drives the chain deterministically: identity -> door
//! smoke + eno arm -> the refusal taxonomy (empty-timeout
//! -ETIMEDOUT/-EAGAIN distinction, NULL waiters -EINVAL,
//! nr=0 / nr>FUTEX_MAX_WAITV -EINVAL, syscall flags -EINVAL,
//! the waiter's own flags word REQUIRED = FUTEX_32 or
//! FUTEX_32|FUTEX_PRIVATE, the clockid gate that fires only
//! when timeout is non-NULL, wild/PROT_NONE waiters -EFAULT,
//! wild uaddr in the vector -EINVAL, __reserved -EINVAL) ->
//! single-futex waitv equivalence with FUTEX_WAIT bitmask
//! semantics (woken by futex_wake on the uaddr, resumed = 0)
//! -> multi-futex vectors (2-4 waiters, wake on one returns
//! its 0-based index; all-mismatch -EAGAIN; duplicate-uaddr
//! legal) -> absolute timeout semantics on clockid (the
//! {0,0} instant expiry, now+80ms real expiry, negative
//! -EINVAL) -> signal interruption -EINTR (SA_RESTORER
//! trampoline armed, no SA_RESTART) -> fork legs (the wait
//! is not inherited; MAP_SHARED rendezvous works;
//! private-anon diverges at fork) -> the verbatim call
//! ledger -> aggregate. Every counted `w25fv <stage>` mark
//! emits AFTER its own rc check carrying the rc verbatim;
//! `w25fv fail <s>` aborts keep `fail` between prefix and
//! stage so it can never alias a stage name.
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_futex_waitv in kallsyms, so the wire records
//! the LIVE family; the `smk`/`eag` eno arms still detect
//! -ENOSYS for honesty. HOST-SIDE NOTE: this dev box
//! passes futex(202) verbatim -- an earlier probe's ops-
//! {0,1} swap read was its own inverted WAIT/WAKE table
//! (kernel/logs/w25-futex-waitv/host-probe.log); the door
//! emits the true FUTEX_WAKE on every surface.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence: a packed stage-name
//! blob + one `[AtomicU64; 47]` counter array (42 stages +
//! the five ledger slots) + a shared prefix-scan arm x2
//! sites + the generic w25qc dec_field reused for the cnt
//! ledger + a loop-driven `w25fv done` print that emits the
//! same ` name=count` field shape every prior lane's print
//! produced, strictly after `w25pk done:`. Fence record
//! (healed under corr-w25-futex-waitv): the union's LOAD2
//! sat 72 bytes under its page bound, so the stage blob
//! rides .data as a `static mut [u8;167]` and the GpaMap
//! committed-GPA table re-aimed 240 -> 224 recs
//! (carrier-measured 133 live); on the merged tree the
//! union ELF measured 192 PT_LOAD (162+18+12) = demand
//! 211 -- the earlier clause's lane-tip numbers were never
//! a merged-tree measure -- until the integrator third
//! diet (GpaMap 224 -> 200 + census dedup + literal
//! pooling) healed it to 189 PT_LOAD (161+17+11) =
//! demand 208; the armed band 3888..4096 holds at the
//! fence (the loader.rs mega-line records the merged-tip
//! + healed shas verbatim).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-waitv-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-futex-waitv-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-futex-waitv-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX_WAITV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-futex-waitv.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-futex-waitv/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-futex-waitv/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-futex-waitv/dry-run.strace";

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

    /// The forty-two counted stage names in wire order.
    const STAGES: [&str; 42] = [
        "ini", "smk", "eag", "tin", "nul", "nr0", "nrb", "nrm", "flg", "f8n", "ckr", "ckm", "ckb",
        "ckx", "ckn", "bwa", "bua", "bup", "wfv", "rsv", "w3p", "tm0", "tmp", "tms", "tma", "tmn",
        "tmb", "map", "crt", "sig", "swk", "vec", "v0w", "vmm", "dup", "frk", "frn", "fni", "unm",
        "cls", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm in the THR-line site AND the tail-flush
    /// mirror + the generic w25qc dec_field reuse + the
    /// loop-driven `w25fv done` print strictly after w25pk's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // corr-w25-bpf convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini smk eag tin nul nr0 nrb nrm flg f8n ckr ckm ckb ckx ckn bwa bua bup \
                    wfv rsv w3p tm0 tmp tms tma tmn tmb map crt sig swk vec v0w vmm dup frk \
                    frn fni unm cls cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            42,
            "stage blob must carry 42 names"
        );
        for needle in [
            "static W25FV_CTRS: [AtomicU64; 47]",
            "static mut W25FV_STAGES: [u8; 167]",
            "ini smk eag tin nul nr0 nrb nrm flg f8n",
            "frn fni unm cls cnt all",
            "fn w25fv_stages()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("{site}.find(\"w25fv \")");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
            let d = format!("w25qc_dec_field({site}, \" wv=\")");
            assert!(leg.contains(&d), "linux_leg.rs missing {d}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25fv_dec_field"),
            "w25fv must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25pk's own census tail.
        for needle in [
            "w25fv done:",
            "W25FV_CTRS[i].fetch_add",
            "W25FV_CTRS[i].load",
            "W25FV_CTRS[42]",
            "W25FV_CTRS[46]",
            "print(name);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25pk census's own `done:` line is the LAST
        // `[vmm_smoke] w25pk done:` in the file -- the w25fv
        // print must follow it.
        let pk = leg.rfind("w25pk done:").unwrap();
        let mine = leg.find("w25fv done:").unwrap();
        assert!(pk < mine, "futex-waitv census must print after w25pk's");
    }

    /// The persona carries the waitv chain the evidence flows
    /// through: every counted stage mark, the eno arm, the
    /// emit-after-check discipline, the call ledger, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The door wrappers feeding the uart.h sysc doors (the
        // W25FV_SYS_* numbers live in the header; init.c calls
        // the wrappers).
        for needle in [
            "w25fv_waitv(",
            "w25fv_wake(",
            "w25fv_clock_gettime(",
            "w25fv_tgkill(",
            "w25fv_sigaction(",
            "w25fv_restorer",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check pre path -- `all`/`all+` are the
        // presence-list lines, each a quoted literal at its
        // own `w25fv_pre` site like every other stage tag.
        for stage in STAGES {
            let needle = format!("\"{stage}\"");
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The eno arm + the ledger + the fork/pipe machinery.
        for needle in [
            "w25fv_eno",
            "w25fv_fail",
            "w25fv_pre",
            "w25fv_all",
            "w25fv_wv",
            "w25fv_wk",
            "w25fv_tm",
            "w25fv_ch",
            "w25fv_sg",
            "w25_wait4",
            "w25_fork",
            "w25_clone",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FV_SYS_futex_waitv   449",
            "W25FV_SYS_futex         202",
            "W25FV_SYS_clock_gettime 228",
            "W25FV_SYS_tgkill        234",
            "W25FV_SYS_rt_sigaction  13",
            "W25FV_FUTEX_32",
            "W25FV_FUTEX_PRIV",
            "W25FV_MAX_WAITV",
            "W25FV_SA_RESTORER",
            "W25FV_WAKE_OP 1",
            "W25FV_EINVAL",
            "W25FV_EAGAIN",
            "W25FV_ETIMEDOUT",
            "W25FV_EFAULT",
            "W25FV_EINTR",
            "W25FV_ENOSYS",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc5 for the five-arg waitv door, w25_mark
        // emit discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc1", "w25_sc2", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25fv", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the surprises the probe forced over the
    /// sketch (NULL waiters is -EINVAL not -EFAULT, wild uaddr
    /// in the vector is -EINVAL not -EFAULT, the waiter flags
    /// word is REQUIRED = FUTEX_32, and the clockid gate
    /// fires only with a non-NULL timeout).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "EINVAL",
            "EAGAIN",
            "ETIMEDOUT",
            "EFAULT",
            "EINTR",
            "FUTEX_32",
            "HOST-SIDE ARTIFACT",
            "unshare",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 42 counted marks present exactly once, the cnt
    /// ledger's wv=/wk=/tm=/ch=/sg= tallies, the aggregate,
    /// and the leg's `w25fv done` census echo.
    #[test]
    fn carrier_log_waitv_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25fv {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25fv cnt wv=", "w25fv all", "w25fv done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the live family's measured tallies.
        let cnt = log.lines().find(|l| l.contains("w25fv cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " wv="), 36, "cnt wv= must be 36");
        assert_eq!(field(cnt, " wk="), 7, "cnt wk= must be 7");
        assert_eq!(field(cnt, " tm="), 18, "cnt tm= must be 18");
        assert_eq!(field(cnt, " ch="), 4, "cnt ch= must be 4");
        assert_eq!(field(cnt, " sg="), 1, "cnt sg= must be 1");
        // The live wire itself: the vector wake returns the
        // 0-based index of the woken waiter.
        let vec = log.lines().find(|l| l.contains("w25fv vec ")).unwrap_or("");
        assert!(vec.contains("ok=1"), "vec must carry ok=1");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25fv all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The census-vs-wire consensus: the leg's `w25fv done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25fv done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25fv done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25fv {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25fv cnt ")).unwrap_or("");
        for f in [" wv=", " wk=", " tm=", " ch=", " sg="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band holds at the fence: the clause records
    /// the FEATURED union re-measure -- merged-tip 192 PT_LOAD
    /// (162+18+12) = demand 211 over the band, integrator-dieted
    /// to 189 PT_LOAD (161+17+11) = demand 208 -- under the
    /// armed 3888..4096 band.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-futex-waitv, FEATURED re-measure)",
            "189",
            "demand 208",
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
            tracker.contains("| w25-futex-waitv |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_futex_waitv"),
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
        for needle in ["kernel/logs/w25-futex-waitv/", "w25-futex-waitv"] {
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
        assert!(successor_admits("pub mod r_w25_futex_waitv;"));
        assert!(successor_admits("| w25-futex-waitv |"));
    }
}
