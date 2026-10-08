//! Lane `w25-perf-event`: host pins for the guest's
//! perf_event_open(2) door proven end to end as the measured
//! object for the first time -- TRACK-U checked: nr 298 was
//! never called by any persona -- inside the guest's own
//! Linux kernel under the carrier. Evidence carried verbatim
//! in `kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity/paranoid stamp (ini), the attr taxonomy
//! (szl/szb size doors -> -E2BIG, typ unknown-type ->
//! -ENOENT, flg out-of-mask -> -EINVAL, pcc pid=-1/cpu=-1 ->
//! -EINVAL, cpb cpu range -> -EINVAL, gfb/gnp group_fd pair
//! -> -EBADF, swn out-of-table SW config -> -ENOENT), the
//! open + descriptor verbs (opn, idr IOC_ID nonzero id, ioc
//! bogus ioctl -> -ENOTTY, cex FD_CLOEXEC readback), the
//! counter lifecycle (ena counted read, dis frozen-window
//! identity, rst zeroed readback), the leader/child GROUP|ID
//! image (grp), the metadata mmap page (mmp), the teardown
//! (cls), the cnt ledger (pe/ioc/rd call counts), and the
//! all aggregate. Every mark emits AFTER its own rc check
//! carrying the rc verbatim. The leg's new `w25pe done`
//! census counts the twenty-two marks plus the cnt mark's
//! per-call ledger fields.
//!
//! Honest-mechanics finding recorded against the man page:
//! attr.size under PERF_ATTR_SIZE_VER0 is -E2BIG on a real
//! kernel, not the -EINVAL the man page's text suggests --
//! kernel/events/core.c's err_size path answers -E2BIG for
//! both the under- and over-size doors (host-measured on
//! 6.8.0-1061-aws at kernel.perf_event_paranoid=4, guest
//! confirmed identical).
//!
//! Stack-margin note (carrier run 1): the first census
//! wiring kept the 25 counters as run() locals; the merged
//! tip's deepest virtio-console chain sat ~192B inside the
//! agent's 16-page stack provision and the +320B frame delta
//! pushed pop_avail's stack probe one page under the floor
//! (thread-7 userfault, cr2=0x7ffffffdff80). The counters
//! are fn-scoped statics now -- identical count semantics,
//! zero frame cost.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes
//! except the loader.rs comment clause; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-perf-event-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-perf-event-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-perf-event-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PERF_EVENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-perf-event.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `pe=`/`ioc=`/`rd=` are prefix/suffix-collidable inside
    /// the stage names and other fields.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-7 / rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the twenty-two per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25pe done` census
    /// print naming every counter -- printing strictly after
    /// w25-mincore's own `w25mc done:` census (source order).
    /// The counters are fn-scoped statics (stack-margin note
    /// in the module header).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25PE_INI: AtomicU64",
            "static W25PE_SZL: AtomicU64",
            "static W25PE_SZB: AtomicU64",
            "static W25PE_TYP: AtomicU64",
            "static W25PE_FLG: AtomicU64",
            "static W25PE_PCC: AtomicU64",
            "static W25PE_CPB: AtomicU64",
            "static W25PE_GFB: AtomicU64",
            "static W25PE_GNP: AtomicU64",
            "static W25PE_SWN: AtomicU64",
            "static W25PE_OPN: AtomicU64",
            "static W25PE_IDR: AtomicU64",
            "static W25PE_IOC: AtomicU64",
            "static W25PE_CEX: AtomicU64",
            "static W25PE_ENA: AtomicU64",
            "static W25PE_DIS: AtomicU64",
            "static W25PE_RST: AtomicU64",
            "static W25PE_GRP: AtomicU64",
            "static W25PE_MMP: AtomicU64",
            "static W25PE_CLS: AtomicU64",
            "static W25PE_CNT: AtomicU64",
            "static W25PE_ALL: AtomicU64",
            "static W25PE_PE: AtomicU64",
            "static W25PE_IO: AtomicU64",
            "static W25PE_RD: AtomicU64",
            "contains(\"w25pe ini \")",
            "contains(\"w25pe szl \")",
            "contains(\"w25pe szb \")",
            "contains(\"w25pe typ \")",
            "contains(\"w25pe flg \")",
            "contains(\"w25pe pcc \")",
            "contains(\"w25pe cpb \")",
            "contains(\"w25pe gfb \")",
            "contains(\"w25pe gnp \")",
            "contains(\"w25pe swn \")",
            "contains(\"w25pe opn \")",
            "contains(\"w25pe idr \")",
            "contains(\"w25pe ioc \")",
            "contains(\"w25pe cex \")",
            "contains(\"w25pe ena \")",
            "contains(\"w25pe dis \")",
            "contains(\"w25pe rst \")",
            "contains(\"w25pe grp \")",
            "contains(\"w25pe mmp \")",
            "contains(\"w25pe cls \")",
            "contains(\"w25pe cnt \")",
            "contains(\"w25pe all \")",
            "w25pe done: ini=",
            "fn w25pe_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-two scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "W25PE_INI.fetch_add(1, Ordering::Relaxed)",
            "W25PE_SZL.fetch_add(1, Ordering::Relaxed)",
            "W25PE_SZB.fetch_add(1, Ordering::Relaxed)",
            "W25PE_TYP.fetch_add(1, Ordering::Relaxed)",
            "W25PE_FLG.fetch_add(1, Ordering::Relaxed)",
            "W25PE_PCC.fetch_add(1, Ordering::Relaxed)",
            "W25PE_CPB.fetch_add(1, Ordering::Relaxed)",
            "W25PE_GFB.fetch_add(1, Ordering::Relaxed)",
            "W25PE_GNP.fetch_add(1, Ordering::Relaxed)",
            "W25PE_SWN.fetch_add(1, Ordering::Relaxed)",
            "W25PE_OPN.fetch_add(1, Ordering::Relaxed)",
            "W25PE_IDR.fetch_add(1, Ordering::Relaxed)",
            "W25PE_IOC.fetch_add(1, Ordering::Relaxed)",
            "W25PE_CEX.fetch_add(1, Ordering::Relaxed)",
            "W25PE_ENA.fetch_add(1, Ordering::Relaxed)",
            "W25PE_DIS.fetch_add(1, Ordering::Relaxed)",
            "W25PE_RST.fetch_add(1, Ordering::Relaxed)",
            "W25PE_GRP.fetch_add(1, Ordering::Relaxed)",
            "W25PE_MMP.fetch_add(1, Ordering::Relaxed)",
            "W25PE_CLS.fetch_add(1, Ordering::Relaxed)",
            "W25PE_CNT.fetch_add(1, Ordering::Relaxed)",
            "W25PE_ALL.fetch_add(1, Ordering::Relaxed)",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "szl", "szb", "typ", "flg", "pcc", "cpb", "gfb", "gnp", "swn", "opn", "idr",
            "ioc", "cex", "ena", "dis", "rst", "grp", "mmp", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25pe {stage} \") {{"))
                    .count(),
                2,
                "w25pe {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-mincore's `w25mc done: ini=` line -- the prior
        // sibling census.
        let prior = leg.find("w25mc done: ini=").unwrap();
        let mine = leg.find("w25pe done: ini=").unwrap();
        assert!(prior < mine, "perf_event census must print after mc's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `pe=`/`ioc=`/
        // `rd=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25pe_dec_field(uart.line(n), \" pe=\")",
            "w25pe_dec_field(uart.line(n), \" ioc=\")",
            "w25pe_dec_field(uart.line(n), \" rd=\")",
            "w25pe_dec_field(uart.line(uart.pending()), \" pe=\")",
            "w25pe_dec_field(uart.line(uart.pending()), \" ioc=\")",
            "w25pe_dec_field(uart.line(uart.pending()), \" rd=\")",
            "print(\" pe=\");",
            "print(\" ioc=\");",
            "print(\" rd=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "W25PE_PE.fetch_add(w25pe_dec_field",
            "W25PE_IO.fetch_add(w25pe_dec_field",
            "W25PE_RD.fetch_add(w25pe_dec_field",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the perf_event_open(2) chain the
    /// evidence flows through: the identity/paranoid stamp,
    /// the attr-taxonomy doors, the descriptor verbs, the
    /// counter lifecycle, the group-read image, the metadata
    /// mmap, the teardown, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25pe ini pid=",
            "w25pe szl rc=",
            "w25pe szb rc=",
            "w25pe typ rc=",
            "w25pe flg rc=",
            "w25pe pcc rc=",
            "w25pe cpb rc=",
            "w25pe gfb rc=",
            "w25pe gnp rc=",
            "w25pe swn rc=",
            "w25pe opn fd=",
            "w25pe idr rc=",
            "w25pe ioc rc=",
            "w25pe cex fd=",
            "w25pe ena rc=",
            "w25pe dis rc=",
            "w25pe rst rc=",
            "w25pe grp ",
            "w25pe mmp ",
            "w25pe cls rc=",
            "w25pe cnt pe=",
            "w25pe all ini=",
            "w25pe fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-perf-event-init.c missing {needle}"
            );
        }
        // The measured door fires the real syscall the
        // evidence claims: thirteen w25pe_pe call sites (szl,
        // szb, typ, flg, pcc, cpb, gfb, gnp, swn, opn, cex,
        // grp leader, grp child = 13), each accounting
        // itself into the persona's cnt ledger.
        assert_eq!(
            init.matches("w25pe_pe(").count(),
            13,
            "expected 13 w25pe_pe door call sites"
        );
        // The lane-local door header carries the syscall
        // numbers, the attr-image field offsets, the errno
        // magnitudes, the ioctl words, and the mmap shape.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PE_SYS_perf_event_open 298",
            "W25PE_SYS_fcntl           72",
            "W25PE_TYPE_SOFTWARE 1",
            "W25PE_CFG_CPU_CLOCK 0",
            "W25PE_ATTR_V0       64",
            "W25PE_RF_GROUP",
            "W25PE_IOC_ID",
            "W25PE_IOC_ENABLE",
            "W25PE_IOC_DISABLE",
            "W25PE_IOC_RESET",
            "W25PE_ENOENT 2",
            "W25PE_E2BIG  7",
            "W25PE_EBADF  9",
            "W25PE_ENOTTY 25",
            "W25PE_EINVAL 22",
            "W25PE_MMAP_PAGES 9",
            "w25pe_i64",
            "w25-pt-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-perf-event-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        // The map layer the ring-mmap stage stands on.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_PROT_READ  1",
            "W25_PROT_WRITE 2",
            "w25_mmap",
            "w25_munmap",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-perf-event-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-perf-event-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated perf_event_open(2) surface --
    /// the identity/paranoid stamp, the attr-taxonomy
    /// verdicts (size doors -E2BIG, unknown type -ENOENT,
    /// flag mask -EINVAL, pid/cpu pair and range -EINVAL,
    /// group_fd -EBADF pair, out-of-table SW config -ENOENT),
    /// the descriptor verbs (IOC_ID nonzero id, bogus ioctl
    /// -ENOTTY, CLOEXEC flag readback), the counter lifecycle
    /// (enable -> counted read, disable -> frozen window,
    /// reset -> zero), the GROUP|ID leader image, the
    /// metadata mmap page, the teardown, the ledger, the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_perf_event_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pe ini pid=",
            "w25pe szl rc=",
            "w25pe szb rc=",
            "w25pe typ rc=",
            "w25pe flg rc=",
            "w25pe pcc rc=",
            "w25pe cpb rc=",
            "w25pe gfb rc=",
            "w25pe gnp rc=",
            "w25pe swn rc=",
            "w25pe opn fd=",
            "w25pe idr rc=",
            "w25pe ioc rc=",
            "w25pe cex fd=",
            "w25pe ena rc=",
            "w25pe dis rc=",
            "w25pe rst rc=",
            "w25pe grp ",
            "w25pe mmp ",
            "w25pe cls rc=",
            "w25pe cnt pe=",
            "w25pe all ini=",
            "w25pe done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init; par= is
        // the guest kernel's perf_event_paranoid sysctl read
        // verbatim off the /proc the hush mounted.
        let ini = log
            .lines()
            .find(|l| l.contains("w25pe ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert!(ini.contains(" par="), "ini missing the par field");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // szl/szb: the size taxonomy -- under VER0 and over
        // PAGE_SIZE both land -E2BIG (the man page's -EINVAL
        // claim is not what kernel/events/core.c answers).
        let szl = log
            .lines()
            .find(|l| l.contains("w25pe szl rc="))
            .unwrap_or("");
        assert_eq!(sfield(szl, "rc="), -7, "szl door != -E2BIG");
        assert_eq!(field(szl, " ok="), 1, "szl stage verdict != 1");
        let szb = log
            .lines()
            .find(|l| l.contains("w25pe szb rc="))
            .unwrap_or("");
        assert_eq!(sfield(szb, "rc="), -7, "szb door != -E2BIG");
        assert_eq!(field(szb, " ok="), 1, "szb stage verdict != 1");
        // typ: an unknown attr.type misses the PMU idr -> -ENOENT.
        let typ = log
            .lines()
            .find(|l| l.contains("w25pe typ rc="))
            .unwrap_or("");
        assert_eq!(sfield(typ, "rc="), -2, "typ door != -ENOENT");
        assert_eq!(field(typ, " ok="), 1, "typ stage verdict != 1");
        // flg: flags outside PERF_FLAG_ALL -> -EINVAL.
        let flg = log
            .lines()
            .find(|l| l.contains("w25pe flg rc="))
            .unwrap_or("");
        assert_eq!(sfield(flg, "rc="), -22, "flg door != -EINVAL");
        assert_eq!(field(flg, " ok="), 1, "flg stage verdict != 1");
        // pcc: pid=-1 with cpu=-1 (the per-cpu system form
        // requires a nonnegative cpu) -> -EINVAL.
        let pcc = log
            .lines()
            .find(|l| l.contains("w25pe pcc rc="))
            .unwrap_or("");
        assert_eq!(sfield(pcc, "rc="), -22, "pcc door != -EINVAL");
        assert_eq!(field(pcc, " ok="), 1, "pcc stage verdict != 1");
        // cpb: cpu beyond the map -> -EINVAL.
        let cpb = log
            .lines()
            .find(|l| l.contains("w25pe cpb rc="))
            .unwrap_or("");
        assert_eq!(sfield(cpb, "rc="), -22, "cpb door != -EINVAL");
        assert_eq!(field(cpb, " ok="), 1, "cpb stage verdict != 1");
        // gfb/gnp: group_fd a bad descriptor and group_fd a
        // non-perf descriptor both land -EBADF.
        let gfb = log
            .lines()
            .find(|l| l.contains("w25pe gfb rc="))
            .unwrap_or("");
        assert_eq!(sfield(gfb, "rc="), -9, "gfb door != -EBADF");
        assert_eq!(field(gfb, " ok="), 1, "gfb stage verdict != 1");
        let gnp = log
            .lines()
            .find(|l| l.contains("w25pe gnp rc="))
            .unwrap_or("");
        assert_eq!(sfield(gnp, "rc="), -9, "gnp door != -EBADF");
        assert_eq!(field(gnp, " ok="), 1, "gnp stage verdict != 1");
        // swn: a PERF_TYPE_SOFTWARE config off the swevent
        // table -> -ENOENT, the same door unknown-type takes.
        let swn = log
            .lines()
            .find(|l| l.contains("w25pe swn rc="))
            .unwrap_or("");
        assert_eq!(sfield(swn, "rc="), -2, "swn door != -ENOENT");
        assert_eq!(field(swn, " ok="), 1, "swn stage verdict != 1");
        // opn: the real open -- a CPU_CLOCK software counter
        // for pid 0 self-monitoring -> a descriptor >= 0.
        let opn = log
            .lines()
            .find(|l| l.contains("w25pe opn fd="))
            .unwrap_or("");
        assert!(sfield(opn, "fd=") >= 0, "opn fd negative");
        assert_eq!(field(opn, " ok="), 1, "opn stage verdict != 1");
        // idr: PERF_EVENT_IOC_ID answers the event's nonzero
        // id (the event carried PERF_FORMAT_ID).
        let idr = log
            .lines()
            .find(|l| l.contains("w25pe idr rc="))
            .unwrap_or("");
        assert_eq!(sfield(idr, "rc="), 0, "idr ioctl != 0");
        assert!(field(idr, "id=") > 0, "idr id not nonzero");
        assert_eq!(field(idr, " ok="), 1, "idr stage verdict != 1");
        // ioc: an unknown command word -> -ENOTTY.
        let ioc = log
            .lines()
            .find(|l| l.contains("w25pe ioc rc="))
            .unwrap_or("");
        assert_eq!(sfield(ioc, "rc="), -25, "ioc door != -ENOTTY");
        assert_eq!(field(ioc, " ok="), 1, "ioc stage verdict != 1");
        // cex: PERF_FLAG_FD_CLOEXEC's open landed O_CLOEXEC --
        // F_GETFD reads FD_CLOEXEC back (cx=1).
        let cex = log
            .lines()
            .find(|l| l.contains("w25pe cex fd="))
            .unwrap_or("");
        assert_eq!(field(cex, "cx="), 1, "cex FD_CLOEXEC not set");
        assert_eq!(field(cex, " ok="), 1, "cex stage verdict != 1");
        // ena: ENABLE + a busy window + the 32-byte
        // {value,te,tr,id} read -- v1 is the task cpu clock in
        // ns; the persona ran, so >0.
        let ena = log
            .lines()
            .find(|l| l.contains("w25pe ena rc="))
            .unwrap_or("");
        assert_eq!(sfield(ena, "rc="), 0, "ena ioctl != 0");
        assert!(sfield(ena, "v1=") > 0, "ena counter read zero");
        assert_eq!(field(ena, " ok="), 1, "ena stage verdict != 1");
        // dis: DISABLE freezes the counter -- two reads across
        // a second busy window return identical (fz=1).
        let dis = log
            .lines()
            .find(|l| l.contains("w25pe dis rc="))
            .unwrap_or("");
        assert_eq!(sfield(dis, "rc="), 0, "dis ioctl != 0");
        assert_eq!(field(dis, "fz="), 1, "dis window not frozen");
        assert_eq!(field(dis, " ok="), 1, "dis stage verdict != 1");
        // rst: PERF_EVENT_IOC_RESET zeroes the count (zv=0).
        let rst = log
            .lines()
            .find(|l| l.contains("w25pe rst rc="))
            .unwrap_or("");
        assert_eq!(sfield(rst, "rc="), 0, "rst ioctl != 0");
        assert_eq!(field(rst, "zv="), 0, "rst read not zeroed");
        assert_eq!(field(rst, " ok="), 1, "rst stage verdict != 1");
        // grp: a GROUP|ID leader read -- {nr, {value,id} x nr}
        // with one child = 40 bytes (rc=40, nr=2).
        let grp = log.lines().find(|l| l.contains("w25pe grp ")).unwrap_or("");
        assert_eq!(sfield(grp, "rc="), 40, "grp leader read != 40");
        assert_eq!(field(grp, "nr="), 2, "grp member count != 2");
        assert_eq!(field(grp, " ok="), 1, "grp stage verdict != 1");
        // mmp: the metadata page -- mmap(1+8 pages) lands
        // version=0/data_offset=4096/data_size=32768.
        let mmp = log.lines().find(|l| l.contains("w25pe mmp ")).unwrap_or("");
        assert_eq!(field(mmp, "mp="), 1, "mmp map != 1");
        assert_eq!(field(mmp, "doff="), 4096, "mmp data_offset != 4096");
        assert_eq!(field(mmp, "dsz="), 32768, "mmp data_size != 32768");
        assert_eq!(field(mmp, "ver="), 0, "mmp version != 0");
        assert_eq!(field(mmp, "mun="), 0, "mmp munmap != 0");
        assert_eq!(field(mmp, " ok="), 1, "mmp stage verdict != 1");
        // cls: the last door on the main fd -> 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25pe cls rc="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "rc="), 0, "cls close != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 13 perf_event_open calls,
        // 5 ioctls, 5 reads.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25pe cnt pe="))
            .unwrap_or("");
        assert_eq!(field(cnt, "pe="), 13, "cnt pe ledger != 13");
        assert_eq!(field(cnt, "ioc="), 5, "cnt ioc ledger != 5");
        assert_eq!(field(cnt, "rd="), 5, "cnt rd ledger != 5");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25pe all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "szl=", "szb=", "typ=", "flg=", "pcc=", "cpb=", "gfb=", "gnp=", "swn=", "opn=",
            "idr=", "ioc=", "cex=", "ena=", "dis=", "rst=", "grp=", "mmp=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < szl < szb < typ < flg < pcc < cpb < gfb < gnp
        // < swn < opn < idr < ioc < cex < ena < dis < rst
        // < grp < mmp < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25pe ini pid=",
            "w25pe szl rc=",
            "w25pe szb rc=",
            "w25pe typ rc=",
            "w25pe flg rc=",
            "w25pe pcc rc=",
            "w25pe cpb rc=",
            "w25pe gfb rc=",
            "w25pe gnp rc=",
            "w25pe swn rc=",
            "w25pe opn fd=",
            "w25pe idr rc=",
            "w25pe ioc rc=",
            "w25pe cex fd=",
            "w25pe ena rc=",
            "w25pe dis rc=",
            "w25pe rst rc=",
            "w25pe grp ",
            "w25pe mmp ",
            "w25pe cls rc=",
            "w25pe cnt pe=",
            "w25pe all ini=",
            "w25pe done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25pe done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25pe done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "szl=", "szb=", "typ=", "flg=", "pcc=", "cpb=", "gfb=", "gnp=", "swn=", "opn=",
            "idr=", "ioc=", "cex=", "ena=", "dis=", "rst=", "grp=", "mmp=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 13 perf_event_open calls,
        // 5 ioctls, 5 reads. The needles ride a leading space
        // -- bare `pe=`/`ioc=`/`rd=` would suffix-collide on
        // this line. NOTE the ledger tail sits after ` pe=`:
        // the stage counter `ioc=1` carries the first
        // ` ioc=` occurrence, so the ledger fields parse
        // inside the ` pe=`-anchored tail.
        assert_eq!(field(line, " pe="), 13, "census pe != 13");
        let tail = &line[line.find(" pe=").unwrap_or(0)..];
        assert_eq!(field(tail, " ioc="), 5, "census ioc != 5");
        assert_eq!(field(tail, " rd="), 5, "census rd != 5");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25pe ini ",
            "w25pe szl ",
            "w25pe szb ",
            "w25pe typ ",
            "w25pe flg ",
            "w25pe pcc ",
            "w25pe cpb ",
            "w25pe gfb ",
            "w25pe gnp ",
            "w25pe swn ",
            "w25pe opn ",
            "w25pe idr ",
            "w25pe ioc ",
            "w25pe cex ",
            "w25pe ena ",
            "w25pe dis ",
            "w25pe rst ",
            "w25pe grp ",
            "w25pe mmp ",
            "w25pe cls ",
            "w25pe cnt ",
            "w25pe all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil page-span + 16 stack
    /// + DDENV, feature w22-virtio-console on) -- the
    /// twenty-two w25pe arms + the pe/ioc/rd ledger parses +
    /// the `w25pe done` print + the dec_field helper grew the
    /// union ELF two pages (first LOAD 155 -> 157; the second
    /// LOAD's +320B stayed inside its existing 17-page
    /// span); the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The
    /// armed literal binds the re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-perf-event"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1687): limit: 4091->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // Re-aim (corr-w25-perf-event, F-7): the healed
        // clause records the true measure -- the pre-heal
        // literal over-measured by one page.
        assert!(
            loader.contains("185 PT_LOAD pages (157+17+11) = demand 202"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25pe census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-perf-event",
            "perf_event_open",
            "E2BIG",
            "ENOENT",
            "ENOTTY",
            "PERF_FORMAT_GROUP",
            "w25pe all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-perf-event",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-perf-event |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_perf_event\"",
            "\"| w25-perf-event |\"",
            "pub mod r_w25_perf_event;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-perf-event/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_perf_event.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_perf_event;"));
        assert!(successor_admits("| w25-perf-event |"));
    }
}
