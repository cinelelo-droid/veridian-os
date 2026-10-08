//! Lane `w25-sysv-msq`: host pins for the guest's SysV message
//! queue IPC family proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), pipe/fifo transport
//! (w25-fifo-pipe), POSIX message queues (w25-posix-mq), and
//! the SysV shared-memory + semaphore legs (w25-sysv-shm,
//! w25-sysv-sem) -- but the guest kernel's message-queue half
//! of the SysV surface (msgget/msgsnd/msgrcv/msgctl over the
//! same CONFIG_SYSVIPC buildroot defconfig) was never
//! exercised. This lane's persona (one static -nostdlib binary
//! packed as a standalone initramfs) runs
//! `msgget(IPC_PRIVATE, IPC_CREAT|0600)` minting a queue ->
//! three `msgsnd`s at mtypes 1/2/3 -> `msgrcv(msgtyp=2)`
//! pulling the MIDDLE type out of order (FIFO inside the type)
//! -> `msgctl(IPC_STAT)` decoding a real msqid_ds (qnum==2,
//! cbytes==22, lspid==1, ctime nonzero, qbytes verbatim) ->
//! a 64-byte type-4 message refused -E2BIG at msgsz=32 without
//! MSG_NOERROR (stays queued) -> the same receive with
//! MSG_NOERROR truncating to rc=32 and consuming -> a
//! msgtyp=9 `IPC_NOWAIT` receive answering -ENOMSG on the
//! {1,3} queue -> fork -> child A arming then blocking in
//! `msgrcv(msgtyp=7)` while the parent polls the child's live
//! `/proc/<pid>/syscall` for nr 70 = sys_msgrcv (the in-kernel
//! blocked-waiter proof -- the msqid_ds has no GETZCNT analog,
//! so the waiter's own kernel frame is the readback) -> the
//! parent's type-7 `msgsnd` waking it (`rcv rc=11 mt=7`) ->
//! wait4 reaping `st=00000900 xst=9` -> `IPC_STAT` reading
//! `lrpid==child` + nonzero `rtime` (the kernel recorded the
//! receiver) -> fork -> child B arming then blocking in the
//! same typed wait (nr 70 re-proven) -> the parent's
//! `msgctl(IPC_RMID)` tearing the queue out and the child's
//! msgrcv returning -EIDRM -> wait4 reaping `st=00000800
//! xst=8` -> post-removal `IPC_STAT` AND `msgsnd` on the dead
//! id both answering -EINVAL. The go/ack pipe pair serializes
//! the two emitters the w25-sysv-shm/sysv-sem way, and the
//! parent's wake-side marks (snw/rm2) record rcs sampled
//! before the child woke -- emitted only after the child's
//! ack, so COM1 stays single-writer.
//!
//! Census discipline (dispatch contract): every counted
//! `w25sm <stage>`/`w25sn <stage>` mark is emitted ONLY after
//! its stage's rc check passes -- an aborting stage emits
//! `w25sm fail <stage>`/`w25sn fail <stage>` instead, a line
//! the stage needles structurally cannot alias (the `fail`
//! token sits between the prefix and the stage name), so the
//! census needs zero fail-exclusion guards (the
//! F-W25SP-REV-2 / F-W25EFD-REV-1 emit-before-check defect
//! class cannot exist here). Honest bound: a -ENOSYS msgget
//! marks `w25sm fail get` verbatim and parks. The leg's new
//! `w25sm done` census counts the twenty-three stage markers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvmsq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvmsq-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvmsq-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_MSQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the e2b/nwt/drm/rmv legs' rc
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
    /// present at tip: the twenty-three per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, and the
    /// `w25sm done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort lines
    /// carry `fail` between the prefix and the stage name
    /// (`w25sm fail get`), which no `w25sm get ` needle can
    /// match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sm_ini",
            "let mut w25sm_get",
            "let mut w25sm_snd",
            "let mut w25sm_typ",
            "let mut w25sm_stt",
            "let mut w25sm_e2b",
            "let mut w25sm_noe",
            "let mut w25sm_nwt",
            "let mut w25sm_frk",
            "let mut w25sm_syc",
            "let mut w25sm_snw",
            "let mut w25sm_rp",
            "let mut w25sm_lsp",
            "let mut w25sm_fr2",
            "let mut w25sm_sc2",
            "let mut w25sm_rm2",
            "let mut w25sm_rp2",
            "let mut w25sm_rmv",
            "let mut w25sm_all",
            "let mut w25sn_arm",
            "let mut w25sn_rcv",
            "let mut w25sn_brm",
            "let mut w25sn_drm",
            "contains(\"w25sm init \")",
            "contains(\"w25sm get \")",
            "contains(\"w25sm snd \")",
            "contains(\"w25sm typ \")",
            "contains(\"w25sm stt \")",
            "contains(\"w25sm e2b \")",
            "contains(\"w25sm noe \")",
            "contains(\"w25sm nwt \")",
            "contains(\"w25sm frk \")",
            "contains(\"w25sm syc \")",
            "contains(\"w25sm snw \")",
            "contains(\"w25sm rp \")",
            "contains(\"w25sm lsp \")",
            "contains(\"w25sm fr2 \")",
            "contains(\"w25sm sc2 \")",
            "contains(\"w25sm rm2 \")",
            "contains(\"w25sm rp2 \")",
            "contains(\"w25sm rmv \")",
            "contains(\"w25sm all \")",
            "contains(\"w25sn arm \")",
            "contains(\"w25sn rcv \")",
            "contains(\"w25sn brm \")",
            "contains(\"w25sn drm \")",
            "w25sm done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-three scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sm_ini += 1",
            "w25sm_get += 1",
            "w25sm_snd += 1",
            "w25sm_typ += 1",
            "w25sm_stt += 1",
            "w25sm_e2b += 1",
            "w25sm_noe += 1",
            "w25sm_nwt += 1",
            "w25sm_frk += 1",
            "w25sm_syc += 1",
            "w25sm_snw += 1",
            "w25sm_rp += 1",
            "w25sm_lsp += 1",
            "w25sm_fr2 += 1",
            "w25sm_sc2 += 1",
            "w25sm_rm2 += 1",
            "w25sm_rp2 += 1",
            "w25sm_rmv += 1",
            "w25sm_all += 1",
            "w25sn_arm += 1",
            "w25sn_rcv += 1",
            "w25sn_brm += 1",
            "w25sn_drm += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25sm fail").count(),
            0,
            "a w25sm fail guard would be dead code"
        );
        assert_eq!(
            leg.matches("contains(\"w25sn fail").count(),
            0,
            "a w25sn fail guard would be dead code"
        );
    }

    /// The persona carries the msq chain the evidence flows
    /// through: msgget + the three typed sends + the type-2
    /// out-of-order receive + IPC_STAT msqid_ds decode + the
    /// -E2BIG refusal + MSG_NOERROR truncation + the IPC_NOWAIT
    /// -ENOMSG + the go/ack serializer + fork x2 + the
    /// /proc/<pid>/syscall nr-70 blocked-waiter proof + the
    /// wake send + wait4 + lrpid readback + IPC_RMID + the
    /// -EIDRM wake + the -EINVAL post-removal pair.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-sysvmsq-uart.h",
            "w25_msgget(W25_IPC_PRIVATE, W25_IPC_CREAT | 0600)",
            "w25_msgrcv(msqid, &rx, 64, 2, 0)",
            "w25_msgrcv(msqid, &rx, 32, 4, 0)",
            "w25_msgrcv(msqid, &rx, 32, 4, W25_MSG_NOERROR)",
            "w25_msgrcv(msqid, &rx, 64, 9, W25_IPC_NOWAIT)",
            "w25_msgrcv(msqid, &rx, 64, 7, 0)",
            "w25_msgctl(msqid, W25_IPC_STAT, (unsigned long)&ds)",
            "w25_msgctl(msqid, W25_IPC_RMID, 0)",
            "w25_msgsnd(msqid, &tx, 11, W25_IPC_NOWAIT)",
            "sm_send(msqid, &tx, 7, mw, 11)",
            "sm_wait_msgrcv",
            "sm_syscall_nr",
            "/syscall",
            "ds.msg_qnum == 2",
            "ds.msg_cbytes == 22",
            "ds.msg_lspid == 1",
            "ds.msg_ctime != 0",
            "ds.msg_lrpid == (int)c",
            "ds.msg_rtime != 0",
            "rc == -W25_E2BIG",
            "rc == -W25_ENOMSG",
            "rc == -W25_EIDRM",
            "rc == -W25_EINVAL && rc2 == -W25_EINVAL",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_exit_group(9)",
            "w25_exit_group(8)",
            "w25_pipe(go)",
            "w25_pipe(ack)",
            "veridian-ldd guest: w25sm init pid=",
            "veridian-ldd guest: w25sm get id=",
            "veridian-ldd guest: w25sm fail get",
            "veridian-ldd guest: w25sm snd r0=0",
            "veridian-ldd guest: w25sm fail snd",
            "veridian-ldd guest: w25sm typ rc=10",
            "veridian-ldd guest: w25sm fail typ",
            "veridian-ldd guest: w25sm stt rc=0",
            "veridian-ldd guest: w25sm fail stt",
            "veridian-ldd guest: w25sm e2b rc=-7",
            "veridian-ldd guest: w25sm fail e2b",
            "veridian-ldd guest: w25sm noe rc=32",
            "veridian-ldd guest: w25sm fail noe",
            "veridian-ldd guest: w25sm nwt rc=-42",
            "veridian-ldd guest: w25sm fail nwt",
            "veridian-ldd guest: w25sm frk rc=",
            "veridian-ldd guest: w25sm fail pipe",
            "veridian-ldd guest: w25sm fail frk",
            "veridian-ldd guest: w25sm syc nr=70",
            "veridian-ldd guest: w25sm fail syc",
            "veridian-ldd guest: w25sm snw rc=0",
            "veridian-ldd guest: w25sm fail snw",
            "veridian-ldd guest: w25sm rp rc=",
            "veridian-ldd guest: w25sm fail rp",
            "veridian-ldd guest: w25sm lsp rc=0",
            "veridian-ldd guest: w25sm fail lsp",
            "veridian-ldd guest: w25sm fr2 rc=",
            "veridian-ldd guest: w25sm fail fr2",
            "veridian-ldd guest: w25sm sc2 nr=70",
            "veridian-ldd guest: w25sm fail sc2",
            "veridian-ldd guest: w25sm rm2 rc=0",
            "veridian-ldd guest: w25sm fail rm2",
            "veridian-ldd guest: w25sm rp2 rc=",
            "veridian-ldd guest: w25sm fail rp2",
            "veridian-ldd guest: w25sm rmv st=-22",
            "veridian-ldd guest: w25sm fail rmv",
            "veridian-ldd guest: w25sm all get=",
            "veridian-ldd guest: w25sn arm rc=1",
            "veridian-ldd guest: w25sn rcv rc=11",
            "veridian-ldd guest: w25sn fail rcv",
            "veridian-ldd guest: w25sn brm rc=1",
            "veridian-ldd guest: w25sn drm rc=-43",
            "veridian-ldd guest: w25sn fail drm",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every `w25sm/w25sn fail <stage>` string in
        // the persona carries the `fail` token between the
        // prefix and the stage name -- the census needles can
        // structurally never match them.
        let fail_marks = init.matches(" guest: w25sm fail ").count()
            + init.matches(" guest: w25sn fail ").count();
        assert!(fail_marks >= 15, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract: `init`'s own stage emits run
        // before the queue ops, the receive legs before the
        // forks, the forks before the children, the removal
        // legs last -- check the string sites sit in order.
        let get = init.find("w25_msgget(W25_IPC_PRIVATE").unwrap();
        let sndp = init.find("sm_send(msqid, &tx, 1, m1, 10)").unwrap();
        let typ = init.find("w25_msgrcv(msqid, &rx, 64, 2, 0)").unwrap();
        let sttp = init.find("w25_msgctl(msqid, W25_IPC_STAT").unwrap();
        let e2b = init.find("w25_msgrcv(msqid, &rx, 32, 4, 0)").unwrap();
        let noe = init
            .find("w25_msgrcv(msqid, &rx, 32, 4, W25_MSG_NOERROR)")
            .unwrap();
        let nwt = init
            .find("w25_msgrcv(msqid, &rx, 64, 9, W25_IPC_NOWAIT)")
            .unwrap();
        let frk = init.find("child_a(go[0]").unwrap();
        let fr2 = init.find("child_b(go[0]").unwrap();
        assert!(
            get < sndp
                && sndp < typ
                && typ < sttp
                && sttp < e2b
                && e2b < noe
                && noe < nwt
                && nwt < frk
                && frk < fr2,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_msgget 68",
            "W25_SYS_msgsnd 69",
            "W25_SYS_msgrcv 70",
            "W25_SYS_msgctl 71",
            "W25_IPC_PRIVATE 0",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_EXCL    00002000",
            "W25_IPC_NOWAIT  00004000",
            "W25_MSG_NOERROR 00010000",
            "W25_MSG_EXCEPT  00020000",
            "W25_IPC_RMID    0",
            "W25_IPC_SET     1",
            "W25_IPC_STAT    2",
            "W25_E2BIG  7",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "W25_ENOMSG 42",
            "W25_EIDRM  43",
            "struct w25_msqbuf",
            "long mtype;",
            "char mtext[64];",
            "struct w25_msqid_ds",
            "unsigned long msg_ctime;",
            "unsigned long msg_cbytes;",
            "unsigned long msg_qnum;",
            "unsigned long msg_qbytes;",
            "int msg_lspid;",
            "int msg_lrpid;",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by a sibling rev pin --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/pipe/fork/wait4/nanosleep) unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_pipe       22",
            "W25_SYS_nanosleep  35",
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
            "w25-sysvmsq-initramfs",
            "w25-sysvmsq-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25sm-sysvmsq] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole msq chain
    /// verbatim and in causal order -- the wire order IS the
    /// proof: init < get < snd < typ < stt < e2b < noe < nwt
    /// < frk < arm < syc < rcv < snw < rp < lsp < fr2 < brm
    /// < sc2 < drm < rm2 < rp2 < rmv < all < census.
    #[test]
    fn carrier_log_sysvmsq_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sm init pid=1 ppid=0",
            "w25sm get id=",
            "w25sm snd r0=0 r1=0 r2=0 ok=1",
            "w25sm typ rc=10 mt=2 ok=1",
            "w25sm stt rc=0 qn=2 cb=22 lsp=1",
            "w25sm e2b rc=-7 ok=1",
            "w25sm noe rc=32 mt=4 ok=1",
            "w25sm nwt rc=-42 ok=1",
            "w25sm frk rc=",
            "w25sn arm rc=1",
            "w25sm syc nr=70 ok=1",
            "w25sn rcv rc=11 mt=7 ok=1",
            "w25sm snw rc=0 ok=1",
            "w25sm rp rc=",
            "w25sm lsp rc=0",
            "w25sm fr2 rc=",
            "w25sn brm rc=1",
            "w25sm sc2 nr=70 ok=1",
            "w25sn drm rc=-43",
            "w25sm rm2 rc=0 ok=1",
            "w25sm rp2 rc=",
            "w25sm rmv st=-22 sn=-22 ok=1",
            "w25sm all get=",
            "w25sm done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // IPC_STAT decoded the live queue: qnum==2 (types {1,3}
        // remain after the type-2 pull), cbytes==22 (10+12),
        // lspid==1 (init was the last sender), ctime nonzero,
        // and qbytes reports the kernel's real cap verbatim.
        let stt = log
            .lines()
            .find(|l| l.contains("w25sm stt rc="))
            .unwrap_or("");
        assert_eq!(field(stt, "qn="), 2, "msg_qnum != 2");
        assert_eq!(field(stt, "cb="), 22, "msg_cbytes != 22");
        assert_eq!(field(stt, "lsp="), 1, "msg_lspid != 1");
        assert_eq!(field(stt, "ct="), 1, "msg_ctime zero");
        assert!(field(stt, "qb=") > 0, "msg_qbytes zero");
        assert_eq!(field(stt, "ok="), 1, "stt verdict not ok");
        // The type-selection receive pulled the MIDDLE type:
        // rc=10 bytes, mtype=2.
        let typ = log
            .lines()
            .find(|l| l.contains("w25sm typ rc="))
            .unwrap_or("");
        assert_eq!(field(typ, "rc="), 10, "typ rc != 10");
        assert_eq!(field(typ, "mt="), 2, "typ mtype != 2");
        // The oversized-refusal receive answered -E2BIG and the
        // MSG_NOERROR retry truncated to 32 consuming it.
        let e2b = log
            .lines()
            .find(|l| l.contains("w25sm e2b rc="))
            .unwrap_or("");
        assert_eq!(sfield(e2b, "rc="), -7, "e2b rc != -E2BIG");
        let noe = log
            .lines()
            .find(|l| l.contains("w25sm noe rc="))
            .unwrap_or("");
        assert_eq!(field(noe, "rc="), 32, "noe rc != 32");
        assert_eq!(field(noe, "mt="), 4, "noe mtype != 4");
        // IPC_NOWAIT on an absent type: -ENOMSG, not a block,
        // not another type's message.
        let nwt = log
            .lines()
            .find(|l| l.contains("w25sm nwt rc="))
            .unwrap_or("");
        assert_eq!(sfield(nwt, "rc="), -42, "nwt rc != -ENOMSG");
        // The in-kernel blocked-waiter proofs: the child's live
        // /proc/<pid>/syscall read nr 70 = sys_msgrcv at both
        // parked waits.
        let syc = log
            .lines()
            .find(|l| l.contains("w25sm syc nr="))
            .unwrap_or("");
        assert_eq!(field(syc, "nr="), 70, "syc nr != 70");
        let sc2 = log
            .lines()
            .find(|l| l.contains("w25sm sc2 nr="))
            .unwrap_or("");
        assert_eq!(field(sc2, "nr="), 70, "sc2 nr != 70");
        // Child A's wake receive: 11 bytes of the type-7
        // "w25msq-wake" payload.
        let rcv = log
            .lines()
            .find(|l| l.contains("w25sn rcv rc="))
            .unwrap_or("");
        assert_eq!(field(rcv, "rc="), 11, "rcv rc != 11");
        assert_eq!(field(rcv, "mt="), 7, "rcv mtype != 7");
        // Reap legs: the children carried verdict bytes 9/8.
        let rp = log
            .lines()
            .find(|l| l.contains("w25sm rp rc="))
            .unwrap_or("");
        assert!(rp.contains("st=00000900"), "child A status != 0x900");
        assert_eq!(field(rp, "xst="), 9, "child A exit status != 9");
        let rp2 = log
            .lines()
            .find(|l| l.contains("w25sm rp2 rc="))
            .unwrap_or("");
        assert!(rp2.contains("st=00000800"), "child B status != 0x800");
        assert_eq!(field(rp2, "xst="), 8, "child B exit status != 8");
        // The kernel recorded the receiver: IPC_STAT after the
        // wake reads msg_lrpid == child A's pid and a stamped
        // msg_rtime, with the queue back to the {1,3} pair.
        let lsp = log
            .lines()
            .find(|l| l.contains("w25sm lsp rc="))
            .unwrap_or("");
        assert_eq!(field(lsp, "rt="), 1, "msg_rtime zero");
        assert_eq!(field(lsp, "qn="), 2, "lsp qnum != 2");
        assert!(field(lsp, "lr=") > 0, "msg_lrpid zero");
        assert_eq!(field(lsp, "ok="), 1, "lsp verdict not ok");
        // Child B woke -EIDRM off the IPC_RMID, and the dead id
        // refuses IPC_STAT AND msgsnd with -EINVAL each.
        let drm = log
            .lines()
            .find(|l| l.contains("w25sn drm rc="))
            .unwrap_or("");
        assert_eq!(sfield(drm, "rc="), -43, "drm rc != -EIDRM");
        let rmv = log
            .lines()
            .find(|l| l.contains("w25sm rmv st="))
            .unwrap_or("");
        assert_eq!(sfield(rmv, "st="), -22, "rmv stat rc != -EINVAL");
        assert_eq!(sfield(rmv, "sn="), -22, "rmv send rc != -EINVAL");
        assert_eq!(field(rmv, "ok="), 1, "rmv verdict not ok");
        // The aggregate: every parent verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25sm all get="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25sm fail get",
            "w25sm fail snd",
            "w25sm fail typ",
            "w25sm fail stt",
            "w25sm fail e2b",
            "w25sm fail noe",
            "w25sm fail nwt",
            "w25sm fail pipe",
            "w25sm fail frk",
            "w25sm fail syc",
            "w25sm fail snw",
            "w25sm fail rp",
            "w25sm fail lsp",
            "w25sm fail fr2",
            "w25sm fail sc2",
            "w25sm fail rm2",
            "w25sm fail rp2",
            "w25sm fail rmv",
            "w25sn fail rcv",
            "w25sn fail drm",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let init = log.find("w25sm init pid=").unwrap();
        let get = log.find("w25sm get id=").unwrap();
        let snd = log.find("w25sm snd r0=0").unwrap();
        let typ2 = log.find("w25sm typ rc=").unwrap();
        let sttp = log.find("w25sm stt rc=").unwrap();
        let e2bp = log.find("w25sm e2b rc=").unwrap();
        let noep = log.find("w25sm noe rc=").unwrap();
        let nwt2 = log.find("w25sm nwt rc=").unwrap();
        let frk = log.find("w25sm frk rc=").unwrap();
        let arm = log.find("w25sn arm rc=").unwrap();
        let syc2 = log.find("w25sm syc nr=").unwrap();
        let rcv2 = log.find("w25sn rcv rc=").unwrap();
        let snw = log.find("w25sm snw rc=").unwrap();
        let rpp = log.find("w25sm rp rc=").unwrap();
        let lspp = log.find("w25sm lsp rc=").unwrap();
        let fr2 = log.find("w25sm fr2 rc=").unwrap();
        let brm = log.find("w25sn brm rc=").unwrap();
        let sc2p = log.find("w25sm sc2 nr=").unwrap();
        let drm2 = log.find("w25sn drm rc=").unwrap();
        let rm2 = log.find("w25sm rm2 rc=").unwrap();
        let rp2p = log.find("w25sm rp2 rc=").unwrap();
        let rmvp = log.find("w25sm rmv st=").unwrap();
        let allp = log.find("w25sm all get=").unwrap();
        let cen = log.find("w25sm done: ini=").unwrap();
        assert!(
            init < get
                && get < snd
                && snd < typ2
                && typ2 < sttp
                && sttp < e2bp
                && e2bp < noep
                && noep < nwt2
                && nwt2 < frk
                && frk < arm
                && arm < syc2
                && syc2 < rcv2
                && rcv2 < snw
                && snw < rpp
                && rpp < lspp
                && lspp < fr2
                && fr2 < brm
                && brm < sc2p
                && sc2p < drm2
                && drm2 < rm2
                && rm2 < rp2p
                && rp2p < rmvp
                && rmvp < allp
                && allp < cen,
            "sysv-msq chain wire order wrong"
        );
    }

    /// The `w25sm done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sm done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("get=", 1),
            ("snd=", 1),
            ("typ=", 1),
            ("stt=", 1),
            ("e2b=", 1),
            ("noe=", 1),
            ("nwt=", 1),
            ("frk=", 1),
            ("syc=", 1),
            ("snw=", 1),
            ("rp=", 1),
            ("lsp=", 1),
            ("fr2=", 1),
            ("sc2=", 1),
            ("rm2=", 1),
            ("rp2=", 1),
            ("rmv=", 1),
            ("all=", 1),
            ("arm=", 1),
            ("rcv=", 1),
            ("brm=", 1),
            ("drm=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25sm init ",
            "w25sm get ",
            "w25sm snd ",
            "w25sm typ ",
            "w25sm stt ",
            "w25sm e2b ",
            "w25sm noe ",
            "w25sm nwt ",
            "w25sm frk ",
            "w25sm syc ",
            "w25sm snw ",
            "w25sm rp ",
            "w25sm lsp ",
            "w25sm fr2 ",
            "w25sm sc2 ",
            "w25sm rm2 ",
            "w25sm rp2 ",
            "w25sm rmv ",
            "w25sm all ",
            "w25sn arm ",
            "w25sn rcv ",
            "w25sn brm ",
            "w25sn drm ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages
    /// demanded: the twenty-three w25sm/w25sn census arms +
    /// `w25sm done` print grew the FEATURED union ELF's first
    /// PT_LOAD one page -- re-measured on the built ELF
    /// (readelf per-segment page-span + 16 stack + DDENV,
    /// feature w22-virtio-console on): 137 PT_LOAD pages
    /// (112+14+11), demand 154, band re-aimed 3888..4042
    /// inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-sysv-msq",
            "137 PT_LOAD",
            "demand 154",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1712): limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sysv-msq",
            "msgget",
            "msgsnd",
            "msgrcv",
            "msgctl",
            "IPC_PRIVATE",
            "IPC_CREAT",
            "IPC_STAT",
            "IPC_NOWAIT",
            "IPC_RMID",
            "MSG_NOERROR",
            "E2BIG",
            "ENOMSG",
            "EIDRM",
            "EINVAL",
            "msqid_ds",
            "/syscall",
            "w25sm all",
            "w25sn",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-sysv-msq",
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
        assert!(tracker.contains("| w25-sysv-msq |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sysv_msq\"",
            "\"| w25-sysv-msq |\"",
            "pub mod r_w25_sysv_msq;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sysv-msq/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sysv_msq.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sysv_msq;"));
        assert!(successor_admits("| w25-sysv-msq |"));
    }
}
