//! Lane `w25-process-vm`: host pins for the guest's
//! cross-process-memory door (process_vm_readv /
//! process_vm_writev) proven end to end as the measured object
//! for the first time. Evidence carried verbatim in
//! `kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log`.
//!
//! The guest has fork/wait4/pipe (w25-process-lifecycle,
//! w25-ptrace) but no `process_vm_*` mark existed anywhere in
//! the tree -- the kernel's cross-process-copy path was
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) forks a child that fills a 64-byte
//! pattern buffer, publishes {buf, scratch, word0} down a pipe
//! (the remote iov bases are child-reported, never
//! fabricated), and parks on a go-pipe. The parent then:
//! process_vm_readv of the child's buffer byte-exact into its
//! own (rc 64, mm 0, the read-back word0 printed verbatim),
//! process_vm_writev of a payload into the child's scratch
//! (rc 64), the bogus-remote-address -EFAULT door, the
//! oversized 1MiB ask's honest bound (a partial rc or an
//! error -- never the full ask), the child's own post-write
//! read-back posted down the pipe (the parent compares
//! byte-exact against the payload), wait4 reaping exit status
//! 6, and a fresh readv on the reaped pid's -ESRCH answer.
//! Single-writer rule: the child never touches COM1 -- every
//! mark emits from the parent AFTER its own rc check carrying
//! the rc verbatim. The leg's new `w25pv done` census counts
//! the eleven stage markers plus the cnt mark's rd/wr
//! bytes-moved fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-vm-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-vm-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-process-vm-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_VM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-process-vm.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like rc=-14).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (hex words and
    /// addresses are not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eleven per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the `w25pv
    /// done` census print naming every counter -- printing
    /// strictly after w25-netlink-route's own `w25nl done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25pv_ini",
            "let mut w25pv_frk",
            "let mut w25pv_red",
            "let mut w25pv_wrt",
            "let mut w25pv_efa",
            "let mut w25pv_ovz",
            "let mut w25pv_obs",
            "let mut w25pv_xit",
            "let mut w25pv_esr",
            "let mut w25pv_cnt",
            "let mut w25pv_all",
            "let mut w25pv_rd",
            "let mut w25pv_wr",
            "contains(\"w25pv ini \")",
            "contains(\"w25pv frk \")",
            "contains(\"w25pv red \")",
            "contains(\"w25pv wrt \")",
            "contains(\"w25pv efa \")",
            "contains(\"w25pv ovz \")",
            "contains(\"w25pv obs \")",
            "contains(\"w25pv xit \")",
            "contains(\"w25pv esr \")",
            "contains(\"w25pv cnt \")",
            "contains(\"w25pv all \")",
            "w25pv done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eleven scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25pv_ini += 1",
            "w25pv_frk += 1",
            "w25pv_red += 1",
            "w25pv_wrt += 1",
            "w25pv_efa += 1",
            "w25pv_ovz += 1",
            "w25pv_obs += 1",
            "w25pv_xit += 1",
            "w25pv_esr += 1",
            "w25pv_cnt += 1",
            "w25pv_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "frk", "red", "wrt", "efa", "ovz", "obs", "xit", "esr", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25pv {stage} \") {{"))
                    .count(),
                2,
                "w25pv {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-netlink-route's `w25nl done: ini=` line.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let mine = leg.find("w25pv done: ini=").unwrap();
        assert!(nl < mine, "process-vm census must print after netlink's");
        // The dispatch's bytes-moved ledgers: a decimal field
        // parser fed from the `w25pv cnt ` mark at BOTH arm
        // sites, printed on the done line.
        for needle in [
            "fn w25pv_dec_field",
            "w25pv_rd +=\n                                                w25pv_dec_field(uart.line(n), \"rd=\")",
            "w25pv_rd +=\n                w25pv_dec_field(uart.line(uart.pending()), \"rd=\")",
            "print(\" rd=\");",
            "print(\" wr=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25pv_rd +=", "w25pv_wr +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the cross-process-memory chain the
    /// evidence flows through: pipe pair + fork + the child's
    /// {buf, scratch, word0} report -> process_vm_readv
    /// byte-exact -> process_vm_writev -> -EFAULT bound ->
    /// oversized bound -> child-observed read-back -> wait4
    /// reap -> -ESRCH bound -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_pipe(ctl)",
            "w25_pipe(go)",
            "w25_fork()",
            "pv_child(ctl[1], go[0]);",
            "w25_read(ctl[0], (char *)msg, 24)",
            "w25pv_readv(c, &liov, 1, &riov, 1)",
            "w25pv_writev(c, &liov, 1, &riov, 1)",
            "w25_wait4(c, &st, 0)",
            "w25pv_pat",
            "w25pv_pay",
            "W25PV_LEN",
            "W25PV_OVZ",
            "W25PV_BOGUS",
            "w25pv ini pid=",
            "w25pv frk pid=",
            "w25pv red a=0x",
            "w25pv wrt a=0x",
            "w25pv efa a=0x",
            "w25pv ovz n=",
            "w25pv obs rd=",
            "w25pv xit st=",
            "w25pv esr rc=",
            "w25pv cnt rd=",
            "w25pv all ini=",
            "w25pv fail pipe",
            "w25pv fail frk",
        ] {
            assert!(
                init.contains(needle),
                "w25-process-vm-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: four readv legs (red/efa/ovz/esr)
        // and one writev.
        assert_eq!(
            init.matches("w25pv_readv(c, &liov, 1, &riov, 1)").count(),
            4,
            "expected 4 readv legs (red, efa, ovz, esr)"
        );
        assert_eq!(
            init.matches("w25pv_writev(c, &liov, 1, &riov, 1)").count(),
            1,
            "expected exactly 1 writev leg"
        );
        // Single-writer rule: the child's whole body lives
        // between pv_child and w25_main and must carry no COM1
        // emit path -- it talks to the parent through the pipes
        // alone.
        let cstart = init.find("static void pv_child").unwrap();
        let cend = init.find("void w25_main(void)").unwrap();
        let child = &init[cstart..cend];
        for banned in ["w25_mark", "w25_ln_flush", "w25_ln_str"] {
            assert!(
                !child.contains(banned),
                "pv_child touches the wire: {banned}"
            );
        }
        // The child publishes its own addresses -- the remote
        // iov bases are never fabricated on the parent side.
        for needle in [
            "msg[0] = (unsigned long)w25pv_buf;",
            "msg[1] = (unsigned long)w25pv_scratch;",
            "w25_write(ctl_w, (const char *)msg, 24);",
            "w25_read(go_r, &ch, 1)",
            "w25_write(ctl_w, (const char *)w25pv_scratch, W25PV_LEN);",
            "w25_exit_group(6);",
        ] {
            assert!(init.contains(needle), "child report missing {needle}");
        }
        // The door header carries the two syscall numbers, the
        // iovec shape, the six-arg door, and the errno values
        // the bound legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PV_SYS_process_vm_readv",
            "310",
            "W25PV_SYS_process_vm_writev",
            "311",
            "W25PV_EPERM",
            "W25PV_ESRCH",
            "W25PV_EFAULT",
            "W25PV_EINVAL",
            "struct w25pv_iovec",
            "w25pv_sc6",
            "w25pv_readv",
            "w25pv_writev",
        ] {
            assert!(
                uart.contains(needle),
                "w25-process-vm-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_pipe       22",
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-process-vm-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated cross-process-memory surface --
    /// fork + the child's pipe report + process_vm_readv
    /// byte-exact + process_vm_writev + the -EFAULT / oversized
    /// / -ESRCH honest bounds + the child-observed write +
    /// wait4 reap -- with the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_process_vm_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pv ini pid=",
            "w25pv frk pid=",
            "w25pv red a=0x",
            "w25pv wrt a=0x",
            "w25pv efa a=0x",
            "w25pv ovz n=",
            "w25pv obs rd=",
            "w25pv xit st=",
            "w25pv esr rc=",
            "w25pv cnt rd=",
            "w25pv all ini=",
            "w25pv done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25pv ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // frk: the child pid is live (>1) and the pipe report
        // carried nonzero remote bases; w= is the child's own
        // recomputed pattern word0 the parent cross-verified.
        let frk = log
            .lines()
            .find(|l| l.contains("w25pv frk pid="))
            .unwrap_or("");
        assert!(field(frk, "pid=") > 1, "child pid <= 1");
        assert!(vfield(frk, "a=").starts_with("0x"), "buf addr missing");
        assert_ne!(vfield(frk, "a="), "0x0000000000000000", "buf addr zero");
        assert!(vfield(frk, "s=").starts_with("0x"), "scratch addr missing");
        assert_ne!(vfield(frk, "s="), "0x0000000000000000", "scratch addr zero");
        assert_eq!(
            vfield(frk, "w="),
            "0x4746454443424140",
            "child word0 not the pattern's LE u64"
        );
        assert_eq!(field(frk, " ok="), 1, "frk stage verdict != 1");
        // red: process_vm_readv copied all 64 bytes byte-exact
        // (mm 0) and the read-back word0 echoes the child's
        // published w=.
        let red = log
            .lines()
            .find(|l| l.contains("w25pv red a=0x"))
            .unwrap_or("");
        assert_eq!(field(red, "n="), 64, "red len != 64");
        assert_eq!(sfield(red, "rc="), 64, "readv rc != 64");
        assert_eq!(field(red, "mm="), 0, "red mismatch count != 0");
        assert_eq!(
            vfield(red, "v="),
            vfield(frk, "w="),
            "read-back word0 != child's published word0"
        );
        assert_eq!(field(red, " ok="), 1, "red stage verdict != 1");
        // wrt: process_vm_writev landed all 64 bytes at the
        // child's published scratch.
        let wrt = log
            .lines()
            .find(|l| l.contains("w25pv wrt a=0x"))
            .unwrap_or("");
        assert_eq!(
            vfield(wrt, "a="),
            vfield(frk, "s="),
            "wrt target != scratch"
        );
        assert_eq!(field(wrt, "n="), 64, "wrt len != 64");
        assert_eq!(sfield(wrt, "rc="), 64, "writev rc != 64");
        assert_eq!(field(wrt, " ok="), 1, "wrt stage verdict != 1");
        // efa: the bogus remote address earns -EFAULT verbatim.
        let efa = log
            .lines()
            .find(|l| l.contains("w25pv efa a=0x"))
            .unwrap_or("");
        assert_eq!(
            vfield(efa, "a="),
            "0x0000000000002000",
            "efa not aimed at the bound"
        );
        assert_eq!(sfield(efa, "rc="), -14, "bogus remote != -EFAULT");
        assert_eq!(field(efa, " ok="), 1, "efa stage verdict != 1");
        // ovz: the 1 MiB ask is honestly bounded -- a partial
        // count or an error, never the full ask.
        let ovz = log
            .lines()
            .find(|l| l.contains("w25pv ovz n="))
            .unwrap_or("");
        assert_eq!(field(ovz, "n="), 1048576, "ovz ask != 1 MiB");
        assert!(
            sfield(ovz, "rc=") < 1048576,
            "oversized ask returned the full length"
        );
        assert_eq!(field(ovz, " ok="), 1, "ovz stage verdict != 1");
        // obs: the child's own post-write read-back -- the
        // observed bytes print on the wire and match the
        // payload byte-exact (mm 0, rd 64, observed word0 =
        // the payload's LE u64).
        let obs = log
            .lines()
            .find(|l| l.contains("w25pv obs rd="))
            .unwrap_or("");
        assert_eq!(sfield(obs, "rd="), 64, "child-observed rd != 64");
        assert_eq!(field(obs, "mm="), 0, "obs mismatch count != 0");
        assert_eq!(
            vfield(obs, "v="),
            "0xa7a6a5a4a3a2a1a0",
            "child-observed word0 != payload's LE u64"
        );
        assert_eq!(field(obs, " ok="), 1, "obs stage verdict != 1");
        // xit: wait4 reaped the child, exit status 6 verbatim
        // (st=0x00000600).
        let xit = log
            .lines()
            .find(|l| l.contains("w25pv xit st="))
            .unwrap_or("");
        assert_eq!(vfield(xit, "st="), "00000600", "wait4 status not 0x600");
        assert_eq!(field(xit, "xst="), 6, "exit status != 6");
        assert_eq!(field(xit, " ok="), 1, "xit stage verdict != 1");
        // esr: a fresh readv on the reaped pid earns -ESRCH
        // verbatim.
        let esr = log
            .lines()
            .find(|l| l.contains("w25pv esr rc="))
            .unwrap_or("");
        assert_eq!(sfield(esr, "rc="), -3, "dead pid != -ESRCH");
        assert_eq!(field(esr, " ok="), 1, "esr stage verdict != 1");
        // cnt: the leg ledger -- 64 bytes read across the
        // remote-iovec boundary + 64 written.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25pv cnt rd="))
            .unwrap_or("");
        assert_eq!(field(cnt, "rd="), 64, "cnt rd ledger != 64");
        assert_eq!(field(cnt, "wr="), 64, "cnt wr ledger != 64");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25pv all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "frk=", "red=", "wrt=", "efa=", "ovz=", "obs=", "xit=", "esr=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < frk < red < wrt < efa < ovz < obs < xit < esr
        // < cnt < all < census.
        let ini = log.find("w25pv ini pid=").unwrap();
        let frkp = log.find("w25pv frk pid=").unwrap();
        let redp = log.find("w25pv red a=0x").unwrap();
        let wrtp = log.find("w25pv wrt a=0x").unwrap();
        let efap = log.find("w25pv efa a=0x").unwrap();
        let ovzp = log.find("w25pv ovz n=").unwrap();
        let obsp = log.find("w25pv obs rd=").unwrap();
        let xitp = log.find("w25pv xit st=").unwrap();
        let esrp = log.find("w25pv esr rc=").unwrap();
        let cntp = log.find("w25pv cnt rd=").unwrap();
        let al = log.find("w25pv all ini=").unwrap();
        let cen = log.find("w25pv done: ini=").unwrap();
        assert!(
            ini < frkp
                && frkp < redp
                && redp < wrtp
                && wrtp < efap
                && efap < ovzp
                && ovzp < obsp
                && obsp < xitp
                && xitp < esrp
                && esrp < cntp
                && cntp < al
                && al < cen,
            "process-vm chain wire order wrong"
        );
    }

    /// The `w25pv done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25pv done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "frk=", "red=", "wrt=", "efa=", "ovz=", "obs=", "xit=", "esr=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The rd/wr ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 64 bytes read
        // through process_vm_readv, 64 written through
        // process_vm_writev.
        assert_eq!(field(line, "rd="), 64, "census rd != 64");
        assert_eq!(field(line, "wr="), 64, "census wr != 64");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25pv ini ",
            "w25pv frk ",
            "w25pv red ",
            "w25pv wrt ",
            "w25pv efa ",
            "w25pv ovz ",
            "w25pv obs ",
            "w25pv xit ",
            "w25pv esr ",
            "w25pv cnt ",
            "w25pv all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the eleven
    /// w25pv arms + `w25pv done` print unioned on top of the
    /// netlink union on the merged tip; the lane's provenance
    /// entry records the measure verbatim in the loader's own
    /// chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4062 -> 4076 -- pins the live armed cell; the lane-era literal keeps its clause provenance in the chain */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-process-vm",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1693): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-process-vm",
            "process_vm_readv",
            "process_vm_writev",
            "EFAULT",
            "ESRCH",
            "wait4",
            "single-writer",
            "w25pv all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-process-vm",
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
            tracker.contains("| w25-process-vm |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_process_vm\"",
            "\"| w25-process-vm |\"",
            "pub mod r_w25_process_vm;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-process-vm/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_process_vm.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_process_vm;"));
        assert!(successor_admits("| w25-process-vm |"));
    }
}
