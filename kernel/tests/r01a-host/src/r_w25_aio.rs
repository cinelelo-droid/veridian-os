//! Lane `w25-aio`: host pins for the guest's classic
//! libaio-era Linux AIO door proven end to end as the
//! measured object for the first time -- TRACK-U checked:
//! io_setup (nr 206) / io_destroy (207) / io_getevents (208)
//! / io_submit (209) / io_cancel (210) were never called
//! anywhere in the guest corpus (grep-verified zero hits in
//! tools/linux-guest/src, vmm_smoke/src, kernel/tests/
//! r01a-host/src, docs/tracku/; the w25-io-uring lane
//! measured the OTHER async-io family -- io_uring_setup nr
//! 425 etc. -- which is a disjoint door set) -- inside the
//! guest's own Linux kernel under the carrier. Evidence
//! carried verbatim in
//! `kernel/logs/w25-aio/carrier-release.host-smp1-m768.log`.
//!
//! The lane's persona (one static -nostdlib binary packed as
//! a standalone initramfs -- the w25 family pack shape)
//! drives the chain deterministically over hand-built packed
//! `struct iocb` (64B) / `struct io_event` (32B) and an
//! iocb-POINTER array at the submit door: the identity probe
//! (ini), the two live-ctx mints (stp), the setup/destroy
//! edge doors (edg: nr 0 -> -EINVAL, NULL ctxp -> -EFAULT,
//! 1<<30 -> -EINVAL with the ctxp left zeroed, destroy
//! garbage -> -EINVAL), the single-PREAD roundtrip (sub:
//! submit 1, one event res 26 == pread, data/obj exact,
//! bytes memcmp-equal), the four-iocb batch plus the
//! twelve-iocb over-capacity submit (bat: PREAD/PREADV/
//! PWRITEV/PWRITE res 8/8/8/8, writes read back verbatim,
//! ov 12/og 12), the cancel doors (cnc: pending POLL ->
//! -EINPROGRESS then the event lands res=0; completed ->
//! -EINVAL; never-submitted -> -EINVAL; NULL iocb ->
//! -EFAULT; NULL result -> -EINVAL; garbage ctx -> -EINVAL),
//! the EINVAL arg taxonomy (ein: nr -1, nr 0 -> rc 0,
//! opcode 0xff and IOCB_CMD_NOOP both -EINVAL at the submit
//! door, getevents min>nr / min<0 / nr<0 all -EINVAL), the
//! EFAULT arg taxonomy (efd: unmapped ctxp, unmapped iocb
//! pointer, NULL iocbpp, unmapped events with a staged
//! pending event, unmapped ts), the context mm scope (ect:
//! every door on a garbage ctx -EINVAL; a forked child's
//! io_getevents/io_submit/io_cancel/io_destroy on the
//! parent's ctx all -EINVAL; the parent's ctx survives),
//! the empty/timeout + poll-wake wait contract (etm:
//! (0,0,ts0)/(0,1,ts50)/(1,1,ts0) all return 0; pending
//! POLL reaps 0 then a child's pipe write wakes the (1,1)
//! wait res=POLLIN|POLLRDNORM), the file/fd refusal classes
//! (efa: bad-fd PREAD and O_RDONLY PWRITE refuse -EBADF at
//! the SUBMIT door; unmapped-buf PREAD submits 1, event res
//! -EFAULT; PREAD past EOF res 0; FSYNC/FDSYNC res 0), the
//! destroy chain (dst: live 0, double -EINVAL, every door on
//! the dead ctx -EINVAL, final 0), the call ledger (cnt:
//! su/ds/sb/cn/ge), and the aggregate (all). Every mark
//! emits AFTER its own rc check carrying the rcs verbatim.
//! The leg's new `w25ao done` census counts the fourteen
//! stage markers plus the cnt mark's five ledger fields.
//!
//! Syscall-number note: the brief's nr list permuted the
//! last three; the x86_64 table + strace decode on the host
//! are the authority (io_getevents 208, io_submit 209,
//! io_cancel 210). Every verdict was host-probed on
//! 6.8.0-1061-aws under `sudo unshare -Urn` BEFORE the guest
//! run (kernel/logs/w25-aio/host-probe.log) -- probe wins
//! over sketch.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-aio-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-aio-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-aio-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_AIO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-aio.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-aio/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `su=`/`ge=` are prefix/suffix-collidable inside the
    /// stage names and other fields.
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
    /// signed values like cc=-115 / bf=-9).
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
    /// present at tip: the fourteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25ao done` census
    /// print naming every counter -- printing strictly after
    /// w25-bpf's own `w25bp done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ao_ini",
            "let mut w25ao_stp",
            "let mut w25ao_edg",
            "let mut w25ao_sub",
            "let mut w25ao_bat",
            "let mut w25ao_cnc",
            "let mut w25ao_ein",
            "let mut w25ao_efd",
            "let mut w25ao_ect",
            "let mut w25ao_etm",
            "let mut w25ao_efa",
            "let mut w25ao_dst",
            "let mut w25ao_cnt",
            "let mut w25ao_all",
            "let mut w25ao_su",
            "let mut w25ao_ds",
            "let mut w25ao_sb",
            "let mut w25ao_cn",
            "let mut w25ao_ge",
            "contains(\"w25ao ini \")",
            "contains(\"w25ao stp \")",
            "contains(\"w25ao edg \")",
            "contains(\"w25ao sub \")",
            "contains(\"w25ao bat \")",
            "contains(\"w25ao cnc \")",
            "contains(\"w25ao ein \")",
            "contains(\"w25ao efd \")",
            "contains(\"w25ao ect \")",
            "contains(\"w25ao etm \")",
            "contains(\"w25ao efa \")",
            "contains(\"w25ao dst \")",
            "contains(\"w25ao cnt \")",
            "contains(\"w25ao all \")",
            "w25ao done: ini=",
            "fn w25ao_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fourteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ao_ini += 1",
            "w25ao_stp += 1",
            "w25ao_edg += 1",
            "w25ao_sub += 1",
            "w25ao_bat += 1",
            "w25ao_cnc += 1",
            "w25ao_ein += 1",
            "w25ao_efd += 1",
            "w25ao_ect += 1",
            "w25ao_etm += 1",
            "w25ao_efa += 1",
            "w25ao_dst += 1",
            "w25ao_cnt += 1",
            "w25ao_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The arms are unguarded: the arm closes `) {` on the
        // needle line itself at both sites (a `fail` mark can
        // never alias -- the persona's fail token sits before
        // the stage tag).
        for stage in [
            "ini", "stp", "edg", "sub", "bat", "cnc", "ein", "efd", "ect", "etm", "efa", "dst",
            "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25ao {stage} \") {{"))
                    .count(),
                2,
                "w25ao {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-bpf's
        // `w25bp done: ini=` line -- the prior sibling census
        // on this tree.
        let prior = leg.find("w25bp done: ini=").unwrap();
        let mine = leg.find("w25ao done: ini=").unwrap();
        assert!(prior < mine, "aio census must print after bp's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `su=`/`ds=`/
        // `sb=`/`cn=`/`ge=` would suffix-collide with stage
        // fields on the cnt line itself.
        for needle in [
            "w25ao_dec_field(uart.line(n), \" su=\")",
            "w25ao_dec_field(uart.line(n), \" ds=\")",
            "w25ao_dec_field(uart.line(n), \" sb=\")",
            "w25ao_dec_field(uart.line(n), \" cn=\")",
            "w25ao_dec_field(uart.line(n), \" ge=\")",
            "w25ao_dec_field(uart.line(uart.pending()), \" su=\")",
            "w25ao_dec_field(uart.line(uart.pending()), \" ds=\")",
            "w25ao_dec_field(uart.line(uart.pending()), \" sb=\")",
            "w25ao_dec_field(uart.line(uart.pending()), \" cn=\")",
            "w25ao_dec_field(uart.line(uart.pending()), \" ge=\")",
            "print(\" su=\");",
            "print(\" ds=\");",
            "print(\" sb=\");",
            "print(\" cn=\");",
            "print(\" ge=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25ao_su +=",
            "w25ao_ds +=",
            "w25ao_sb +=",
            "w25ao_cn +=",
            "w25ao_ge +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the AIO chain the evidence flows
    /// through: the identity probe, the ctx mints, the edge
    /// doors, the PREAD roundtrip, the batch + over-capacity
    /// submits, the cancel doors, the EINVAL/EFAULT taxonomy,
    /// the forked-child scope, the timing contract, the
    /// file/fd refusal classes, the destroy chain, the call
    /// ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25ao ini pid=",
            "w25ao stp s=",
            "w25ao edg z=",
            "w25ao sub s=",
            "w25ao bat s=",
            "w25ao cnc ps=",
            "w25ao ein ng=",
            "w25ao efd se=",
            "w25ao ect sb=",
            "w25ao etm e0=",
            "w25ao efa bf=",
            "w25ao dst d1=",
            "w25ao cnt su=",
            "w25ao all ini=",
            "w25ao bnd rc=",
            "w25ao fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(init.contains(needle), "w25-aio-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: each parent call site accounts
        // itself into the persona's cnt ledger -- 6 io_setup,
        // 5 io_destroy, 20 io_submit, 8 io_cancel, 23
        // io_getevents sites (the forked children's probe ops
        // are deliberately uncounted: the ledger is the
        // parent's own door calls).
        for (counter, want) in [
            ("n_su++", 6usize),
            ("n_ds++", 5usize),
            ("n_sb++", 20usize),
            ("n_cn++", 8usize),
            ("n_ge++", 23usize),
        ] {
            assert_eq!(
                init.matches(counter).count(),
                want,
                "expected {want} {counter} call sites"
            );
        }
        // The lane-local door header carries the syscall
        // numbers (the kernel table: getevents 208, submit
        // 209, cancel 210 -- NOT the permuted order), the
        // errno magnitudes, the packed iocb/io_event layouts,
        // the opcodes, the iovec.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25AO_SYS_io_setup    206",
            "W25AO_SYS_io_destroy  207",
            "W25AO_SYS_io_getevents 208",
            "W25AO_SYS_io_submit   209",
            "W25AO_SYS_io_cancel   210",
            "W25AO_CMD_PREAD   0",
            "W25AO_CMD_PWRITE  1",
            "W25AO_CMD_FSYNC   2",
            "W25AO_CMD_FDSYNC  3",
            "W25AO_CMD_POLL    5",
            "W25AO_CMD_NOOP    6",
            "W25AO_CMD_PREADV  7",
            "W25AO_CMD_PWRITEV 8",
            "W25AO_EBADF        9",
            "W25AO_EFAULT      14",
            "W25AO_EINVAL      22",
            "W25AO_ENOSYS      38",
            "W25AO_EINPROGRESS 115",
            "struct w25ao_iocb {",
            "struct w25ao_io_event {",
            "struct w25ao_iovec {",
            "w25ao_io_setup",
            "w25ao_io_destroy",
            "w25ao_io_submit",
            "w25ao_io_cancel",
            "w25ao_io_getevents",
            "w25ao_pread64",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-aio-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_pipe       22",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-aio-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-aio-uart.h",
            "aoprobe",
            "aow",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated libaio-era AIO surface -- the
    /// ctx mints, the edge doors, the PREAD roundtrip with
    /// data/obj/bytes evidence, the batch + over-capacity
    /// submits, the -EINPROGRESS cancel + res=0 event, the
    /// EINVAL/EFAULT taxonomies, the forked-child -EINVAL
    /// scope, the timeout + poll-wake contract, the -EBADF /
    /// -EFAULT / EOF / fsync file classes, the destroy
    /// chain, the call ledger, the aggregate, the census,
    /// and the wire order asserted.
    #[test]
    fn carrier_log_aio_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ao ini pid=",
            "w25ao stp s=",
            "w25ao edg z=",
            "w25ao sub s=",
            "w25ao bat s=",
            "w25ao cnc ps=",
            "w25ao ein ng=",
            "w25ao efd se=",
            "w25ao ect sb=",
            "w25ao etm e0=",
            "w25ao efa bf=",
            "w25ao dst d1=",
            "w25ao cnt su=",
            "w25ao all ini=",
            "w25ao done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25ao ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // stp: two live distinct nonzero ctxs minted.
        let stp = log
            .lines()
            .find(|l| l.contains("w25ao stp s="))
            .unwrap_or("");
        assert_eq!(sfield(stp, "s="), 0, "stp setup1 != 0");
        assert_eq!(sfield(stp, " s2="), 0, "stp setup2 != 0");
        assert_eq!(field(stp, " c1="), 1, "stp ctx1 not live");
        assert_eq!(field(stp, " c2="), 1, "stp ctx2 not live");
        assert_eq!(field(stp, " neq="), 1, "stp ctxs not distinct");
        assert_eq!(field(stp, " ok="), 1, "stp stage verdict != 1");
        // edg: setup nr 0 / NULL ctxp / 1<<30 -> -EINVAL /
        // -EFAULT / -EINVAL, refused setups leave ctxp zeroed;
        // destroy garbage -> -EINVAL.
        let edg = log
            .lines()
            .find(|l| l.contains("w25ao edg z="))
            .unwrap_or("");
        assert_eq!(sfield(edg, "z="), -22, "edg nr0 != -EINVAL");
        assert_eq!(sfield(edg, " nl="), -14, "edg NULL ctxp != -EFAULT");
        assert_eq!(sfield(edg, " hg="), -22, "edg huge != -EINVAL");
        assert_eq!(field(edg, " hk="), 1, "edg huge wrote ctxp");
        assert_eq!(field(edg, " dk="), 1, "edg nr0 wrote ctxp");
        assert_eq!(sfield(edg, " bd="), -22, "edg destroy != -EINVAL");
        assert_eq!(field(edg, " ok="), 1, "edg stage verdict != 1");
        // sub: the PREAD roundtrip -- submit 1, one event
        // res 26, data byte-exact, obj == &iocb, the bytes
        // memcmp-equal to an independent pread.
        let sub = log
            .lines()
            .find(|l| l.contains("w25ao sub s="))
            .unwrap_or("");
        assert_eq!(sfield(sub, "s="), 1, "sub submit != 1");
        assert_eq!(sfield(sub, " ge="), 1, "sub getevents != 1");
        assert_eq!(sfield(sub, " res="), 26, "sub res != 26");
        assert_eq!(sfield(sub, " pr="), 26, "sub pread != 26");
        assert_eq!(field(sub, " ud="), 1, "sub data not exact");
        assert_eq!(field(sub, " ob="), 1, "sub obj != iocb");
        assert_eq!(field(sub, " ver="), 1, "sub bytes differ");
        assert_eq!(field(sub, " ok="), 1, "sub stage verdict != 1");
        // bat: the 4-iocb batch -> rc 4, res 8/8/8/8, writes
        // land byte-exact; the 12-iocb over-capacity submit ->
        // rc 12, all reaped.
        let bat = log
            .lines()
            .find(|l| l.contains("w25ao bat s="))
            .unwrap_or("");
        assert_eq!(sfield(bat, "s="), 4, "bat submit != 4");
        assert_eq!(sfield(bat, " ge="), 4, "bat getevents != 4");
        assert_eq!(sfield(bat, " r0="), 8, "bat PREAD res != 8");
        assert_eq!(sfield(bat, " r1="), 8, "bat PREADV res != 8");
        assert_eq!(sfield(bat, " r2="), 8, "bat PWRITEV res != 8");
        assert_eq!(sfield(bat, " r3="), 8, "bat PWRITE res != 8");
        assert_eq!(field(bat, " pw="), 1, "bat writes not verified");
        assert_eq!(sfield(bat, " ov="), 12, "bat over-submit != 12");
        assert_eq!(sfield(bat, " og="), 12, "bat over-reap != 12");
        assert_eq!(field(bat, " ok="), 1, "bat stage verdict != 1");
        // cnc: pending POLL cancel -> -EINPROGRESS, the event
        // lands res=0; completed -> -EINVAL; never-submitted
        // -> -EINVAL; NULL iocb -> -EFAULT; NULL result ->
        // -EINVAL; garbage ctx -> -EINVAL.
        let cnc = log
            .lines()
            .find(|l| l.contains("w25ao cnc ps="))
            .unwrap_or("");
        assert_eq!(sfield(cnc, "ps="), 1, "cnc poll submit != 1");
        assert_eq!(sfield(cnc, " cc="), -115, "cnc cancel != -EINPROGRESS");
        assert_eq!(sfield(cnc, " ge="), 1, "cnc post-event reap != 1");
        assert_eq!(sfield(cnc, " res="), 0, "cnc cancelled res != 0");
        assert_eq!(field(cnc, " ud="), 1, "cnc event data mismatch");
        assert_eq!(sfield(cnc, " dn="), -22, "cnc completed != -EINVAL");
        assert_eq!(sfield(cnc, " nv="), -22, "cnc never-submitted != -EINVAL");
        assert_eq!(sfield(cnc, " nl="), -14, "cnc NULL iocb != -EFAULT");
        assert_eq!(sfield(cnc, " nr="), -22, "cnc NULL result != -EINVAL");
        assert_eq!(sfield(cnc, " bc="), -22, "cnc bad ctx != -EINVAL");
        assert_eq!(field(cnc, " ok="), 1, "cnc stage verdict != 1");
        // ein: the EINVAL arg doors -- submit nr -1; nr 0 ->
        // rc 0; opcode 0xff and IOCB_CMD_NOOP both -EINVAL at
        // submit; getevents min>nr / min<0 / nr<0 -EINVAL.
        let ein = log
            .lines()
            .find(|l| l.contains("w25ao ein ng="))
            .unwrap_or("");
        assert_eq!(sfield(ein, "ng="), -22, "ein nr -1 != -EINVAL");
        assert_eq!(sfield(ein, " z="), 0, "ein nr 0 != rc 0");
        assert_eq!(sfield(ein, " op="), -22, "ein opcode ff != -EINVAL");
        assert_eq!(sfield(ein, " np="), -22, "ein NOOP != -EINVAL");
        assert_eq!(sfield(ein, " mn="), -22, "ein min>nr != -EINVAL");
        assert_eq!(sfield(ein, " mi="), -22, "ein min<0 != -EINVAL");
        assert_eq!(sfield(ein, " nr="), -22, "ein nr<0 != -EINVAL");
        assert_eq!(field(ein, " ok="), 1, "ein stage verdict != 1");
        // efd: the EFAULT arg doors -- unmapped ctxp, unmapped
        // iocb, NULL iocbpp, unmapped events (staged pending),
        // unmapped ts; the staged event then drains clean.
        let efd = log
            .lines()
            .find(|l| l.contains("w25ao efd se="))
            .unwrap_or("");
        assert_eq!(sfield(efd, "se="), -14, "efd unmapped ctxp != -EFAULT");
        assert_eq!(sfield(efd, " ui="), -14, "efd unmapped iocb != -EFAULT");
        assert_eq!(sfield(efd, " ub="), -14, "efd NULL iocbpp != -EFAULT");
        assert_eq!(sfield(efd, " ue="), -14, "efd unmapped ev != -EFAULT");
        assert_eq!(sfield(efd, " ut="), -14, "efd unmapped ts != -EFAULT");
        assert_eq!(sfield(efd, " dr="), 1, "efd staged drain != 1");
        assert_eq!(field(efd, " ok="), 1, "efd stage verdict != 1");
        // ect: every door on a garbage ctx -> -EINVAL; the
        // forked child's four ops on the parent's ctx all
        // -EINVAL (exit 0x44); the parent's ctx survives.
        let ect = log
            .lines()
            .find(|l| l.contains("w25ao ect sb="))
            .unwrap_or("");
        assert_eq!(sfield(ect, "sb="), -22, "ect submit != -EINVAL");
        assert_eq!(sfield(ect, " gb="), -22, "ect getevents != -EINVAL");
        assert_eq!(sfield(ect, " cb="), -22, "ect cancel != -EINVAL");
        assert_eq!(sfield(ect, " db="), -22, "ect destroy != -EINVAL");
        assert_eq!(field(ect, " xit="), 0x44, "ect child exit != 0x44");
        assert_eq!(field(ect, " pv="), 1, "ect parent ctx dead");
        assert_eq!(field(ect, " ok="), 1, "ect stage verdict != 1");
        // etm: empty-ring waits all return 0; the pending POLL
        // reaps 0; a child's pipe write wakes the (1,1) wait
        // -> rc 1, res = POLLIN|POLLRDNORM.
        let etm = log
            .lines()
            .find(|l| l.contains("w25ao etm e0="))
            .unwrap_or("");
        assert_eq!(sfield(etm, "e0="), 0, "etm (0,0,ts0) != 0");
        assert_eq!(sfield(etm, " e1="), 0, "etm (0,1,ts50) != 0");
        assert_eq!(sfield(etm, " e2="), 0, "etm (1,1,ts0) != 0");
        assert_eq!(sfield(etm, " ps="), 1, "etm poll submit != 1");
        assert_eq!(sfield(etm, " p0="), 0, "etm pending reap != 0");
        assert_eq!(sfield(etm, " pg="), 1, "etm woken reap != 1");
        assert_eq!(
            sfield(etm, " res="),
            65,
            "etm poll res != POLLIN|POLLRDNORM"
        );
        assert_eq!(field(etm, " ud="), 1, "etm event data mismatch");
        assert_eq!(field(etm, " ok="), 1, "etm stage verdict != 1");
        // efa: file/fd classes -- bad-fd PREAD and O_RDONLY
        // PWRITE refuse -EBADF at the SUBMIT door (no event
        // posted, bg=0); unmapped-buf PREAD submits 1, event
        // res -EFAULT; PREAD past EOF res 0; FSYNC/FDSYNC 0.
        let efa = log
            .lines()
            .find(|l| l.contains("w25ao efa bf="))
            .unwrap_or("");
        assert_eq!(sfield(efa, "bf="), -9, "efa bad-fd != -EBADF");
        assert_eq!(sfield(efa, " bg="), 0, "efa bad-fd posted an event");
        assert_eq!(sfield(efa, " bb="), -14, "efa bad-buf event != -EFAULT");
        assert_eq!(sfield(efa, " eo="), 0, "efa past-EOF event != 0");
        assert_eq!(sfield(efa, " wr="), -9, "efa rdonly write != -EBADF");
        assert_eq!(sfield(efa, " fs="), 0, "efa fsync event != 0");
        assert_eq!(sfield(efa, " fd="), 0, "efa fdsync event != 0");
        assert_eq!(field(efa, " ok="), 1, "efa stage verdict != 1");
        // dst: live destroy 0, double -EINVAL, every door on
        // the dead ctx -EINVAL, final main destroy 0.
        let dst = log
            .lines()
            .find(|l| l.contains("w25ao dst d1="))
            .unwrap_or("");
        assert_eq!(sfield(dst, "d1="), 0, "dst first destroy != 0");
        assert_eq!(sfield(dst, " d2="), -22, "dst double != -EINVAL");
        assert_eq!(sfield(dst, " os="), -22, "dst dead submit != -EINVAL");
        assert_eq!(sfield(dst, " og="), -22, "dst dead getevents != -EINVAL");
        assert_eq!(sfield(dst, " oc="), -22, "dst dead cancel != -EINVAL");
        assert_eq!(sfield(dst, " fn="), 0, "dst final destroy != 0");
        assert_eq!(field(dst, " ok="), 1, "dst stage verdict != 1");
        // cnt: the leg ledger -- the verbatim per-door call
        // counts the persona placed.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25ao cnt su="))
            .unwrap_or("");
        assert_eq!(field(cnt, "su="), 6, "cnt su ledger != 6");
        assert_eq!(field(cnt, " ds="), 5, "cnt ds ledger != 5");
        assert_eq!(field(cnt, " sb="), 20, "cnt sb ledger != 20");
        assert_eq!(field(cnt, " cn="), 8, "cnt cn ledger != 8");
        assert_eq!(field(cnt, " ge="), 23, "cnt ge ledger != 23");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25ao all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "stp=", "edg=", "sub=", "bat=", "cnc=", "ein=", "efd=", "ect=", "etm=", "efa=",
            "dst=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < stp < edg < sub < bat < cnc < ein < efd < ect
        // < etm < efa < dst < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25ao ini pid=",
            "w25ao stp s=",
            "w25ao edg z=",
            "w25ao sub s=",
            "w25ao bat s=",
            "w25ao cnc ps=",
            "w25ao ein ng=",
            "w25ao efd se=",
            "w25ao ect sb=",
            "w25ao etm e0=",
            "w25ao efa bf=",
            "w25ao dst d1=",
            "w25ao cnt su=",
            "w25ao all ini=",
            "w25ao done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25ao done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ao done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "stp=", "edg=", "sub=", "bat=", "cnc=", "ein=", "efd=", "ect=", "etm=", "efa=",
            "dst=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 6 io_setup, 5 io_destroy,
        // 20 io_submit, 8 io_cancel, 23 io_getevents. The
        // needles ride a leading space -- bare `su=`/`ds=`/
        // `sb=`/`cn=`/`ge=` would suffix-collide on this line.
        assert_eq!(field(line, " su="), 6, "census su != 6");
        assert_eq!(field(line, " ds="), 5, "census ds != 5");
        assert_eq!(field(line, " sb="), 20, "census sb != 20");
        assert_eq!(field(line, " cn="), 8, "census cn != 8");
        assert_eq!(field(line, " ge="), 23, "census ge != 23");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25ao ini ",
            "w25ao stp ",
            "w25ao edg ",
            "w25ao sub ",
            "w25ao bat ",
            "w25ao cnc ",
            "w25ao ein ",
            "w25ao efd ",
            "w25ao ect ",
            "w25ao etm ",
            "w25ao efa ",
            "w25ao dst ",
            "w25ao cnt ",
            "w25ao all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms
    /// were due: re-measured on the FEATURED union ELF
    /// (agent.ld-linked, readelf per-segment ceil page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on).
    /// The armed literal binds the re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "base: 3840",
            "Re-aim (w25-aio",
            "186 PT_LOAD pages (158+17+11) = demand 203",
            "9d9fa470",
            "3840..4096 HELD",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1653): limit: 4091->limit: 4096, 3888..4091 HELD->3840..4096 HELD -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("w25ao census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-aio",
            "io_setup",
            "io_submit",
            "io_cancel",
            "io_getevents",
            "EINPROGRESS",
            "EINVAL",
            "EFAULT",
            "EBADF",
            "w25ao all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-aio", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-aio |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_aio\"", "\"| w25-aio |\"", "pub mod r_w25_aio;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-aio/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_aio.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_aio;"));
        assert!(successor_admits("| w25-aio |"));
    }
}
