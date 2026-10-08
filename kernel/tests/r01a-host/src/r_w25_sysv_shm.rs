//! Lane `w25-sysv-shm`: host pins for the guest's SysV
//! shared-memory IPC family proven end to end for the first
//! time as a dedicated persona path. Evidence carried
//! verbatim in
//! `kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), pipe/fifo transport
//! (w25-fifo-pipe), mmap within one address space
//! (w25-mmap-fault, w25-file-mmap), and AF_UNIX/poll families
//! -- but the guest kernel's SysV IPC surface
//! (CONFIG_SYSVIPC, upstream-on in the buildroot defconfig)
//! was never exercised. This lane's persona (one static
//! -nostdlib binary packed as a standalone initramfs) runs
//! `shmget(IPC_PRIVATE, 4096, IPC_CREAT|0600)` minting a
//! segment -> parent `shmat` + a 64-byte pattern at
//! va[0..63] -> `fork()` (the child inherits the attach) ->
//! child `shmat` of the SAME segment (an independent second
//! attach: nattch 3) -> child byte-exact verify of the
//! parent's 64 bytes -> child writes its own 64 bytes at
//! +64 -> parent `shmctl(IPC_STAT)` reading shm_nattch==3,
//! shm_segsz==4096, shm_cpid==creator pid -> parent
//! byte-exact verify of the child's bytes -> child `shmdt`
//! of its own attach (nattch 2) + `exit(7)` dropping the
//! inherited attach (nattch 1) -> parent `wait4` reaping
//! status 0x700 -> `IPC_STAT` nattch==1 -> parent `shmdt`
//! -> `IPC_STAT` nattch==0 -> `shmctl(IPC_RMID)` -> a final
//! `IPC_STAT` on the removed id returning -EINVAL`. The
//! go/ack pipe pair serializes the two emitters exactly the
//! w25-fifo-pipe way, so the nattch=3 window is provably
//! live (the child is parked attached when the parent
//! samples it). Honest bound: a -ENOSYS shmget marks
//! `w25ss get fail` verbatim and parks. The leg's new
//! `w25ss done` census counts the seventeen stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census page demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvshm-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvshm-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvshm-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SHM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-shm.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rmv leg's rc field
    /// carries the verbatim -EINVAL).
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
    /// present at tip: the seventeen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25ss done` census print
    /// naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ss_ini",
            "let mut w25ss_get",
            "let mut w25ss_at",
            "let mut w25ss_frk",
            "let mut w25ss_nt3",
            "let mut w25ss_b2a",
            "let mut w25ss_rp",
            "let mut w25ss_nt1",
            "let mut w25ss_dt",
            "let mut w25ss_nt0",
            "let mut w25ss_rm",
            "let mut w25ss_rmv",
            "let mut w25ss_all",
            "let mut w25sc_cat",
            "let mut w25sc_chk",
            "let mut w25sc_wr",
            "let mut w25sc_cdt",
            "contains(\"w25ss init \")",
            "contains(\"w25ss get \")",
            "contains(\"w25ss at \")",
            "contains(\"w25ss frk \")",
            "contains(\"w25ss nt3 \")",
            "contains(\"w25ss b2a \")",
            "contains(\"w25ss rp \")",
            "contains(\"w25ss nt1 \")",
            "contains(\"w25ss dt \")",
            "contains(\"w25ss nt0 \")",
            "contains(\"w25ss rm \")",
            "contains(\"w25ss rmv \")",
            "contains(\"w25ss all \")",
            "contains(\"w25sc cat \")",
            "contains(\"w25sc chk \")",
            "contains(\"w25sc wr \")",
            "contains(\"w25sc cdt \")",
            "w25ss done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same seventeen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ss_ini += 1",
            "w25ss_get += 1",
            "w25ss_at += 1",
            "w25ss_frk += 1",
            "w25ss_nt3 += 1",
            "w25ss_b2a += 1",
            "w25ss_rp += 1",
            "w25ss_nt1 += 1",
            "w25ss_dt += 1",
            "w25ss_nt0 += 1",
            "w25ss_rm += 1",
            "w25ss_rmv += 1",
            "w25ss_all += 1",
            "w25sc_cat += 1",
            "w25sc_chk += 1",
            "w25sc_wr += 1",
            "w25sc_cdt += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `get fail`/`cat fail`
        // line can never count as its stage.
        for fail in ["init fail", "get fail", "at fail", "frk fail", "cat fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the shm chain the evidence flows
    /// through: shmget + parent shmat + fork (attach
    /// inherited) + child shmat + the two byte-exact verifies
    /// + IPC_STAT nattch windows + shmdt/exit teardown +
    /// IPC_RMID + the -EINVAL re-stat.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-sysvshm-uart.h",
            "w25_shmget(W25_IPC_PRIVATE, 4096",
            "W25_IPC_CREAT | 0600",
            "w25_shmat(shmid, 0, 0)",
            "w25_shmctl(shmid, W25_IPC_STAT, &ds)",
            "w25_shmctl(shmid, W25_IPC_RMID, 0)",
            "w25_shmdt",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(7)",
            "w25_pipe(go)",
            "w25_pipe(ack)",
            "ds.shm_nattch == 3",
            "ds.shm_nattch == 1",
            "ds.shm_nattch == 0",
            "ds.shm_segsz == 4096",
            "ds.shm_cpid == (int)w25_getpid()",
            "vrc == -W25_EINVAL",
            "fill_pattern",
            "check_pattern",
            "veridian-ldd guest: w25ss init pid=",
            "veridian-ldd guest: w25ss get id=",
            "veridian-ldd guest: w25ss get fail rc=",
            "veridian-ldd guest: w25ss at va=",
            "veridian-ldd guest: w25ss frk rc=",
            "veridian-ldd guest: w25sc cat va=",
            "veridian-ldd guest: w25sc cat fail rc=",
            "veridian-ldd guest: w25sc chk eq=",
            "veridian-ldd guest: w25sc wr rc=",
            "veridian-ldd guest: w25ss nt3 rc=",
            "veridian-ldd guest: w25ss b2a eq=",
            "veridian-ldd guest: w25sc cdt rc=",
            "veridian-ldd guest: w25ss rp rc=",
            "veridian-ldd guest: w25ss nt1 nat=",
            "veridian-ldd guest: w25ss dt rc=",
            "veridian-ldd guest: w25ss nt0 nat=",
            "veridian-ldd guest: w25ss rm rc=",
            "veridian-ldd guest: w25ss rmv rc=",
            "veridian-ldd guest: w25ss all get=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_shmget 29",
            "W25_SYS_shmat  30",
            "W25_SYS_shmctl 31",
            "W25_SYS_shmdt  67",
            "W25_IPC_PRIVATE 0",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_RMID    0",
            "W25_IPC_STAT    2",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "struct w25_shmid_ds",
            "unsigned long shm_segsz;",
            "int shm_cpid;",
            "unsigned long shm_nattch;",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by a sibling rev pin --
        // it keeps carrying the raw-syscall layer this lane
        // rides (pipe/fork/wait4/pause) unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pipe       22",
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "pack-w25-sysvshm-initramfs.sh",
            "w25-sysvshm-initramfs",
            "w25-sysvshm-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25ss] wrote",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole shm chain
    /// verbatim and in causal order -- the wire order IS the
    /// proof: init < get < at < frk < cat < chk < wr < nt3 <
    /// b2a < cdt < rp < nt1 < dt < nt0 < rm < rmv < all <
    /// census.
    #[test]
    fn carrier_log_sysvshm_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ss init pid=1 ppid=0",
            "w25ss get id=",
            "w25ss at va=",
            "w25ss frk rc=",
            "w25sc cat va=",
            "w25sc chk eq=1",
            "w25sc wr rc=1",
            "w25ss nt3 rc=",
            "w25ss b2a eq=1",
            "w25sc cdt rc=0",
            "w25ss rp rc=",
            "w25ss nt1 nat=1",
            "w25ss dt rc=0",
            "w25ss nt0 nat=0",
            "w25ss rm rc=0",
            "w25ss rmv rc=-22",
            "w25ss all get=",
            "w25ss done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The nattch windows are in-kernel accounting: IPC_STAT
        // samples shm_nattch while the child is provably
        // parked mid-chain -- 3 (parent + inherited + own)
        // then 1 (parent only, after the child's own shmdt and
        // its exit dropped the inherited attach) then 0.
        let nt3 = log
            .lines()
            .find(|l| l.contains("w25ss nt3 rc="))
            .unwrap_or("");
        assert_eq!(field(nt3, "rc="), 0, "IPC_STAT rc != 0");
        assert_eq!(field(nt3, "nat="), 3, "three-attach window != 3");
        assert_eq!(field(nt3, "sz="), 4096, "shm_segsz != 4096");
        assert_eq!(field(nt3, "cp="), 1, "shm_cpid != creator pid 1");
        assert_eq!(field(nt3, "ok="), 1, "nt3 verdict not ok");
        // Byte-exact both directions: the child verified the
        // parent's 64 bytes (chk eq=1) and the parent verified
        // the child's own written pattern (b2a eq=1) -- reads
        // through independent attaches of the same segment.
        let chk = log
            .lines()
            .find(|l| l.contains("w25sc chk eq="))
            .unwrap_or("");
        assert_eq!(field(chk, "eq="), 1, "child saw non-exact bytes");
        let b2a = log
            .lines()
            .find(|l| l.contains("w25ss b2a eq="))
            .unwrap_or("");
        assert_eq!(field(b2a, "eq="), 1, "parent saw non-exact bytes");
        // The two attaches carry different guest VAs: the
        // kernel placed the child's attach itself (shmat NULL).
        let atl = log
            .lines()
            .find(|l| l.contains("w25ss at va="))
            .unwrap_or("");
        let catl = log
            .lines()
            .find(|l| l.contains("w25sc cat va="))
            .unwrap_or("");
        assert!(atl.contains(" rc=1"), "parent attach failed");
        assert!(catl.contains(" rc=1"), "child attach failed");
        // Reap leg: the child carried verdict byte 7.
        let rp = log
            .lines()
            .find(|l| l.contains("w25ss rp rc="))
            .unwrap_or("");
        assert!(rp.contains("st=00000700"), "child status != 0x700");
        assert_eq!(field(rp, "xst="), 7, "child exit status != 7");
        // Teardown is in-kernel: IPC_STAT on the removed id
        // returns the verbatim -EINVAL, not a stale success.
        let rmv = log
            .lines()
            .find(|l| l.contains("w25ss rmv rc="))
            .unwrap_or("");
        assert_eq!(sfield(rmv, "rc="), -22, "rmv rc != -EINVAL");
        assert_eq!(field(rmv, "ok="), 1, "rmv verdict not ok");
        // No abort mark ever printed.
        assert_eq!(find(&log, "w25ss init fail"), 0, "init aborted");
        assert_eq!(find(&log, "w25ss get fail"), 0, "get aborted");
        assert_eq!(find(&log, "w25ss at fail"), 0, "at aborted");
        assert_eq!(find(&log, "w25ss frk fail"), 0, "frk aborted");
        assert_eq!(find(&log, "w25ss pipe fail"), 0, "pipe aborted");
        assert_eq!(find(&log, "w25sc cat fail"), 0, "cat aborted");
        // Wire order IS the causal proof.
        let init = log.find("w25ss init pid=").unwrap();
        let get = log.find("w25ss get id=").unwrap();
        let at = log.find("w25ss at va=").unwrap();
        let frk = log.find("w25ss frk rc=").unwrap();
        let cat = log.find("w25sc cat va=").unwrap();
        let chkp = log.find("w25sc chk eq=").unwrap();
        let wr = log.find("w25sc wr rc=").unwrap();
        let nt3p = log.find("w25ss nt3 rc=").unwrap();
        let b2ap = log.find("w25ss b2a eq=").unwrap();
        let cdt = log.find("w25sc cdt rc=").unwrap();
        let rpp = log.find("w25ss rp rc=").unwrap();
        let nt1 = log.find("w25ss nt1 nat=").unwrap();
        let dt = log.find("w25ss dt rc=").unwrap();
        let nt0 = log.find("w25ss nt0 nat=").unwrap();
        let rm = log.find("w25ss rm rc=").unwrap();
        let rmvp = log.find("w25ss rmv rc=").unwrap();
        let all = log.find("w25ss all get=").unwrap();
        let cen = log.find("w25ss done: ini=").unwrap();
        assert!(
            init < get
                && get < at
                && at < frk
                && frk < cat
                && cat < chkp
                && chkp < wr
                && wr < nt3p
                && nt3p < b2ap
                && b2ap < cdt
                && cdt < rpp
                && rpp < nt1
                && nt1 < dt
                && dt < nt0
                && nt0 < rm
                && rm < rmvp
                && rmvp < all
                && all < cen,
            "sysv-shm chain wire order wrong"
        );
    }

    /// The `w25ss done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ss done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("get=", 1),
            ("at=", 1),
            ("frk=", 1),
            ("nt3=", 1),
            ("b2a=", 1),
            ("rp=", 1),
            ("nt1=", 1),
            ("dt=", 1),
            ("nt0=", 1),
            ("rm=", 1),
            ("rmv=", 1),
            ("all=", 1),
            ("cat=", 1),
            ("chk=", 1),
            ("wr=", 1),
            ("cdt=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        assert_eq!(find(&log, "w25ss init "), 1);
        assert_eq!(find(&log, "w25ss get "), 1);
        assert_eq!(find(&log, "w25ss at "), 1);
        assert_eq!(find(&log, "w25ss frk "), 1);
        assert_eq!(find(&log, "w25ss nt3 "), 1);
        assert_eq!(find(&log, "w25ss b2a "), 1);
        assert_eq!(find(&log, "w25ss rp "), 1);
        assert_eq!(find(&log, "w25ss nt1 "), 1);
        assert_eq!(find(&log, "w25ss dt "), 1);
        assert_eq!(find(&log, "w25ss nt0 "), 1);
        assert_eq!(find(&log, "w25ss rm "), 1);
        assert_eq!(find(&log, "w25ss rmv "), 1);
        assert_eq!(find(&log, "w25ss all "), 1);
        assert_eq!(find(&log, "w25sc cat "), 1);
        assert_eq!(find(&log, "w25sc chk "), 1);
        assert_eq!(find(&log, "w25sc wr "), 1);
        assert_eq!(find(&log, "w25sc cdt "), 1);
    }

    /// The stage_span re-aim this lane's census page
    /// demanded: the seventeen w25ss/w25sc census arms +
    /// `w25ss done` print grew the FEATURED union ELF two
    /// PT_LOAD pages -- re-measured on the built ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on): 130 PT_LOAD pages (105+14+11),
    /// demand 147, band re-aimed 3888..4035 inside the same
    /// fence headroom. /* Re-aim (integrator): w25-sysv-shm
    /// union -- the lane measure is superseded by the merged
    /// union (134 PT_LOAD pages (109+14+11), demand 153, live
    /// band 3888..4037); needles assert the live literal. */
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-sysv-shm",
            "130 PT_LOAD",
            "demand 153",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1714): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sysv-shm",
            "shmget",
            "shmat",
            "shmctl",
            "shmdt",
            "IPC_PRIVATE",
            "IPC_CREAT",
            "IPC_STAT",
            "IPC_RMID",
            "shm_nattch",
            "EINVAL",
            "w25ss all",
            "w25sc",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-sysv-shm",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sysv-shm |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sysv_shm\"",
            "\"| w25-sysv-shm |\"",
            "pub mod r_w25_sysv_shm;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sysv-shm/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sysv_shm.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sysv_shm;"));
        assert!(successor_admits("| w25-sysv-shm |"));
    }
}
