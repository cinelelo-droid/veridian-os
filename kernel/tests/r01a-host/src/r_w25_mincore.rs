//! Lane `w25-mincore`: host pins for the guest's mincore(2)
//! residency-query door proven end to end as the measured
//! object for the first time -- TRACK-U checked: mincore
//! appeared nowhere in the guest corpus (nr 27 was never
//! called by any persona) -- inside the guest's own Linux
//! kernel under the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-mincore/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probe first (ini), then the anonymous
//! private map's untouched bitmap (unm: all zeros), the
//! touch-and-requery resident-count delta (tch: pages
//! 0,2,4,6 -> bits latch), the full-touch requery (ful),
//! the MAP_SHARED sparse-tmpfs fixture -- fresh map shows
//! only written pages resident (fsh), the two read doors on
//! a hole SPLIT on the real kernel (frd: the IO read()
//! leaves the hole absent while the shared-map read-fault
//! INSTANTIATES the folio -- bitmap gains bit 3), the
//! write-fault dirty resident (fwr), the partial munmap
//! (mun), the -ENOMEM straddle requery (enm, with the
//! surviving half still readable), the refusal doors (ual
//! unaligned -EINVAL, nmp never-mapped and wrapping-len
//! -ENOMEM, zl0 len-0 -> 0 on this kernel, bvc vec in a
//! PROT_READ map -> -EFAULT), the teardown (cls), the cnt
//! ledger (mc/mp/mu call counts), and the all aggregate.
//! Every mark emits AFTER its own rc check carrying the rc
//! verbatim. The leg's new `w25mc done` census counts the
//! sixteen stage markers plus the cnt mark's per-call
//! ledger fields.
//!
//! Real-kernel correction recorded verbatim against the
//! docs: on 6.8 a shared-map read-fault on a tmpfs hole
//! instantiates the folio (the first host probe's
//! "read-fault does not instantiate" claim was dead-code
//! eliminated -- the volatile load in the strace'd run
//! proved [1,1,0,1]); an IO read() of the same hole does
//! NOT instantiate it. And len == 0 is a 0, not -EINVAL.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-mincore-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mincore-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mincore-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MINCORE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mincore.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mincore/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `mc=`/`mp=`/`mu=` are prefix/suffix-collidable inside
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
    /// signed values like rc=-12 / rc=-22).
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
    /// present at tip: the sixteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25mc done` census
    /// print naming every counter -- printing strictly after
    /// w25-membarrier's own `w25mb done:` census (source
    /// order; w25rq does not exist on this tree).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mc_ini",
            "let mut w25mc_unm",
            "let mut w25mc_tch",
            "let mut w25mc_ful",
            "let mut w25mc_fsh",
            "let mut w25mc_frd",
            "let mut w25mc_fwr",
            "let mut w25mc_mun",
            "let mut w25mc_enm",
            "let mut w25mc_ual",
            "let mut w25mc_nmp",
            "let mut w25mc_zl0",
            "let mut w25mc_bvc",
            "let mut w25mc_cls",
            "let mut w25mc_cnt",
            "let mut w25mc_all",
            "let mut w25mc_mc",
            "let mut w25mc_mp",
            "let mut w25mc_mu",
            "contains(\"w25mc ini \")",
            "contains(\"w25mc unm \")",
            "contains(\"w25mc tch \")",
            "contains(\"w25mc ful \")",
            "contains(\"w25mc fsh \")",
            "contains(\"w25mc frd \")",
            "contains(\"w25mc fwr \")",
            "contains(\"w25mc mun \")",
            "contains(\"w25mc enm \")",
            "contains(\"w25mc ual \")",
            "contains(\"w25mc nmp \")",
            "contains(\"w25mc zl0 \")",
            "contains(\"w25mc bvc \")",
            "contains(\"w25mc cls \")",
            "contains(\"w25mc cnt \")",
            "contains(\"w25mc all \")",
            "w25mc done: ini=",
            "fn w25mc_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25mc_ini += 1",
            "w25mc_unm += 1",
            "w25mc_tch += 1",
            "w25mc_ful += 1",
            "w25mc_fsh += 1",
            "w25mc_frd += 1",
            "w25mc_fwr += 1",
            "w25mc_mun += 1",
            "w25mc_enm += 1",
            "w25mc_ual += 1",
            "w25mc_nmp += 1",
            "w25mc_zl0 += 1",
            "w25mc_bvc += 1",
            "w25mc_cls += 1",
            "w25mc_cnt += 1",
            "w25mc_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "unm", "tch", "ful", "fsh", "frd", "fwr", "mun", "enm", "ual", "nmp", "zl0",
            "bvc", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25mc {stage} \") {{"))
                    .count(),
                2,
                "w25mc {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-membarrier's `w25mb done: ini=` line -- the prior
        // sibling census (w25rq does not exist on this tree).
        let prior = leg.find("w25mb done: ini=").unwrap();
        let mine = leg.find("w25mc done: ini=").unwrap();
        assert!(prior < mine, "mincore census must print after mb's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `mc=`/`mp=`/
        // `mu=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25mc_dec_field(uart.line(n), \" mc=\")",
            "w25mc_dec_field(uart.line(n), \" mp=\")",
            "w25mc_dec_field(uart.line(n), \" mu=\")",
            "w25mc_dec_field(uart.line(uart.pending()), \" mc=\")",
            "w25mc_dec_field(uart.line(uart.pending()), \" mp=\")",
            "w25mc_dec_field(uart.line(uart.pending()), \" mu=\")",
            "print(\" mc=\");",
            "print(\" mp=\");",
            "print(\" mu=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25mc_mc +=", "w25mc_mp +=", "w25mc_mu +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the mincore(2) chain the evidence
    /// flows through: the identity probe, the anon-private
    /// untouched bitmap, the touch/requery delta, the
    /// full-touch requery, the MAP_SHARED sparse-tmpfs
    /// fixture, the split read doors, the write-fault dirty
    /// resident, the partial munmap, the -ENOMEM straddle,
    /// the refusal doors, the teardown, the ledger, the
    /// aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mc ini pid=",
            "w25mc unm rc=",
            "w25mc tch rc=",
            "w25mc ful rc=",
            "w25mc fsh w=",
            "w25mc frd rd=",
            "w25mc fwr rc=",
            "w25mc mun rc=",
            "w25mc enm rc=",
            "w25mc ual rc=",
            "w25mc nmp rc=",
            "w25mc zl0 rc=",
            "w25mc bvc rc=",
            "w25mc cls u=",
            "w25mc cnt mc=",
            "w25mc all ini=",
            "w25mc fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(init.contains(needle), "w25-mincore-init.c missing {needle}");
        }
        // The measured door fires the real syscall the
        // evidence claims: thirteen fixed w25mc_mc call sites
        // (unm/tch/ful/fsh/frd/fwr = 6, enm straddle + enm
        // surviving requery = 8, ual = 9, nmp hole + nmp
        // wrapping len = 11, zl0 = 12, bvc = 13), each
        // accounting itself into the persona's cnt ledger.
        assert_eq!(
            init.matches("w25mc_mc(").count(),
            13,
            "expected 13 w25mc_mc door call sites"
        );
        // The lane-local door header carries the syscall
        // numbers, the errno magnitudes, the fixture's open
        // flags, the signed printer, and the vec packers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MC_SYS_mincore   27",
            "W25MC_SYS_ftruncate 77",
            "W25MC_SYS_unlink    87",
            "W25MC_ENOMEM 12",
            "W25MC_EFAULT 14",
            "W25MC_EINVAL 22",
            "w25mc_mc",
            "w25mc_i64",
            "w25-pt-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-mincore-uart.h missing {needle}");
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
        // The map layer every stage stands on.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_PROT_READ  1",
            "W25_PROT_WRITE 2",
            "W25_MAP_SHARED    0x01",
            "W25_MAP_PRIVATE   0x02",
            "W25_MAP_ANONYMOUS 0x20",
            "w25_mmap",
            "w25_munmap",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-mincore-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-mincore-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated mincore(2) surface -- the
    /// identity probe, the untouched/resident bitmaps, the
    /// MAP_SHARED sparse-file residency splits (the
    /// real-kernel correction: a shared-map read-fault on a
    /// tmpfs hole instantiates it while the IO read() does
    /// not), the refusal taxonomy, the teardown, the call
    /// ledger, the aggregate, the census, and the wire order
    /// asserted.
    #[test]
    fn carrier_log_mincore_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mc ini pid=",
            "w25mc unm rc=",
            "w25mc tch rc=",
            "w25mc ful rc=",
            "w25mc fsh w=",
            "w25mc frd rd=",
            "w25mc fwr rc=",
            "w25mc mun rc=",
            "w25mc enm rc=",
            "w25mc ual rc=",
            "w25mc nmp rc=",
            "w25mc zl0 rc=",
            "w25mc bvc rc=",
            "w25mc cls u=",
            "w25mc cnt mc=",
            "w25mc all ini=",
            "w25mc done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25mc ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // unm: the untouched private anon map reads all zeros.
        let unm = log
            .lines()
            .find(|l| l.contains("w25mc unm rc="))
            .unwrap_or("");
        assert_eq!(sfield(unm, "rc="), 0, "unm door != 0");
        assert!(unm.contains("v=00000000"), "unm bitmap nonzero");
        assert_eq!(field(unm, "rs="), 0, "unm resident count != 0");
        assert_eq!(field(unm, " ok="), 1, "unm stage verdict != 1");
        // tch: touching pages 0,2,4,6 latches exactly those
        // bits (0x55) -- the kernel does no neighbour
        // prefaulting into the vec.
        let tch = log
            .lines()
            .find(|l| l.contains("w25mc tch rc="))
            .unwrap_or("");
        assert_eq!(sfield(tch, "rc="), 0, "tch door != 0");
        assert!(tch.contains("v=00000055"), "tch bitmap != 0x55");
        assert_eq!(field(tch, "rs="), 4, "tch resident count != 4");
        assert_eq!(field(tch, " ok="), 1, "tch stage verdict != 1");
        // ful: all eight pages touched -> 0xff.
        let ful = log
            .lines()
            .find(|l| l.contains("w25mc ful rc="))
            .unwrap_or("");
        assert_eq!(sfield(ful, "rc="), 0, "ful door != 0");
        assert!(ful.contains("v=000000ff"), "ful bitmap != 0xff");
        assert_eq!(field(ful, "rs="), 8, "ful resident count != 8");
        assert_eq!(field(ful, " ok="), 1, "ful stage verdict != 1");
        // fsh: the fresh MAP_SHARED fixture (two 4096 writes,
        // ftruncate 32768, sparse holes) -- only the written
        // pages 0,1 are resident -> 0x03.
        let fsh = log
            .lines()
            .find(|l| l.contains("w25mc fsh w="))
            .unwrap_or("");
        assert_eq!(field(fsh, "w="), 8192, "fsh writes != 8192");
        assert_eq!(sfield(fsh, "tr="), 0, "fsh ftruncate != 0");
        assert_eq!(sfield(fsh, "rc="), 0, "fsh door != 0");
        assert!(fsh.contains("v=00000003"), "fsh bitmap != 0x03");
        assert_eq!(field(fsh, "rs="), 2, "fsh resident count != 2");
        assert_eq!(field(fsh, " ok="), 1, "fsh stage verdict != 1");
        // frd: THE SPLIT -- the IO read() of hole page 2
        // (rd=4096 zeros) leaves it absent while the
        // shared-map read-fault on hole page 3 (rb=0)
        // instantiates the folio -> bits 0,1,3 = 0x0b.
        let frd = log
            .lines()
            .find(|l| l.contains("w25mc frd rd="))
            .unwrap_or("");
        assert_eq!(sfield(frd, "rd="), 4096, "frd io-read != 4096");
        assert_eq!(sfield(frd, "rb="), 0, "frd fault byte != 0");
        assert_eq!(sfield(frd, "rc="), 0, "frd door != 0");
        assert!(frd.contains("v=0000000b"), "frd bitmap != 0x0b");
        assert_eq!(field(frd, "rs="), 3, "frd resident count != 3");
        assert_eq!(field(frd, " ok="), 1, "frd stage verdict != 1");
        // fwr: write faults on pages 2,3 dirty-instantiate
        // both -> bits 0..3 = 0x0f.
        let fwr = log
            .lines()
            .find(|l| l.contains("w25mc fwr rc="))
            .unwrap_or("");
        assert_eq!(sfield(fwr, "rc="), 0, "fwr door != 0");
        assert!(fwr.contains("v=0000000f"), "fwr bitmap != 0x0f");
        assert_eq!(field(fwr, "rs="), 4, "fwr resident count != 4");
        assert_eq!(field(fwr, " ok="), 1, "fwr stage verdict != 1");
        // mun: the tail half munmaps clean.
        let mun = log
            .lines()
            .find(|l| l.contains("w25mc mun rc="))
            .unwrap_or("");
        assert_eq!(sfield(mun, "rc="), 0, "mun door != 0");
        assert_eq!(field(mun, " ok="), 1, "mun stage verdict != 1");
        // enm: a range straddling the munmap edge -> -ENOMEM,
        // while the surviving first half still queries clean
        // (rv=0, sv=0x0f, srs=4).
        let enm = log
            .lines()
            .find(|l| l.contains("w25mc enm rc="))
            .unwrap_or("");
        assert_eq!(sfield(enm, "rc="), -12, "enm straddle != -ENOMEM");
        assert_eq!(sfield(enm, "rv="), 0, "enm surviving requery != 0");
        assert!(enm.contains("sv=0000000f"), "enm surviving bitmap != 0x0f");
        assert_eq!(field(enm, "srs="), 4, "enm surviving count != 4");
        assert_eq!(field(enm, " ok="), 1, "enm stage verdict != 1");
        // ual: unaligned addr -> -EINVAL.
        let ual = log
            .lines()
            .find(|l| l.contains("w25mc ual rc="))
            .unwrap_or("");
        assert_eq!(sfield(ual, "rc="), -22, "ual door != -EINVAL");
        assert_eq!(field(ual, " ok="), 1, "ual stage verdict != 1");
        // nmp: a never-mapped hole -> -ENOMEM, and a len that
        // wraps start+len -> -ENOMEM (the hg field).
        let nmp = log
            .lines()
            .find(|l| l.contains("w25mc nmp rc="))
            .unwrap_or("");
        assert_eq!(sfield(nmp, "rc="), -12, "nmp hole != -ENOMEM");
        assert_eq!(sfield(nmp, "hg="), -12, "nmp wrap != -ENOMEM");
        assert_eq!(field(nmp, " ok="), 1, "nmp stage verdict != 1");
        // zl0: len == 0 -> 0 on this kernel (not -EINVAL).
        let zl0 = log
            .lines()
            .find(|l| l.contains("w25mc zl0 rc="))
            .unwrap_or("");
        assert_eq!(sfield(zl0, "rc="), 0, "zl0 door != 0");
        assert_eq!(field(zl0, " ok="), 1, "zl0 stage verdict != 1");
        // bvc: a vec landing in a PROT_READ map -> -EFAULT.
        let bvc = log
            .lines()
            .find(|l| l.contains("w25mc bvc rc="))
            .unwrap_or("");
        assert_eq!(sfield(bvc, "rc="), -14, "bvc door != -EFAULT");
        assert_eq!(field(bvc, " ok="), 1, "bvc stage verdict != 1");
        // cls: teardown -- the two munmaps + close + unlink +
        // the readonly-vec munmap = 5 done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25mc cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 5, "teardown ops != 5");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 13 mincore calls, 4 mmaps,
        // 5 munmaps.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mc cnt mc="))
            .unwrap_or("");
        assert_eq!(field(cnt, "mc="), 13, "cnt mc ledger != 13");
        assert_eq!(field(cnt, "mp="), 4, "cnt mp ledger != 4");
        assert_eq!(field(cnt, "mu="), 5, "cnt mu ledger != 5");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25mc all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "unm=", "tch=", "ful=", "fsh=", "frd=", "fwr=", "mun=", "enm=", "ual=", "nmp=",
            "zl0=", "bvc=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < unm < tch < ful < fsh < frd < fwr < mun < enm
        // < ual < nmp < zl0 < bvc < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25mc ini pid=",
            "w25mc unm rc=",
            "w25mc tch rc=",
            "w25mc ful rc=",
            "w25mc fsh w=",
            "w25mc frd rd=",
            "w25mc fwr rc=",
            "w25mc mun rc=",
            "w25mc enm rc=",
            "w25mc ual rc=",
            "w25mc nmp rc=",
            "w25mc zl0 rc=",
            "w25mc bvc rc=",
            "w25mc cls u=",
            "w25mc cnt mc=",
            "w25mc all ini=",
            "w25mc done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25mc done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mc done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "unm=", "tch=", "ful=", "fsh=", "frd=", "fwr=", "mun=", "enm=", "ual=", "nmp=",
            "zl0=", "bvc=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 13 mincore calls, 4 mmaps,
        // 5 munmaps. The needles ride a leading space -- bare
        // `mc=`/`mp=`/`mu=` would suffix-collide on this line.
        assert_eq!(field(line, " mc="), 13, "census mc != 13");
        assert_eq!(field(line, " mp="), 4, "census mp != 4");
        assert_eq!(field(line, " mu="), 5, "census mu != 5");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25mc ini ",
            "w25mc unm ",
            "w25mc tch ",
            "w25mc ful ",
            "w25mc fsh ",
            "w25mc frd ",
            "w25mc fwr ",
            "w25mc mun ",
            "w25mc enm ",
            "w25mc ual ",
            "w25mc nmp ",
            "w25mc zl0 ",
            "w25mc bvc ",
            "w25mc cls ",
            "w25mc cnt ",
            "w25mc all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil page-span + 16 stack
    /// + DDENV, feature w22-virtio-console on) -- the sixteen
    /// w25mc arms + the mc/mp/mu ledger parses + `w25mc done`
    /// print + the dec_field helper grew the union ELF's
    /// first LOAD one page (152 -> 153); the lane's
    /// provenance entry records the measure verbatim in the
    /// loader's own chain. The armed literal binds the
    /// re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-mincore"] {
            /* heal (integrator, w25-mincore union tip): armed literal superseded 4086 -> 4088 -- the lane-armed 4086 (demand 198 vs its own tip) was already stale at merge; merged-tree FEATURED re-measure: 183 PT_LOAD pages (155+17+11) = demand 200, sha 87fd4b09a8.. full 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161 -- band 3888..4088 HELD inside fence headroom */
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1681): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("181 PT_LOAD pages (153+17+11) = demand 198"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25mc census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mincore",
            "mincore",
            "ENOMEM",
            "EINVAL",
            "EFAULT",
            "MAP_SHARED",
            "w25mc all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-mincore",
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
        assert!(tracker.contains("| w25-mincore |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mincore\"",
            "\"| w25-mincore |\"",
            "pub mod r_w25_mincore;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-mincore/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_mincore.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mincore;"));
        assert!(successor_admits("| w25-mincore |"));
    }
}
