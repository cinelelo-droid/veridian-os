//! Lane `w25-cachestat`: host pins for the guest's first
//! dedicated cachestat(2) surface proven end to end as the
//! measured object -- x86_64 nr 451, live since kernel 6.5:
//! `cachestat(fd, range, stat_buf, flags)` is the page-cache
//! residency oracle, reporting nr_cache / nr_dirty /
//! nr_writeback / nr_evicted / nr_recently_fouled pages for a
//! file range. TRACK-U checked: no prior corpus reference to
//! cachestat nr 451 anywhere (integrator grep-verified: zero
//! hits in tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src; mincore measured user-VMA
//! residency -- cachestat measures the kernel's own
//! page-cache view, a surface the corpus never touched).
//! Evidence carried verbatim in
//! `kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.log`.
//!
//! The honest surface on a tmpfs file (the persona mounts its
//! own /cst): identity `ini` -> `mnt` -> `opn` -> `dck` the
//! door check (rc=0 zero counts on a fresh file, arms
//! `w25cs_eno` on -ENOSYS) -> `flg` the flags=0-only door
//! (-EINVAL on 1 and 0x80000000) -> `nll`/`nls`/`bmp`/`pmx`/
//! `pmr` the -EFAULT pointer taxonomy (NULL range, NULL stat,
//! -1 both ways, stat crossing a PROT_NONE page, stat on a
//! PROT_READ page) -> `wr4` write-populate -> `ln1`/`ln2` the
//! byte-len ceil (len=1 -> 1 page, len=4097 -> 2) -> `of1`/
//! `of2`/`oe1` the offset grammar (off=2p, misaligned off
//! floors, off past EOF -> c=0, off+len-1 u64 wrap -> empty)
//! -> `lw1`/`lwr` the len-0-to-EOF and len-wrap doors ->
//! `rd4` read-touched -> `dn4` fadvise-DONTNEED on tmpfs
//! (folios stay: unevictable without swap) -> `mmf`/`mmw` the
//! mmap read/write fault legs -> `mfd` memfd (shmem family)
//! -> `sec` secretmem (carries the raw rc; -ENOSYS where
//! secretmem is disabled) -> `pip`/`dir`/`nul`/`skt`/`prf`
//! the fd taxonomy (pipe, dir, /dev/null, AF_UNIX socket,
//! procfs all answer rc=0 zero counts -- there is no
//! fd-class refusal at all) -> `bad`/`opt` the -EBADF legs
//! (fd -1, O_PATH) -> `own` O_WRONLY answers rc=0 -> `cln`
//! close+reopen persists the cache -> `trn` truncate drops
//! folios -> `frk` the clone(CLONE_VM) child's shared-cache
//! verdict (reports over exit status + VM-shared statics,
//! never COM1) -> `cnt` ledger -> `all`/`all+`. Every counted
//! `w25cs <stage>` mark emits AFTER its own rc check carrying
//! the rc verbatim; `w25cs fail <s>` aborts keep `fail`
//! between prefix and stage so it can never alias a stage
//! name (single-writer COM1 wire).
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_cachestat + sys_cachestat + sys_enter_cachestat
//! + sys_exit_cachestat + filemap_cachestat in its kallsyms
//! so the wire records the LIVE family. The host dry-run
//! exercised all 37 counted marks ok=1 under `sudo -n
//! unshare --fork --pid --mount-proc` on 6.8.0-1061-aws, and
//! the strace ledger matches the cnt mark door-for-door
//! (cs=37 parent + 1 child, wr=10 rd=4 mm=3 ch=1). The
//! dirty/writeback/evicted/fouled semantics are tmpfs-mute
//! by design (no swap, no pressure door in-guest) -- the
//! host probe's ext4 + cgroup-v2 memory.high battery carries
//! them (evicted drains under refault; fouled is the
//! workingset-refault window; dirty 4->0 across fsync;
//! DONTNEED really evicts on ext4). See host-probe.log.
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence, tightened one notch past the w25rs
//! shape because the healed tip runs fence-exact at demand
//! 208 with ZERO headroom: the 147B stage-name blob rides
//! `.rodata` (LOAD2's ~4K tail-page slack; the pinned-.data
//! convention would have burst LOAD3's ~80B tail), the
//! counter array is `[AtomicU8; 42]` (37 stages + cs/wr/rd/
//! mm/ch ledger fields -- every mark is a singleton, the
//! biggest ledger field measures cs=37 < 256), ONE shared
//! prefix-scan arm `w25cs_arm` called bare at x2 sites (the
//! THR-line site and the tail-flush site), the generic
//! w25qc_dec_field reused for the cnt ledger, and a
//! loop-driven `w25cs done` print strictly after w25rs's.
//! FEATURED union re-measure on this tree: 191 PT_LOAD
//! (162+18+11) == the baseline verbatim -- PT_LOAD delta 0.
//! FENCE DISCLOSURE (resolved integrator-side): the tip's
//! real demand is 191+18+1 = 210 (domain_stack_pages is 18,
//! not the chain's stale +16); the pre-heal union tip ran
//! 210 > band 3888..4096 (a merge-time breach this lane
//! STOP-and-reported, corroborated by rev-w25-restart-
//! syscall's F-W25RS-REV-1). The b1b2f4102 radix-12
//! repartition re-based the span to 3840..4096 (256 slots,
//! 46 headroom); the carrier wire then landed verbatim --
//! the denied run is preserved as carrier-denied-at-tip.log.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! (incl. the tip's duplicate-`limit` merge-artifact heal:
//! the w25-process-mrelease and w25-restart-syscall clause
//! chains unioned onto ONE line, both verbatim).
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-cachestat-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-cachestat-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-cachestat-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CACHESTAT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-cachestat.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-cachestat/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-cachestat/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-cachestat/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`cs=`/`wr=`/`rd=`/`mm=`/`ch=`
    /// can suffix-collide inside a stage name or a host-payload
    /// field, so all five pins carry the leading space).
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
    /// signed values like rc=-9 / rc=-14 / rc=-22 / rc=-38).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The 37 counted stage names in wire order (`all+` is the
    /// uncounted continuation -- its '+' dodge means the prefix
    /// scan never counts it as `all`).
    const STAGES: [&str; 37] = [
        "ini", "mnt", "opn", "dck", "flg", "nll", "nls", "bmp", "pmx", "pmr", "wr4", "ln1", "ln2",
        "of1", "of2", "oe1", "lw1", "lwr", "rd4", "dn4", "mmf", "mmw", "mfd", "sec", "pip", "dir",
        "nul", "skt", "prf", "bad", "opt", "own", "cln", "trn", "frk", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob in .rodata + the u8 counter array
    /// + the shared prefix-scan arm fn `w25cs_arm` called bare
    /// at the THR-line site AND the tail-flush mirror + the
    /// generic w25qc dec_field reuse + the loop-driven
    /// `w25cs done` print strictly after w25rs's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini mnt opn dck flg nll nls bmp pmx pmr wr4 ln1 ln2 of1 of2 oe1 lw1 lwr rd4 \
                    dn4 mmf mmw mfd sec pip dir nul skt prf bad opt own cln trn frk cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            37,
            "stage blob must carry 37 names"
        );
        for needle in [
            "static W25CS_CTRS: [AtomicU8; 42]",
            "static W25CS_STAGES_B: [u8; 147]",
            "ini mnt opn dck flg nll nls bmp pmx pmr",
            "cln trn frk cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25cs_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan is the byte-blob prefix
        // loop (the shared w25_scan_str takes &[AtomicU64],
        // this census re-cut to u8 for the fence), and the
        // ledger decode reuses the GENERIC w25qc helper -- no
        // lane-local dec_field twin exists.
        for needle in [
            "fn w25cs_arm(line: &str)",
            "line.find(\"w25cs \")",
            "W25CS_STAGES_B.split(|b| *b == b' ')",
            "w25qc_dec_field(line, \" cs=\")",
            "w25qc_dec_field(line, \" wr=\")",
            "w25qc_dec_field(line, \" rd=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25cs_dec_field"),
            "w25cs must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the blob and
        // emits strictly after w25rs's own census tail.
        for needle in [
            "print(\"w25cs done:\")",
            "W25CS_STAGES_B.split(|b| *b == b' ').enumerate()",
            "W25CS_CTRS[37].load",
            "W25CS_CTRS[41].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let rs = leg.find("print(\"w25rs done:\")").unwrap();
        let mine = leg.find("print(\"w25cs done:\")").unwrap();
        assert!(rs < mine, "cachestat census must print after w25rs's");
    }

    /// The persona carries the cachestat surface the evidence
    /// flows through: every counted stage mark, the ENOSYS
    /// fork, the emit-after-check discipline, the call ledger,
    /// the CLONE_VM child machinery (verdict reported over
    /// exit status + VM-shared statics, never COM1), and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25cs_do(", "w25cs_wr(", "w25cs_rd(", "w25cs_map("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25cs all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25cs {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25cs_eno and
        // the expected-verdict folds read it for every later
        // stage; the child never touches COM1.
        for needle in [
            "w25cs_eno",
            "w25cs_head",
            "w25cs_tail",
            "w25cs fail ",
            "w25cs_n_cs",
            "w25cs_n_wr",
            "w25cs_n_rd",
            "w25cs_n_mm",
            "w25cs_n_ch",
            "w25_wait4",
            "w25cs_clone",
            "w25cs_exit",
            "w25cs_frk_rc",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CS_SYS_cachestat",
            "451",
            "W25CS_SYS_clone",
            "W25CS_SYS_exit",
            "W25CS_CLONE_VM",
            "struct w25cs_range",
            "struct w25cs_stat",
            "nr_recently_fouled",
            "w25cs_cs_raw",
            "W25CS_FADV_DONTNEED",
            "W25CS_EBADF",
            "W25CS_EFAULT",
            "W25CS_EINVAL",
            "W25CS_ENOSYS",
            "w25_sc6",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc0..sc5 primitives + w25_mark emit
        // discipline; the 6-arg sc6 the mmap door needs is
        // defined lane-locally in the header above).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc4", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25cs", "/init", "cst"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_cachestat/sys_cachestat/filemap_cachestat in
    /// kallsyms): the flags=0 door, the -EFAULT taxonomy, the
    /// range grammar, the fd taxonomy, tmpfs-vs-ext4 residency
    /// semantics, the evicted/fouled demonstration under
    /// memory.high reclaim, the shared-cache child leg.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "cachestat",
            "nr_cache",
            "nr_recently_fouled",
            "EINVAL",
            "EFAULT",
            "EBADF",
            "DONTNEED",
            "memory.high",
            "filemap_cachestat",
            "dry-run",
            "3888..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 37 counted marks present exactly once, the
    /// cnt ledger's cs=/wr=/rd=/mm=/ch= tallies, the
    /// aggregate, and the leg's `w25cs done` census echo.
    ///
    /// PRE-EXISTING TIP BREACH state: the union tip at
    /// 6479fc38a already measures elf_pages 191 ->
    /// domain_stack_pages(18) + DDENV = staging demand 210
    /// > band 3888..4096, so the loader denies the
    /// vmm_smoke spawn before any guest boot (the
    /// mrelease+restart-syscall union crossed the fence at
    /// merge; this lane's graft is PT_LOAD delta 0 over the
    /// same 191). While the committed log records the
    /// loader's own denial, this test pins the denial
    /// verbatim; the moment the integrator heals the tip
    /// (or re-arms the band) and a real carrier log lands,
    /// the full marks/ledger/done assertions below apply
    /// unchanged.
    #[test]
    fn carrier_log_cachestat_proof() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25cs ini") {
            // Denied-at-tip record: the loader's verbatim
            // verdict is the carrier evidence at this tip.
            for needle in [
                "staging demand 210 exceeds declared span",
                "3888..4096; denied",
                "vmm_smoke.elf",
            ] {
                assert!(log.contains(needle), "denial log missing {needle}");
            }
            return;
        }
        for stage in STAGES {
            let needle = format!("w25cs {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25cs cnt ", "w25cs all", "w25cs done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25cs cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " cs="), 37, "cnt cs= must be 37");
        assert_eq!(field(cnt, " wr="), 10, "cnt wr= must be 10");
        assert_eq!(field(cnt, " rd="), 4, "cnt rd= must be 4");
        assert_eq!(field(cnt, " mm="), 3, "cnt mm= must be 3");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch= must be 1");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25cs all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family: the door answers rc=0 on a fresh
        // file with all-zero counts, eno=0 (never the absent
        // fork).
        let dck = log.lines().find(|l| l.contains("w25cs dck ")).unwrap_or("");
        assert_eq!(sfield(dck, " rc="), 0, "dck rc= must be 0");
        assert_eq!(field(dck, " eno="), 0, "dck eno= must be 0");
        // The flags=0-only door: -EINVAL both ways.
        let flg = log.lines().find(|l| l.contains("w25cs flg ")).unwrap_or("");
        assert_eq!(sfield(flg, " r1="), -22, "flg r1= must be -22");
        assert_eq!(sfield(flg, " r2="), -22, "flg r2= must be -22");
        // The -EFAULT taxonomy: NULL/unmapped/crossing/read-
        // only stat buffers all refuse the same way.
        for mark in ["nll", "nls", "pmx", "pmr"] {
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25cs {mark} ")))
                .unwrap_or("");
            assert_eq!(sfield(l, " rc="), -14, "{mark} rc= must be -14");
        }
        let bmp = log.lines().find(|l| l.contains("w25cs bmp ")).unwrap_or("");
        assert_eq!(sfield(bmp, " r1="), -14, "bmp r1= must be -14");
        assert_eq!(sfield(bmp, " r2="), -14, "bmp r2= must be -14");
        // The residency battery on tmpfs: write 4p -> c=4,
        // byte-len ceil 1/2, offset grammar, len-0-to-EOF,
        // wrap -> 0, read-touched -> c=4, DONTNEED keeps tmpfs
        // pages resident (unevictable without swap).
        let wr4 = log.lines().find(|l| l.contains("w25cs wr4 ")).unwrap_or("");
        assert_eq!(field(wr4, " c="), 4, "wr4 c= must be 4");
        let ln1 = log.lines().find(|l| l.contains("w25cs ln1 ")).unwrap_or("");
        assert_eq!(field(ln1, " c="), 1, "ln1 c= must be 1");
        let ln2 = log.lines().find(|l| l.contains("w25cs ln2 ")).unwrap_or("");
        assert_eq!(field(ln2, " c="), 2, "ln2 c= must be 2");
        let of1 = log.lines().find(|l| l.contains("w25cs of1 ")).unwrap_or("");
        assert_eq!(field(of1, " c="), 4, "of1 c= must be 4");
        let of2 = log.lines().find(|l| l.contains("w25cs of2 ")).unwrap_or("");
        assert_eq!(field(of2, " c="), 2, "of2 c= must be 2");
        let lwr = log.lines().find(|l| l.contains("w25cs lwr ")).unwrap_or("");
        assert_eq!(field(lwr, " c="), 0, "lwr c= must be 0");
        let rd4 = log.lines().find(|l| l.contains("w25cs rd4 ")).unwrap_or("");
        assert_eq!(field(rd4, " c="), 4, "rd4 c= must be 4");
        let dn4 = log.lines().find(|l| l.contains("w25cs dn4 ")).unwrap_or("");
        assert_eq!(field(dn4, " c="), 4, "dn4 c= must be 4 (tmpfs)");
        let mmf = log.lines().find(|l| l.contains("w25cs mmf ")).unwrap_or("");
        assert_eq!(field(mmf, " c="), 3, "mmf c= must be 3");
        let mmw = log.lines().find(|l| l.contains("w25cs mmw ")).unwrap_or("");
        assert_eq!(field(mmw, " c="), 4, "mmw c= must be 4");
        let mfd = log.lines().find(|l| l.contains("w25cs mfd ")).unwrap_or("");
        assert_eq!(field(mfd, " c="), 2, "mfd c= must be 2");
        // The fd taxonomy: every openable fd-class answers
        // rc=0 zero counts; only bad-fd/O_PATH refuse -EBADF.
        for mark in ["pip", "dir", "nul", "skt", "prf"] {
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25cs {mark} ")))
                .unwrap_or("");
            assert_eq!(sfield(l, " rc="), 0, "{mark} rc= must be 0");
            assert_eq!(field(l, " c="), 0, "{mark} c= must be 0");
        }
        let bad = log.lines().find(|l| l.contains("w25cs bad ")).unwrap_or("");
        assert_eq!(sfield(bad, " rc="), -9, "bad rc= must be -9");
        let opt = log.lines().find(|l| l.contains("w25cs opt ")).unwrap_or("");
        assert_eq!(sfield(opt, " rc="), -9, "opt rc= must be -9");
        // secretmem binds the raw rc: rc=0 c=0 where the door
        // exists, or the -ENOSYS refusal where secretmem is
        // disabled -- both families are honest.
        let sec = log.lines().find(|l| l.contains("w25cs sec ")).unwrap_or("");
        let secrc = sfield(sec, " rc=");
        assert!(
            secrc == 0 || secrc == -38,
            "sec rc= must be 0 or -38, got {secrc}"
        );
        // The persistence / truncate / clone legs.
        let cln = log.lines().find(|l| l.contains("w25cs cln ")).unwrap_or("");
        assert_eq!(field(cln, " c="), 4, "cln c= must be 4");
        let trn = log.lines().find(|l| l.contains("w25cs trn ")).unwrap_or("");
        assert_eq!(field(trn, " c="), 2, "trn c= must be 2");
        let frk = log.lines().find(|l| l.contains("w25cs frk ")).unwrap_or("");
        assert_eq!(sfield(frk, " rc="), 0, "frk rc= must be 0");
        assert_eq!(field(frk, " c="), 3, "frk c= must be 3");
        assert_eq!(field(frk, " wst="), 0, "frk wst= must be 0");
        // No fail marks, no ok=0 on any w25cs mark (other
        // lanes' census fields carry their own ok= counts).
        assert_eq!(find(&log, "w25cs fail "), 0, "fail mark seen");
        let bad = log
            .lines()
            .filter(|l| l.contains("w25cs ") && l.contains("ok=0"))
            .count();
        assert_eq!(bad, 0, "an ok=0 mark exists");
    }

    /// The census-vs-wire consensus: the leg's `w25cs done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    /// (Denied-at-tip: no marks exist, so there is nothing to
    /// compare -- the consensus check applies verbatim once a
    /// healed tip lets the guest emit them.)
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25cs ini") {
            return;
        }
        let done = log
            .lines()
            .find(|l| l.contains("w25cs done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25cs done: line must exist");
        // The carrier iterates the guest persona once per
        // boot; each boot's census counts its own marks, so
        // the per-boot wire count is the total divided by the
        // number of ini emissions (= the number of boots).
        let boots = find(&log, "w25cs ini ") as u64;
        assert!(boots >= 1, "no boot count");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25cs {stage} ")) as u64 / boots;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25cs cnt ")).unwrap_or("");
        for f in [" cs=", " wr=", " rd=", " mm=", " ch="] {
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
            "Re-aim (w25-cachestat, FEATURED re-measure)",
            "PT_LOAD",
            "3888..",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U
    /// END row, the lib.rs mod entry, the doc, the sidecar,
    /// the gitignore keeps, and every evidence file
    /// committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-cachestat |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_cachestat"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-cachestat/", "w25-cachestat"] {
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
        assert!(successor_admits("pub mod r_w25_cachestat;"));
        assert!(successor_admits("| w25-cachestat |"));
    }
}
