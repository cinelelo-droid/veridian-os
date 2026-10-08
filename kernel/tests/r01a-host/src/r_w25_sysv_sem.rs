//! Lane `w25-sysv-sem`: host pins for the guest's SysV
//! semaphore IPC family proven end to end for the first time
//! as a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), pipe/fifo transport
//! (w25-fifo-pipe), mmap within one address space
//! (w25-mmap-fault, w25-file-mmap), AF_UNIX/poll families, and
//! the SysV shared-memory leg (w25-sysv-shm) -- but the guest
//! kernel's semaphore half of the SysV surface (semget/semop/
//! semctl over the same CONFIG_SYSVIPC buildroot defconfig) was
//! never exercised. This lane's persona (one static -nostdlib
//! binary packed as a standalone initramfs) runs
//! `semget(IPC_PRIVATE, 4, IPC_CREAT|0600)` minting a four-sem
//! set -> `semctl(SETALL)` seeding {2,1,1,0} -> `semctl(GETALL)`
//! read-back -> `semctl(IPC_STAT)` decoding sem_nsems==4 +
//! nonzero ctime -> a single-op `semop {s3 -1|IPC_NOWAIT}`
//! answering -EAGAIN -> a three-op batch whose IPC_NOWAIT
//! zero-wait refuses and rolls the WHOLE batch back (GETALL
//! still {2,1,1,0}: atomic non-application) -> a two-op batch
//! {s0 -1, s1 +2} landing atomically ({1,3,1,0}) -> fork ->
//! child A arming then blocking in `semop {s1 wait-for-zero}`
//! (parent reads GETZCNT(s1)==1 -- the in-kernel waiter count,
//! no blind sleep) -> parent's `semop {s1 -3}` waking it ->
//! child A's `semop {s2 -1|SEM_UNDO}` then exit(9) -> parent
//! wait4 reaping 0x900 and `semctl(GETVAL s2)`==1 (the undo
//! adj replayed at exit) -> fork -> child B arming then
//! blocking in `semop {s3 -1}` on the empty sem (parent reads
//! GETNCNT(s3)==1) -> parent's `semctl(IPC_RMID)` tearing the
//! set out and the child's semop returning -EIDRM -> wait4
//! reaping 0x800 -> `IPC_STAT` on the removed id answering
//! -EINVAL. The go/ack pipe pair serializes the two emitters
//! the w25-sysv-shm way, and the parent's wake-side marks
//! (zwk/rm2) record rcs sampled before the child woke -- emitted
//! only after the child's ack, so COM1 stays single-writer.
//! Honest bound: a -ENOSYS semget marks `w25se get fail`
//! verbatim and parks. The leg's new `w25se done` census counts
//! the twenty-four stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census pages demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvsem-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvsem-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvsem-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-sem.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the ega/mno/rmv legs' rc
    /// fields carry the verbatim negatives).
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
    /// present at tip: the twenty-four per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25se done` census print
    /// naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25se_ini",
            "let mut w25se_get",
            "let mut w25se_sal",
            "let mut w25se_ga0",
            "let mut w25se_stat",
            "let mut w25se_ega",
            "let mut w25se_mno",
            "let mut w25se_mop",
            "let mut w25se_frk",
            "let mut w25se_zcn",
            "let mut w25se_zwk",
            "let mut w25se_rp",
            "let mut w25se_und",
            "let mut w25se_fr2",
            "let mut w25se_ncn",
            "let mut w25se_rm2",
            "let mut w25se_rp2",
            "let mut w25se_rmv",
            "let mut w25se_all",
            "let mut w25sx_zrm",
            "let mut w25sx_zw0",
            "let mut w25sx_udo",
            "let mut w25sx_brm",
            "let mut w25sx_drm",
            "contains(\"w25se init \")",
            "contains(\"w25se get \")",
            "contains(\"w25se sal \")",
            "contains(\"w25se ga0 \")",
            "contains(\"w25se stat \")",
            "contains(\"w25se ega \")",
            "contains(\"w25se mno \")",
            "contains(\"w25se mop \")",
            "contains(\"w25se frk \")",
            "contains(\"w25se zcn \")",
            "contains(\"w25se zwk \")",
            "contains(\"w25se rp \")",
            "contains(\"w25se und \")",
            "contains(\"w25se fr2 \")",
            "contains(\"w25se ncn \")",
            "contains(\"w25se rm2 \")",
            "contains(\"w25se rp2 \")",
            "contains(\"w25se rmv \")",
            "contains(\"w25se all \")",
            "contains(\"w25sx zrm \")",
            "contains(\"w25sx zw0 \")",
            "contains(\"w25sx udo \")",
            "contains(\"w25sx brm \")",
            "contains(\"w25sx drm \")",
            "w25se done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-four scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25se_ini += 1",
            "w25se_get += 1",
            "w25se_sal += 1",
            "w25se_ga0 += 1",
            "w25se_stat += 1",
            "w25se_ega += 1",
            "w25se_mno += 1",
            "w25se_mop += 1",
            "w25se_frk += 1",
            "w25se_zcn += 1",
            "w25se_zwk += 1",
            "w25se_rp += 1",
            "w25se_und += 1",
            "w25se_fr2 += 1",
            "w25se_ncn += 1",
            "w25se_rm2 += 1",
            "w25se_rp2 += 1",
            "w25se_rmv += 1",
            "w25se_all += 1",
            "w25sx_zrm += 1",
            "w25sx_zw0 += 1",
            "w25sx_udo += 1",
            "w25sx_brm += 1",
            "w25sx_drm += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `get fail`/`frk fail`
        // line can never count as its stage.
        for fail in ["get fail", "sal fail", "frk fail", "fr2 fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the sem chain the evidence flows
    /// through: semget + SETALL/GETALL/IPC_STAT + the
    /// IPC_NOWAIT refusals + the atomic multi-op + the go/ack
    /// serializer + fork x2 + zero-wait/GETZCNT + SEM_UNDO/
    /// GETVAL + blocked-decrement/GETNCNT + IPC_RMID + the
    /// -EINVAL re-stat.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-sysvsem-uart.h",
            "w25_semget(W25_IPC_PRIVATE, 4",
            "W25_IPC_CREAT | 0600",
            "w25_semctl(semid, 0, W25_SETALL",
            "w25_semctl(semid, 0, W25_GETALL",
            "w25_semctl(semid, 0, W25_IPC_STAT",
            "w25_semctl(semid, 1, W25_GETZCNT",
            "w25_semctl(semid, 2, W25_GETVAL",
            "w25_semctl(semid, 3, W25_GETNCNT",
            "w25_semctl(semid, 0, W25_IPC_RMID",
            "w25_semop(semid, ops, 3)",
            "w25_semop(semid, ops, 2)",
            "w25_semop(semid, ops, 1)",
            "w25_semop(semid, &op, 1)",
            "W25_IPC_NOWAIT",
            "W25_SEM_UNDO",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(9)",
            "w25_exit_group(8)",
            "w25_pipe(go)",
            "w25_pipe(ack)",
            "ds.sem_nsems == 4",
            "ds.sem_ctime != 0",
            "rc == -W25_EAGAIN",
            "rc == -W25_EINVAL",
            "veridian-ldd guest: w25se init pid=",
            "veridian-ldd guest: w25se get id=",
            "veridian-ldd guest: w25se get fail rc=",
            "veridian-ldd guest: w25se sal rc=",
            "veridian-ldd guest: w25se sal fail rc=",
            "veridian-ldd guest: w25se ga0 rc=",
            "veridian-ldd guest: w25se stat rc=",
            "veridian-ldd guest: w25se ega rc=",
            "veridian-ldd guest: w25se mno rc=",
            "veridian-ldd guest: w25se mop rc=",
            "veridian-ldd guest: w25se frk rc=",
            "veridian-ldd guest: w25se frk fail",
            "veridian-ldd guest: w25se pipe fail",
            "veridian-ldd guest: w25sx zrm rc=1",
            "veridian-ldd guest: w25se zcn n=",
            "veridian-ldd guest: w25sx zw0 rc=",
            "veridian-ldd guest: w25sx udo rc=",
            "veridian-ldd guest: w25se zwk rc=",
            "veridian-ldd guest: w25se rp rc=",
            "veridian-ldd guest: w25se und v=",
            "veridian-ldd guest: w25se fr2 rc=",
            "veridian-ldd guest: w25se fr2 fail",
            "veridian-ldd guest: w25sx brm rc=1",
            "veridian-ldd guest: w25se ncn n=",
            "veridian-ldd guest: w25sx drm rc=",
            "veridian-ldd guest: w25se rm2 rc=",
            "veridian-ldd guest: w25se rp2 rc=",
            "veridian-ldd guest: w25se rmv rc=",
            "veridian-ldd guest: w25se all get=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_semget 64",
            "W25_SYS_semop  65",
            "W25_SYS_semctl 66",
            "W25_IPC_PRIVATE 0",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_RMID    0",
            "W25_IPC_STAT    2",
            "W25_GETALL      13",
            "W25_GETNCNT     14",
            "W25_GETZCNT     15",
            "W25_SETALL      17",
            "W25_IPC_NOWAIT  00004000",
            "W25_SEM_UNDO    00010000",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "W25_EIDRM  43",
            "struct w25_sembuf",
            "unsigned short sem_num;",
            "short sem_op;",
            "short sem_flg;",
            "struct w25_semid_ds",
            "unsigned long sem_ctime;",
            "unsigned long sem_nsems;",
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
            "pack-w25-sysvsem-initramfs.sh",
            "w25-sysvsem-initramfs",
            "w25-sysvsem-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25se-sysvsem] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole sem chain
    /// verbatim and in causal order -- the wire order IS the
    /// proof: init < get < sal < ga0 < stat < ega < mno < mop
    /// < frk < zrm < zcn < zw0 < udo < zwk < rp < und < fr2
    /// < brm < ncn < drm < rm2 < rp2 < rmv < all < census.
    #[test]
    fn carrier_log_sysvsem_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25se init pid=1 ppid=0",
            "w25se get id=",
            "w25se sal rc=0",
            "w25se ga0 rc=0",
            "w25se stat rc=0",
            "w25se ega rc=-11",
            "w25se mno rc=-11",
            "w25se mop rc=0",
            "w25se frk rc=",
            "w25sx zrm rc=1",
            "w25se zcn n=1",
            "w25sx zw0 rc=0",
            "w25sx udo rc=0",
            "w25se zwk rc=0",
            "w25se rp rc=",
            "w25se und v=1",
            "w25se fr2 rc=",
            "w25sx brm rc=1",
            "w25se ncn n=1",
            "w25sx drm rc=-43",
            "w25se rm2 rc=0",
            "w25se rp2 rc=",
            "w25se rmv rc=-22",
            "w25se all get=",
            "w25se done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The seed round-trip: SETALL {2,1,1,0} lands and
        // GETALL reads it back verbatim.
        let ga0 = log
            .lines()
            .find(|l| l.contains("w25se ga0 rc="))
            .unwrap_or("");
        assert_eq!(sfield(ga0, "rc="), 0, "GETALL rc != 0");
        assert_eq!(field(ga0, "v0="), 2, "sem0 != 2");
        assert_eq!(field(ga0, "v1="), 1, "sem1 != 1");
        assert_eq!(field(ga0, "v2="), 1, "sem2 != 1");
        assert_eq!(field(ga0, "v3="), 0, "sem3 != 0");
        assert_eq!(field(ga0, "ok="), 1, "ga0 verdict not ok");
        // IPC_STAT decodes the live set: nsems==4 and a nonzero
        // ctime (the SETALL stamped it).
        let stat = log
            .lines()
            .find(|l| l.contains("w25se stat rc="))
            .unwrap_or("");
        assert_eq!(field(stat, "ns="), 4, "sem_nsems != 4");
        assert_eq!(field(stat, "ct="), 1, "sem_ctime zero");
        // Atomic non-application: the batch whose zero-wait
        // op carried IPC_NOWAIT failed -EAGAIN and the set
        // still reads {2,1,1,0}.
        let mno = log
            .lines()
            .find(|l| l.contains("w25se mno rc="))
            .unwrap_or("");
        assert_eq!(sfield(mno, "rc="), -11, "mno rc != -EAGAIN");
        assert_eq!(field(mno, "v0="), 2, "mno rolled back: v0");
        assert_eq!(field(mno, "v1="), 1, "mno rolled back: v1");
        assert_eq!(field(mno, "v2="), 1, "mno rolled back: v2");
        assert_eq!(field(mno, "v3="), 0, "mno rolled back: v3");
        // Atomic application: {s0 -1, s1 +2} lands -> {1,3,1,0}.
        let mop = log
            .lines()
            .find(|l| l.contains("w25se mop rc="))
            .unwrap_or("");
        assert_eq!(sfield(mop, "rc="), 0, "mop rc != 0");
        assert_eq!(field(mop, "v0="), 1, "mop v0 != 1");
        assert_eq!(field(mop, "v1="), 3, "mop v1 != 3");
        // The in-kernel waiter counts are the wake proofs:
        // GETZCNT(s1)==1 while the child sat in wait-for-zero,
        // GETNCNT(s3)==1 while it sat in the blocked decrement.
        let zcn = log
            .lines()
            .find(|l| l.contains("w25se zcn n="))
            .unwrap_or("");
        assert_eq!(field(zcn, "n="), 1, "semzcnt != 1");
        let ncn = log
            .lines()
            .find(|l| l.contains("w25se ncn n="))
            .unwrap_or("");
        assert_eq!(field(ncn, "n="), 1, "semncnt != 1");
        // Reap legs: the children carried verdict bytes 9/8.
        let rp = log
            .lines()
            .find(|l| l.contains("w25se rp rc="))
            .unwrap_or("");
        assert!(rp.contains("st=00000900"), "child A status != 0x900");
        assert_eq!(field(rp, "xst="), 9, "child A exit status != 9");
        let rp2 = log
            .lines()
            .find(|l| l.contains("w25se rp2 rc="))
            .unwrap_or("");
        assert!(rp2.contains("st=00000800"), "child B status != 0x800");
        assert_eq!(field(rp2, "xst="), 8, "child B exit status != 8");
        // The undo restore: GETVAL(s2) reads 1 again after the
        // child's exit replayed its SEM_UNDO adj.
        let und = log
            .lines()
            .find(|l| l.contains("w25se und v="))
            .unwrap_or("");
        assert_eq!(field(und, "v="), 1, "s2 not restored");
        assert_eq!(field(und, "ok="), 1, "und verdict not ok");
        // Teardown is in-kernel: IPC_STAT on the removed id
        // returns the verbatim -EINVAL, not a stale success.
        let rmv = log
            .lines()
            .find(|l| l.contains("w25se rmv rc="))
            .unwrap_or("");
        assert_eq!(sfield(rmv, "rc="), -22, "rmv rc != -EINVAL");
        assert_eq!(field(rmv, "ok="), 1, "rmv verdict not ok");
        // No abort mark ever printed.
        assert_eq!(find(&log, "w25se init fail"), 0, "init aborted");
        assert_eq!(find(&log, "w25se get fail"), 0, "get aborted");
        assert_eq!(find(&log, "w25se sal fail"), 0, "sal aborted");
        assert_eq!(find(&log, "w25se pipe fail"), 0, "pipe aborted");
        assert_eq!(find(&log, "w25se frk fail"), 0, "frk aborted");
        assert_eq!(find(&log, "w25se fr2 fail"), 0, "fr2 aborted");
        // Wire order IS the causal proof.
        let init = log.find("w25se init pid=").unwrap();
        let get = log.find("w25se get id=").unwrap();
        let sal = log.find("w25se sal rc=").unwrap();
        let ga0p = log.find("w25se ga0 rc=").unwrap();
        let statp = log.find("w25se stat rc=").unwrap();
        let ega = log.find("w25se ega rc=").unwrap();
        let mnop = log.find("w25se mno rc=").unwrap();
        let mopp = log.find("w25se mop rc=").unwrap();
        let frk = log.find("w25se frk rc=").unwrap();
        let zrm = log.find("w25sx zrm rc=").unwrap();
        let zcnp = log.find("w25se zcn n=").unwrap();
        let zw0 = log.find("w25sx zw0 rc=").unwrap();
        let udo = log.find("w25sx udo rc=").unwrap();
        let zwk = log.find("w25se zwk rc=").unwrap();
        let rpp = log.find("w25se rp rc=").unwrap();
        let undp = log.find("w25se und v=").unwrap();
        let fr2 = log.find("w25se fr2 rc=").unwrap();
        let brm = log.find("w25sx brm rc=").unwrap();
        let ncnp = log.find("w25se ncn n=").unwrap();
        let drm = log.find("w25sx drm rc=").unwrap();
        let rm2 = log.find("w25se rm2 rc=").unwrap();
        let rp2p = log.find("w25se rp2 rc=").unwrap();
        let rmvp = log.find("w25se rmv rc=").unwrap();
        let all = log.find("w25se all get=").unwrap();
        let cen = log.find("w25se done: ini=").unwrap();
        assert!(
            init < get
                && get < sal
                && sal < ga0p
                && ga0p < statp
                && statp < ega
                && ega < mnop
                && mnop < mopp
                && mopp < frk
                && frk < zrm
                && zrm < zcnp
                && zcnp < zw0
                && zw0 < udo
                && udo < zwk
                && zwk < rpp
                && rpp < undp
                && undp < fr2
                && fr2 < brm
                && brm < ncnp
                && ncnp < drm
                && drm < rm2
                && rm2 < rp2p
                && rp2p < rmvp
                && rmvp < all
                && all < cen,
            "sysv-sem chain wire order wrong"
        );
    }

    /// The `w25se done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25se done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("get=", 1),
            ("sal=", 1),
            ("ga0=", 1),
            ("stat=", 1),
            ("ega=", 1),
            ("mno=", 1),
            ("mop=", 1),
            ("frk=", 1),
            ("zcn=", 1),
            ("zwk=", 1),
            ("rp=", 1),
            ("und=", 1),
            ("fr2=", 1),
            ("ncn=", 1),
            ("rm2=", 1),
            ("rp2=", 1),
            ("rmv=", 1),
            ("all=", 1),
            ("zrm=", 1),
            ("zw0=", 1),
            ("udo=", 1),
            ("brm=", 1),
            ("drm=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        assert_eq!(find(&log, "w25se init "), 1);
        assert_eq!(find(&log, "w25se get "), 1);
        assert_eq!(find(&log, "w25se sal "), 1);
        assert_eq!(find(&log, "w25se ga0 "), 1);
        assert_eq!(find(&log, "w25se stat "), 1);
        assert_eq!(find(&log, "w25se ega "), 1);
        assert_eq!(find(&log, "w25se mno "), 1);
        assert_eq!(find(&log, "w25se mop "), 1);
        assert_eq!(find(&log, "w25se frk "), 1);
        assert_eq!(find(&log, "w25se zcn "), 1);
        assert_eq!(find(&log, "w25se zwk "), 1);
        assert_eq!(find(&log, "w25se rp "), 1);
        assert_eq!(find(&log, "w25se und "), 1);
        assert_eq!(find(&log, "w25se fr2 "), 1);
        assert_eq!(find(&log, "w25se ncn "), 1);
        assert_eq!(find(&log, "w25se rm2 "), 1);
        assert_eq!(find(&log, "w25se rp2 "), 1);
        assert_eq!(find(&log, "w25se rmv "), 1);
        assert_eq!(find(&log, "w25se all "), 1);
        assert_eq!(find(&log, "w25sx zrm "), 1);
        assert_eq!(find(&log, "w25sx zw0 "), 1);
        assert_eq!(find(&log, "w25sx udo "), 1);
        assert_eq!(find(&log, "w25sx brm "), 1);
        assert_eq!(find(&log, "w25sx drm "), 1);
    }

    /// The stage_span re-aim this lane's census pages
    /// demanded: the twenty-four w25se/w25sx census arms +
    /// `w25se done` print grew the FEATURED union ELF's first
    /// PT_LOAD two pages -- re-measured on the built ELF
    /// (readelf per-segment page-span + 16 stack + DDENV,
    /// feature w22-virtio-console on): 136 PT_LOAD pages
    /// (111+14+11), demand 153, band re-aimed 3888..4041
    /// inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-sysv-sem",
            "136 PT_LOAD",
            "demand 153",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1713): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sysv-sem",
            "semget",
            "semop",
            "semctl",
            "IPC_PRIVATE",
            "IPC_CREAT",
            "SETALL",
            "GETALL",
            "IPC_STAT",
            "IPC_NOWAIT",
            "SEM_UNDO",
            "IPC_RMID",
            "GETZCNT",
            "GETNCNT",
            "EAGAIN",
            "EIDRM",
            "EINVAL",
            "w25se all",
            "w25sx",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-sysv-sem",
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
        assert!(tracker.contains("| w25-sysv-sem |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sysv_sem\"",
            "\"| w25-sysv-sem |\"",
            "pub mod r_w25_sysv_sem;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sysv-sem/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sysv_sem.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sysv_sem;"));
        assert!(successor_admits("| w25-sysv-sem |"));
    }
}
