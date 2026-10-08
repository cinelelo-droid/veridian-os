//! Lane `w25-sendfile`: host pins for the guest's
//! sendfile(2) zero-copy transfer surface proven end to end
//! as the measured object for the first time -- TRACK-U
//! checked: sendfile appeared nowhere in the suite before
//! (splice/tee/vmsplice were the w25-splice lane's object;
//! sendfile's out_fd-is-a-stream-sink contract -- pipe write
//! end or stream socket -- is a distinct mechanism with its
//! own offset bookkeeping and refusal taxonomy) -- inside the
//! guest's own Linux kernel under the carrier. Evidence
//! carried verbatim in
//! `kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the mount+file setup first (ini/pw/mnt/mkf), the
//! stream-sink mint (pipe2 + socketpair at pip), the
//! file->pipe transfer with NULL offset (sfp) and its
//! byte-exact read-back (drn), the NULL-offset
//! file-position advance (adv: SEEK_CUR reports 8192), the
//! explicit-offset in/out semantics (off: *offset 100 -> 2100,
//! fd position untouched at 0, drained bytes compare against
//! pat[100..2100)), the file->socketpair transfer (sfs) and
//! its recv-side byte-exact proof (rcv), the partial-transfer
//! accounting (prt: an 8192 request at position 6144 returns
//! the 2048 bytes to EOF and lands the position at exactly
//! 8192), then the six-way refusal taxonomy (eag: -EAGAIN on
//! a full NONBLOCK pipe; esp: -ESPIPE on a non-seekable in_fd
//! under a non-NULL offset; eiv: -EINVAL x3 -- pipe in_fd
//! with NULL offset, negative *offset, O_APPEND out_fd; epi:
//! -EPIPE on a closed-peer socketpair with SIGPIPE ignored;
//! ebd: -EBADF on an unopened in_fd; eft: -EFAULT on an
//! unmapped offset pointer), the sf/sg/rf call ledger (cnt),
//! and the aggregate. Every mark emits AFTER its own rc
//! check carrying the rc verbatim. The leg's new `w25snd
//! done` census counts the twenty stage markers plus the cnt
//! mark's per-call ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-sendfile-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sendfile-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sendfile-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SENDFILE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sendfile.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `sf=`/`rf=` are prefix/suffix-collidable inside the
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
    /// signed values like rc=-11 / rc=-32).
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
    /// present at tip: the twenty per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25snd done` census
    /// print naming every counter -- printing strictly after
    /// w25-statfs's own `w25st done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25snd_ini",
            "let mut w25snd_pw",
            "let mut w25snd_mnt",
            "let mut w25snd_mkf",
            "let mut w25snd_pip",
            "let mut w25snd_sfp",
            "let mut w25snd_drn",
            "let mut w25snd_adv",
            "let mut w25snd_off",
            "let mut w25snd_sfs",
            "let mut w25snd_rcv",
            "let mut w25snd_prt",
            "let mut w25snd_eag",
            "let mut w25snd_esp",
            "let mut w25snd_eiv",
            "let mut w25snd_epi",
            "let mut w25snd_ebd",
            "let mut w25snd_eft",
            "let mut w25snd_cnt",
            "let mut w25snd_all",
            "let mut w25snd_sf",
            "let mut w25snd_sg",
            "let mut w25snd_rf",
            "contains(\"w25snd ini \")",
            "contains(\"w25snd pw \")",
            "contains(\"w25snd mnt \")",
            "contains(\"w25snd mkf \")",
            "contains(\"w25snd pip \")",
            "contains(\"w25snd sfp \")",
            "contains(\"w25snd drn \")",
            "contains(\"w25snd adv \")",
            "contains(\"w25snd off \")",
            "contains(\"w25snd sfs \")",
            "contains(\"w25snd rcv \")",
            "contains(\"w25snd prt \")",
            "contains(\"w25snd eag \")",
            "contains(\"w25snd esp \")",
            "contains(\"w25snd eiv \")",
            "contains(\"w25snd epi \")",
            "contains(\"w25snd ebd \")",
            "contains(\"w25snd eft \")",
            "contains(\"w25snd cnt \")",
            "contains(\"w25snd all \")",
            "w25snd done: ini=",
            "fn w25snd_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25snd_ini += 1",
            "w25snd_pw += 1",
            "w25snd_mnt += 1",
            "w25snd_mkf += 1",
            "w25snd_pip += 1",
            "w25snd_sfp += 1",
            "w25snd_drn += 1",
            "w25snd_adv += 1",
            "w25snd_off += 1",
            "w25snd_sfs += 1",
            "w25snd_rcv += 1",
            "w25snd_prt += 1",
            "w25snd_eag += 1",
            "w25snd_esp += 1",
            "w25snd_eiv += 1",
            "w25snd_epi += 1",
            "w25snd_ebd += 1",
            "w25snd_eft += 1",
            "w25snd_cnt += 1",
            "w25snd_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "pw", "mnt", "mkf", "pip", "sfp", "drn", "adv", "off", "sfs", "rcv", "prt",
            "eag", "esp", "eiv", "epi", "ebd", "eft", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25snd {stage} \") {{"))
                    .count(),
                2,
                "w25snd {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-statfs's
        // `w25st done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25st done: ini=").unwrap();
        let mine = leg.find("w25snd done: ini=").unwrap();
        assert!(prior < mine, "sendfile census must print after statfs's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `sf=`/`sg=`/
        // `rf=` would suffix-collide with stage fields on
        // the cnt line itself.
        for needle in [
            "w25snd_dec_field(uart.line(n), \" sf=\")",
            "w25snd_dec_field(uart.line(n), \" sg=\")",
            "w25snd_dec_field(uart.line(n), \" rf=\")",
            "w25snd_dec_field(uart.line(uart.pending()), \" sf=\")",
            "w25snd_dec_field(uart.line(uart.pending()), \" sg=\")",
            "w25snd_dec_field(uart.line(uart.pending()), \" rf=\")",
            "print(\" sg=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25snd_sf +=", "w25snd_sg +=", "w25snd_rf +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the sendfile chain the evidence
    /// flows through: the mount+file setup, the stream-sink
    /// mint, the two zero-copy transfers, the offset
    /// semantics legs, the partial accounting, the six-way
    /// refusals, the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25snd ini pid=",
            "w25snd pw tries=",
            "w25snd mnt rc=",
            "w25snd mkf sfd=",
            "w25snd pip rc=",
            "w25snd sfp rc=",
            "w25snd drn n=",
            "w25snd adv pos=",
            "w25snd off rc=",
            "w25snd sfs rc=",
            "w25snd rcv n=",
            "w25snd prt req=8192 rc=",
            "w25snd eag fill=",
            "w25snd esp rc=",
            "w25snd eiv a=",
            "w25snd epi rc=",
            "w25snd ebd rc=",
            "w25snd eft rc=",
            "w25snd cnt sf=",
            "w25snd all pw=",
            "w25snd pw fail",
            "w25snd mnt fail",
            "w25snd mkf fail",
            "w25snd pip fail",
            "w25snz printk-mute rc=",
            "w25snz echo-off",
            "w25snz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-sendfile-init.c missing {needle}"
            );
        }
        // The measured door fires the real syscalls the
        // evidence claims: twelve w25_sendfile call sites
        // (sfp, off, sfs, prt, eag, esp, eiv x3, epi, ebd,
        // eft), eight w25_lseek sites, two socketpair mints,
        // one pipe2, one rt_sigaction (SIGPIPE -> SIG_IGN).
        assert_eq!(
            init.matches("w25_sendfile(").count(),
            12,
            "expected 12 w25_sendfile door call sites"
        );
        assert_eq!(
            init.matches("w25_lseek(").count(),
            8,
            "expected 8 w25_lseek door call sites"
        );
        assert_eq!(
            init.matches("w25_socketpair(").count(),
            2,
            "expected 2 w25_socketpair door call sites"
        );
        assert_eq!(
            init.matches("w25_pipe2(").count(),
            1,
            "expected 1 w25_pipe2 door call site"
        );
        assert_eq!(
            init.matches("w25_rt_sigaction(").count(),
            1,
            "expected 1 w25_rt_sigaction door call site"
        );
        // The literals the wire records byte-exact: the source
        // length, the octal open flags, the errno magnitudes,
        // the SIGPIPE disposition pair, the socket constants.
        for needle in [
            "W25_SN_LEN 8192",
            "W25_O_CREAT",
            "W25_O_TRUNC",
            "W25_O_APPEND",
            "W25_SEEK_SET",
            "W25_SEEK_CUR",
            "W25_AF_UNIX",
            "W25_SOCK_STREAM",
            "W25_SOCK_NONBLOCK",
            "W25_SIGPIPE",
            "W25_SIG_IGN",
            "-W25_EAGAIN",
            "-W25_ESPIPE",
            "-W25_EINVAL",
            "-W25_EPIPE",
            "-W25_EBADF",
            "-W25_EFAULT",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the syscall
        // numbers, the flag constants, the errno magnitudes,
        // and the five wrappers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_lseek         8",
            "W25_SYS_rt_sigaction 13",
            "W25_SYS_sendfile     40",
            "W25_SYS_socketpair   53",
            "W25_SYS_pipe2       293",
            "W25_EBADF   9",
            "W25_EAGAIN 11",
            "W25_EFAULT 14",
            "W25_EINVAL 22",
            "W25_ESPIPE 29",
            "W25_EPIPE  32",
            "w25_lseek",
            "w25_sendfile",
            "w25_socketpair",
            "w25_pipe2",
            "w25_rt_sigaction",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-sendfile-uart.h missing {needle}"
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
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-sendfile-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-sendfile-uart.h",
            "disk.img",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated sendfile(2) surface -- the
    /// file->pipe and file->socketpair zero-copy transfers,
    /// the NULL-offset file-position advance, the
    /// explicit-offset in/out semantics, the partial-transfer
    /// (EOF-short) accounting, the six-way refusal taxonomy,
    /// the call ledger, the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_sendfile_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25snd ini pid=",
            "w25snd pw tries=",
            "w25snd mnt rc=",
            "w25snd mkf sfd=",
            "w25snd pip rc=",
            "w25snd sfp rc=",
            "w25snd drn n=",
            "w25snd adv pos=",
            "w25snd off rc=",
            "w25snd sfs rc=",
            "w25snd rcv n=",
            "w25snd prt req=",
            "w25snd eag fill=",
            "w25snd esp rc=",
            "w25snd eiv a=",
            "w25snd epi rc=",
            "w25snd ebd rc=",
            "w25snd eft rc=",
            "w25snd cnt sf=",
            "w25snd all pw=",
            "w25snd done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25snd ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        // mnt: the ext2 image mounted RW on /tmp via the ext4
        // driver, rc 0 verbatim.
        let mnt = log
            .lines()
            .find(|l| l.contains("w25snd mnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(mnt, "rc="), 0, "mnt rc != 0");
        assert!(mnt.contains("dev=vda1"), "mnt not on vda1");
        assert!(mnt.contains("fstype=ext4"), "mnt not ext4");
        // mkf: the pattern source is 8192 bytes; sfd/dfd are
        // the first post-hstdio fds (3/4 deterministically).
        let mkf = log
            .lines()
            .find(|l| l.contains("w25snd mkf sfd="))
            .unwrap_or("");
        assert_eq!(sfield(mkf, "sfd="), 3, "mkf sfd != 3");
        assert_eq!(sfield(mkf, " dfd="), 4, "mkf dfd != 4");
        assert_eq!(sfield(mkf, " n="), 8192, "mkf n != 8192");
        // pip: pipe2 + socketpair both minted, fds 5..8.
        let pip = log
            .lines()
            .find(|l| l.contains("w25snd pip rc="))
            .unwrap_or("");
        assert_eq!(sfield(pip, "rc="), 0, "pipe2 rc != 0");
        assert_eq!(sfield(pip, " skrc="), 0, "socketpair rc != 0");
        assert_eq!(sfield(pip, " r="), 5, "pipe read end != 5");
        assert_eq!(sfield(pip, " w="), 6, "pipe write end != 6");
        assert_eq!(sfield(pip, " s0="), 7, "socketpair s0 != 7");
        assert_eq!(sfield(pip, " s1="), 8, "socketpair s1 != 8");
        // sfp: THE file->pipe zero-copy transfer -- one call,
        // all 8192 bytes committed to the ring.
        let sfp = log
            .lines()
            .find(|l| l.contains("w25snd sfp rc="))
            .unwrap_or("");
        assert_eq!(sfield(sfp, "rc="), 8192, "sfp rc != 8192");
        assert_eq!(field(sfp, " ok="), 1, "sfp stage verdict != 1");
        // drn: the pipe read-back is byte-exact -- the wire
        // never touched userspace.
        let drn = log
            .lines()
            .find(|l| l.contains("w25snd drn n="))
            .unwrap_or("");
        assert_eq!(sfield(drn, "n="), 8192, "drn n != 8192");
        assert_eq!(field(drn, " eq="), 1, "pipe bytes not byte-exact");
        assert_eq!(field(drn, " ok="), 1, "drn stage verdict != 1");
        // adv: the NULL-offset sendfile advanced the fd's own
        // position -- SEEK_CUR reports 8192.
        let adv = log
            .lines()
            .find(|l| l.contains("w25snd adv pos="))
            .unwrap_or("");
        assert_eq!(
            sfield(adv, "pos="),
            8192,
            "fd position after NULL-off != 8192"
        );
        assert_eq!(field(adv, " ok="), 1, "adv stage verdict != 1");
        // off: the in/out offset semantics -- *offset 100 ->
        // 2100 while the fd position stays 0, and the drained
        // 2000 bytes compare against pat[100..2100).
        let off = log
            .lines()
            .find(|l| l.contains("w25snd off rc="))
            .unwrap_or("");
        assert_eq!(sfield(off, "rc="), 2000, "off rc != 2000");
        assert_eq!(sfield(off, " offv="), 2100, "offset out != 2100");
        assert_eq!(sfield(off, " pos="), 0, "fd position moved on &off call");
        assert_eq!(sfield(off, " n="), 2000, "off drain n != 2000");
        assert_eq!(field(off, " eq="), 1, "off bytes not pat[100..2100)");
        assert_eq!(field(off, " ok="), 1, "off stage verdict != 1");
        // sfs: THE file->socketpair zero-copy transfer.
        let sfs = log
            .lines()
            .find(|l| l.contains("w25snd sfs rc="))
            .unwrap_or("");
        assert_eq!(sfield(sfs, "rc="), 8192, "sfs rc != 8192");
        assert_eq!(field(sfs, " ok="), 1, "sfs stage verdict != 1");
        // rcv: the recv side lands the same 8192 pattern bytes.
        let rcv = log
            .lines()
            .find(|l| l.contains("w25snd rcv n="))
            .unwrap_or("");
        assert_eq!(sfield(rcv, "n="), 8192, "rcv n != 8192");
        assert_eq!(field(rcv, " eq="), 1, "socket bytes not byte-exact");
        assert_eq!(field(rcv, " ok="), 1, "rcv stage verdict != 1");
        // prt: partial-transfer accounting -- the 8192 request
        // at position 6144 returns 2048, the position lands at
        // exactly 8192, the drain is 2048 byte-exact.
        let prt = log
            .lines()
            .find(|l| l.contains("w25snd prt req="))
            .unwrap_or("");
        assert_eq!(sfield(prt, "req="), 8192, "prt req != 8192");
        assert_eq!(sfield(prt, " rc="), 2048, "prt rc != 2048");
        assert_eq!(sfield(prt, " pos="), 8192, "prt pos != 8192");
        assert_eq!(sfield(prt, " drn="), 2048, "prt drn != 2048");
        assert_eq!(field(prt, " eq="), 1, "prt bytes not pat[6144..8192)");
        assert_eq!(field(prt, " ok="), 1, "prt stage verdict != 1");
        // eag: the full NONBLOCK pipe refuses with -EAGAIN;
        // the ring was filled to its 65536-byte capacity and
        // the drain accounts every byte back.
        let eag = log
            .lines()
            .find(|l| l.contains("w25snd eag fill="))
            .unwrap_or("");
        assert_eq!(sfield(eag, "fill="), 65536, "pipe ring fill != 65536");
        assert_eq!(sfield(eag, " rc="), -11, "eag rc != -EAGAIN");
        assert_eq!(sfield(eag, " drn="), 65536, "eag drain != fill");
        assert_eq!(field(eag, " ok="), 1, "eag stage verdict != 1");
        // esp: -ESPIPE verbatim -- non-seekable in_fd under a
        // non-NULL offset.
        let esp = log
            .lines()
            .find(|l| l.contains("w25snd esp rc="))
            .unwrap_or("");
        assert_eq!(sfield(esp, "rc="), -29, "esp rc != -ESPIPE");
        assert_eq!(field(esp, " ok="), 1, "esp stage verdict != 1");
        // eiv: -EINVAL verbatim on all three shapes -- pipe
        // in_fd NULL offset, negative *offset, O_APPEND out.
        let eiv = log
            .lines()
            .find(|l| l.contains("w25snd eiv a="))
            .unwrap_or("");
        assert_eq!(sfield(eiv, "a="), -22, "eiv pipe-in != -EINVAL");
        assert_eq!(sfield(eiv, " b="), -22, "eiv neg-offset != -EINVAL");
        assert_eq!(sfield(eiv, " c="), -22, "eiv O_APPEND-out != -EINVAL");
        assert_eq!(field(eiv, " ok="), 1, "eiv stage verdict != 1");
        // epi: -EPIPE verbatim -- closed-peer socketpair under
        // SIGPIPE ignored.
        let epi = log
            .lines()
            .find(|l| l.contains("w25snd epi rc="))
            .unwrap_or("");
        assert_eq!(sfield(epi, "rc="), -32, "epi rc != -EPIPE");
        assert_eq!(field(epi, " ok="), 1, "epi stage verdict != 1");
        // ebd: -EBADF verbatim -- an fd that was never opened.
        let ebd = log
            .lines()
            .find(|l| l.contains("w25snd ebd rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebd, "rc="), -9, "ebd rc != -EBADF");
        assert_eq!(field(ebd, " ok="), 1, "ebd stage verdict != 1");
        // eft: -EFAULT verbatim -- the *offset pointer is
        // unmapped.
        let eft = log
            .lines()
            .find(|l| l.contains("w25snd eft rc="))
            .unwrap_or("");
        assert_eq!(sfield(eft, "rc="), -14, "eft rc != -EFAULT");
        assert_eq!(field(eft, " ok="), 1, "eft stage verdict != 1");
        // cnt: the call ledger -- 12 sendfile calls (sfp off
        // sfs prt eag esp eiv x3 epi ebd eft), 4 succeeding
        // (sfp off sfs prt), 8 refused.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25snd cnt sf="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sf="), 12, "cnt sf ledger != 12");
        assert_eq!(field(cnt, " sg="), 4, "cnt sg ledger != 4");
        assert_eq!(field(cnt, " rf="), 8, "cnt rf ledger != 8");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25snd all pw="))
            .unwrap_or("");
        for name in [
            "pw=", "mnt=", "mkf=", "pip=", "sfp=", "drn=", "adv=", "off=", "sfs=", "rcv=", "prt=",
            "eag=", "esp=", "eiv=", "epi=", "ebd=", "eft=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < pw < mnt < mkf < pip < sfp < drn < adv < off
        // < sfs < rcv < prt < eag < esp < eiv < epi < ebd
        // < eft < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25snd ini pid=",
            "w25snd pw tries=",
            "w25snd mnt rc=",
            "w25snd mkf sfd=",
            "w25snd pip rc=",
            "w25snd sfp rc=",
            "w25snd drn n=",
            "w25snd adv pos=",
            "w25snd off rc=",
            "w25snd sfs rc=",
            "w25snd rcv n=",
            "w25snd prt req=",
            "w25snd eag fill=",
            "w25snd esp rc=",
            "w25snd eiv a=",
            "w25snd epi rc=",
            "w25snd ebd rc=",
            "w25snd eft rc=",
            "w25snd cnt sf=",
            "w25snd all pw=",
            "w25snd done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25snd done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25snd done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "pw=", "mnt=", "mkf=", "pip=", "sfp=", "drn=", "adv=", "off=", "sfs=", "rcv=",
            "prt=", "eag=", "esp=", "eiv=", "epi=", "ebd=", "eft=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 12 sendfile calls, 4
        // succeeding, 8 refused. The needles ride a leading
        // space -- bare `sf=`/`sg=`/`rf=` would suffix-collide
        // on this line.
        assert_eq!(field(line, " sf="), 12, "census sf != 12");
        assert_eq!(field(line, " sg="), 4, "census sg != 4");
        assert_eq!(field(line, " rf="), 8, "census rf != 8");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25snd ini ",
            "w25snd pw ",
            "w25snd mnt ",
            "w25snd mkf ",
            "w25snd pip ",
            "w25snd sfp ",
            "w25snd drn ",
            "w25snd adv ",
            "w25snd off ",
            "w25snd sfs ",
            "w25snd rcv ",
            "w25snd prt ",
            "w25snd eag ",
            "w25snd esp ",
            "w25snd eiv ",
            "w25snd epi ",
            "w25snd ebd ",
            "w25snd eft ",
            "w25snd cnt ",
            "w25snd all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty w25snd arms + the sf/sg/rf ledger parses +
    /// the `w25snd done` print grew the union ELF; the lane's
    /// provenance entry records the measure verbatim in the
    /// loader's own chain. The armed literal binds the union
    /// re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-sendfile",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1704): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25snd census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-sendfile",
            "sendfile",
            "ESPIPE",
            "EPIPE",
            "EINVAL",
            "EAGAIN",
            "EBADF",
            "EFAULT",
            "SIGPIPE",
            "w25snd all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-sendfile",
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
        assert!(tracker.contains("| w25-sendfile |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_sendfile\"",
            "\"| w25-sendfile |\"",
            "pub mod r_w25_sendfile;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-sendfile/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_sendfile.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_sendfile;"));
        assert!(successor_admits("| w25-sendfile |"));
    }
}
