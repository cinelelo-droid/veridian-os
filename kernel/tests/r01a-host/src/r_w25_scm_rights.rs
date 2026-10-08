//! Lane `w25-scm-rights`: host pins for the guest's dedicated
//! SCM_RIGHTS fd-passing path (socketpair(AF_UNIX, SOCK_DGRAM)
//! -> sendmsg/recvmsg ancillary cmessages -- multi-fd cmsg,
//! send-side multi-cmsg coalescing, MSG_CMSG_CLOEXEC install
//! flag, the level-gate silent drop, the MSG_CTRUNC
//! truncation verdict, the unknown-type -EINVAL bound) proven
//! end to end as the measured object for the first time.
//! Evidence carried verbatim in
//! `kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had seen exactly one SCM_RIGHTS
//! hop -- the w25-unix-socket leg's single 1-fd cmsg inside its
//! stream exchange. Nothing had exercised the rights machinery
//! as the measured object: multi-fd cmessages, the send-side
//! cmsg coalescing verdict, the CLOEXEC install flag, the
//! level gate's silent drop, the truncation refusal, or the
//! unknown-type bound were all unexercised. This lane's
//! persona (one static binary packed as a standalone
//! initramfs, -nostdlib, no busybox -- the w25 family pack
//! shape) rides a datagram pair because ancillary is
//! message-scoped, and drives the chain: socketpair ->
//! sendmsg SCM_RIGHTS [f] -> recvmsg installs a fresh fd on
//! the SAME open file description -> read(g) continues "ux"
//! (shared offset proof) -> close(f) and g still serves (the
//! description outlives the sender's fd) -> one cmsg carrying
//! two fds -> two 1-fd cmsgs coalescing into ONE on the wire
//! -> MSG_CMSG_CLOEXEC's FD_CLOEXEC bit fcntl-verified ->
//! IPPROTO_TCP-level rights cmsg silently dropped -> recvmsg
//! with no control buffer earns MSG_CTRUNC verbatim -> a
//! SOL_SOCKET cmsg of unknown type earns -EINVAL verbatim ->
//! teardown + leg ledger + aggregate. Every mark emits AFTER
//! its own rc check carrying the rc verbatim; `w25sr bnd`
//! counts the refusal doors. The leg's new `w25sr done`
//! census counts the seventeen stage markers plus the cnt
//! mark's sm/rm/rf sendmsg/recvmsg/fds-installed ledgers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-scm-rights-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-scm-rights-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-scm-rights-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCM_RIGHTS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-scm-rights.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (names and bytes
    /// are not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the seventeen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25sr done` census print naming every counter --
    /// printing strictly after w25-userfaultfd's own `w25uf
    /// done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sr_ini",
            "let mut w25sr_sp",
            "let mut w25sr_fdp",
            "let mut w25sr_snd",
            "let mut w25sr_rcv",
            "let mut w25sr_off",
            "let mut w25sr_clf",
            "let mut w25sr_tfd",
            "let mut w25sr_nxh",
            "let mut w25sr_cex",
            "let mut w25sr_drp",
            "let mut w25sr_trn",
            "let mut w25sr_bad",
            "let mut w25sr_cls",
            "let mut w25sr_bnd",
            "let mut w25sr_cnt",
            "let mut w25sr_all",
            "let mut w25sr_sm",
            "let mut w25sr_rm",
            "let mut w25sr_rf",
            "contains(\"w25sr ini \")",
            "contains(\"w25sr sp \")",
            "contains(\"w25sr fdp \")",
            "contains(\"w25sr snd \")",
            "contains(\"w25sr rcv \")",
            "contains(\"w25sr off \")",
            "contains(\"w25sr clf \")",
            "contains(\"w25sr tfd \")",
            "contains(\"w25sr nxh \")",
            "contains(\"w25sr cex \")",
            "contains(\"w25sr drp \")",
            "contains(\"w25sr trn \")",
            "contains(\"w25sr bad \")",
            "contains(\"w25sr cls \")",
            "contains(\"w25sr bnd \")",
            "contains(\"w25sr cnt \")",
            "contains(\"w25sr all \")",
            "w25sr done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same seventeen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sr_ini += 1",
            "w25sr_sp += 1",
            "w25sr_fdp += 1",
            "w25sr_snd += 1",
            "w25sr_rcv += 1",
            "w25sr_off += 1",
            "w25sr_clf += 1",
            "w25sr_tfd += 1",
            "w25sr_nxh += 1",
            "w25sr_cex += 1",
            "w25sr_drp += 1",
            "w25sr_trn += 1",
            "w25sr_bad += 1",
            "w25sr_cls += 1",
            "w25sr_bnd += 1",
            "w25sr_cnt += 1",
            "w25sr_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "sp", "fdp", "snd", "rcv", "off", "clf", "tfd", "nxh", "cex", "drp", "trn",
            "bad", "cls", "bnd", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25sr {stage} \") {{"))
                    .count(),
                2,
                "w25sr {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-userfaultfd's `w25uf done: ini=` line.
        let uf = leg.find("w25uf done: ini=").unwrap();
        let mine = leg.find("w25sr done: ini=").unwrap();
        assert!(
            uf < mine,
            "scm-rights census must print after userfaultfd's"
        );
        // The dispatch's per-door call ledgers: a decimal
        // field parser fed from the `w25sr cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25sr_dec_field",
            "w25sr_dec_field(uart.line(n), \"sm=\")",
            "w25sr_dec_field(uart.line(uart.pending()), \"sm=\")",
            "print(\" sm=\");",
            "print(\" rm=\");",
            "print(\" rf=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25sr_sm +=", "w25sr_rm +=", "w25sr_rf +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the SCM_RIGHTS chain the evidence
    /// flows through: socketpair DGRAM -> ostype fd seeded to
    /// offset 3 -> 1-fd cmsg send -> fresh-fd install ->
    /// shared-offset continuation -> sender-close survival ->
    /// two-fd cmsg -> two-cmsg coalescing -> CMSG_CLOEXEC ->
    /// level-gate drop -> MSG_CTRUNC -> unknown-type -EINVAL
    /// -> teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "W25_SCM_RIGHTS",
            "W25_SOL_SOCKET",
            "W25_IPPROTO_TCP",
            "W25_MSG_CMSG_CLOEXEC",
            "W25_MSG_CTRUNC",
            "W25_CMSG_LEN4",
            "W25_CMSG_LEN8",
            "W25_CMSG_SPACE4",
            "W25_CMSG_SPACE8",
            "W25_CMSG_X2",
            "W25_F_GETFD",
            "W25_FD_CLOEXEC",
            "W25_EINVAL",
            "w25_socketpair(W25_AF_UNIX, W25_SOCK_DGRAM, 0, sv)",
            "w25_sendmsg(a, &msg_s, 0)",
            "w25_recvmsg(b, &msg_r, 0)",
            "w25_recvmsg(b, &msg_r, W25_MSG_CMSG_CLOEXEC)",
            "w25_fcntl(g6, W25_F_GETFD, 0)",
            "w25_fcntl(g, W25_F_GETFD, 0)",
            "w25_open(\"/proc/sys/kernel/ostype\", O_RDONLY, 0)",
            "w25_open(\"/dev/null\", O_WRONLY, 0)",
            "w25sr ini pid=",
            "w25sr sp a=",
            "w25sr fdp fd=",
            "w25sr snd rc=",
            "w25sr rcv rc=",
            "w25sr off pre=Lin dat=",
            "w25sr clf cl=",
            "w25sr tfd rc=",
            "w25sr nxh snt=2 rc=",
            "w25sr cex rc=",
            "w25sr drp snt=1 rc=",
            "w25sr trn rc=",
            "w25sr bad rc=",
            "w25sr cls n=",
            "w25sr cnt sm=",
            "w25sr all ini=",
            "bound_and_park",
            "w25rz ",
        ] {
            assert!(
                init.contains(needle),
                "w25-scm-rights-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: 7 sendmsg legs (snd, tfd, nxh, cex,
        // drp, trn, bad), 6 recvmsg legs (rcv, tfd, nxh, cex,
        // drp, trn), 2 fcntl legs (cex's flag check + the
        // earlier install's absent-flag contrast), 1
        // socketpair -- the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25_sendmsg(a").count(),
            7,
            "expected 7 sendmsg legs (snd, tfd, nxh, cex, drp, trn, bad)"
        );
        assert_eq!(
            init.matches("w25_recvmsg(b").count(),
            6,
            "expected 6 recvmsg legs (rcv, tfd, nxh, cex, drp, trn)"
        );
        assert_eq!(
            init.matches("w25_fcntl(").count(),
            2,
            "expected 2 fcntl legs (cex flag + contrast)"
        );
        assert_eq!(
            init.matches("w25_socketpair(").count(),
            1,
            "expected 1 socketpair leg"
        );
        // The door header carries the four syscall numbers,
        // the socket/level constants, the msg flag bits, the
        // cmsg geometry, the fcntl door, and the errno bound
        // the legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_sendmsg",
            "46",
            "W25_SYS_recvmsg",
            "47",
            "W25_SYS_socketpair",
            "53",
            "W25_SYS_fcntl",
            "72",
            "W25_AF_UNIX",
            "W25_SOCK_DGRAM",
            "W25_SOL_SOCKET",
            "W25_SCM_RIGHTS",
            "W25_IPPROTO_TCP",
            "W25_MSG_CMSG_CLOEXEC",
            "W25_MSG_CTRUNC",
            "W25_F_GETFD",
            "W25_FD_CLOEXEC",
            "W25_EINVAL",
            "w25_sendmsg",
            "w25_recvmsg",
            "w25_socketpair",
            "w25_fcntl",
            "w25_msghdr",
            "w25_cmsghdr",
            "w25_iovec",
        ] {
            assert!(
                uart.contains(needle),
                "w25-scm-rights-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-scm-rights-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated SCM_RIGHTS surface -- socketpair
    /// -> 1-fd cmsg -> fresh-fd install on the same description
    /// -> shared-offset "ux" continuation -> sender-close
    /// survival -> two-fd cmsg -> send-side two-cmsg
    /// coalescing -> MSG_CMSG_CLOEXEC's FD_CLOEXEC -> the
    /// level-gate silent drop -> the MSG_CTRUNC truncation
    /// verdict -> the unknown-type -EINVAL bound -> teardown
    /// -- with the aggregate, the census, and the wire order
    /// asserted.
    #[test]
    fn carrier_log_scm_rights_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sr ini pid=",
            "w25sr sp a=",
            "w25sr fdp fd=",
            "w25sr snd rc=",
            "w25sr rcv rc=",
            "w25sr off pre=Lin dat=",
            "w25sr clf cl=",
            "w25sr tfd rc=",
            "w25sr nxh snt=",
            "w25sr cex rc=",
            "w25sr drp snt=",
            "w25sr trn rc=",
            "w25sr bad rc=",
            "w25sr cls n=",
            "w25sr cnt sm=",
            "w25sr all ini=",
            "w25sr done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25sr ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // sp: the DGRAM connected pair rc 0, distinct fds.
        let sp = log
            .lines()
            .find(|l| l.contains("w25sr sp a="))
            .unwrap_or("");
        assert_eq!(sfield(sp, "rc="), 0, "socketpair rc != 0");
        assert_eq!(field(sp, " ok="), 1, "sp stage verdict != 1");
        // fdp: the ostype fd opened (fd>=3) and consumed "Lin"
        // (offset parked at 3).
        let fdp = log
            .lines()
            .find(|l| l.contains("w25sr fdp fd="))
            .unwrap_or("");
        assert!(sfield(fdp, "fd=") >= 3, "fdp fd < 3");
        assert_eq!(sfield(fdp, "rc="), 3, "fdp read != 3");
        assert_eq!(vfield(fdp, "dat="), "Lin", "fdp bytes wrong");
        assert_eq!(field(fdp, " ok="), 1, "fdp stage verdict != 1");
        // snd: the 1-fd cmsg sendmsg returned the payload count.
        let snd = log
            .lines()
            .find(|l| l.contains("w25sr snd rc="))
            .unwrap_or("");
        assert_eq!(sfield(snd, "rc="), 1, "sendmsg rc != 1");
        assert_eq!(field(snd, " ok="), 1, "snd stage verdict != 1");
        // rcv: the fresh fd number (g != f), cmsg parsed,
        // payload "F" byte-exact.
        let rcv = log
            .lines()
            .find(|l| l.contains("w25sr rcv rc="))
            .unwrap_or("");
        assert_eq!(sfield(rcv, "rc="), 1, "recvmsg rc != 1");
        assert!(sfield(rcv, "g=") >= 3, "installed fd < 3");
        assert_eq!(field(rcv, "cmsg="), 1, "rights cmsg not parsed");
        assert_eq!(field(rcv, " ok="), 1, "rcv stage verdict != 1");
        // off: the shared-description proof -- read(g) continues
        // the sender's offset: "ux", never a reopened "Li".
        let off = log
            .lines()
            .find(|l| l.contains("w25sr off pre=Lin dat="))
            .unwrap_or("");
        assert_eq!(vfield(off, "dat="), "ux", "offset continuation wrong");
        assert_eq!(sfield(off, "rc="), 2, "off read != 2");
        assert_eq!(field(off, " ok="), 1, "off stage verdict != 1");
        // clf: the description outlives the sender's fd --
        // close(f) rc 0 and read(g) still serves the tail byte.
        let clf = log
            .lines()
            .find(|l| l.contains("w25sr clf cl="))
            .unwrap_or("");
        assert_eq!(sfield(clf, "cl="), 0, "sender close rc != 0");
        assert_eq!(sfield(clf, "rc="), 1, "post-close read != 1");
        assert_eq!(field(clf, " ok="), 1, "clf stage verdict != 1");
        // tfd: one cmsg carried two fds; the received pair are
        // distinct descriptions (write on the null sink rc 1,
        // the fresh ostype reads "Lin" from offset 0 -- not the
        // f chain's "ux\n" continuation).
        let tfd = log
            .lines()
            .find(|l| l.contains("w25sr tfd rc="))
            .unwrap_or("");
        assert_eq!(sfield(tfd, "rc="), 1, "tfd sendmsg rc != 1");
        assert!(sfield(tfd, "g2=") >= 3, "g2 < 3");
        assert!(sfield(tfd, "g3=") >= 3, "g3 < 3");
        assert_eq!(sfield(tfd, "nv="), 1, "null-sink write != 1");
        assert_eq!(field(tfd, "eq="), 1, "fresh description not byte-identical");
        assert_eq!(field(tfd, " ok="), 1, "tfd stage verdict != 1");
        // nxh: TWO 1-fd cmsgs in one sendmsg -- the kernel
        // coalesces them into ONE cmsg on the wire (ncm=1) with
        // both fds installed; the null write + fresh-ostype
        // read verify each.
        let nxh = log
            .lines()
            .find(|l| l.contains("w25sr nxh snt="))
            .unwrap_or("");
        assert_eq!(field(nxh, "snt="), 2, "nxh send-side cmsgs != 2");
        assert_eq!(sfield(nxh, "rc="), 1, "nxh sendmsg rc != 1");
        assert_eq!(field(nxh, "ncm="), 1, "coalescing verdict != 1 cmsg");
        assert!(sfield(nxh, "g4=") >= 3, "g4 < 3");
        assert!(sfield(nxh, "g5=") >= 3, "g5 < 3");
        assert_eq!(vfield(nxh, "rd="), "Li", "nxh fresh read wrong");
        assert_eq!(sfield(nxh, "nv="), 1, "nxh null write != 1");
        assert_eq!(field(nxh, " ok="), 1, "nxh stage verdict != 1");
        // cex: MSG_CMSG_CLOEXEC -- the installed fd carries
        // FD_CLOEXEC (fl=1); the earlier plain install carries
        // it not (nl=0).
        let cex = log
            .lines()
            .find(|l| l.contains("w25sr cex rc="))
            .unwrap_or("");
        assert_eq!(sfield(cex, "rc="), 1, "cex recvmsg rc != 1");
        assert!(sfield(cex, "g=") >= 3, "cex installed fd < 3");
        assert_eq!(sfield(cex, "fl="), 1, "FD_CLOEXEC absent on cloexec recv");
        assert_eq!(sfield(cex, "nl="), 0, "FD_CLOEXEC leaked onto plain recv");
        assert_eq!(field(cex, " ok="), 1, "cex stage verdict != 1");
        // drp: the level gate -- the non-SOL_SOCKET rights cmsg
        // is silently dropped: payload delivered, zero control
        // bytes written, no fd installed.
        let drp = log
            .lines()
            .find(|l| l.contains("w25sr drp snt="))
            .unwrap_or("");
        assert_eq!(sfield(drp, "snt="), 1, "drp send rc != 1");
        assert_eq!(sfield(drp, "rc="), 1, "drp recvmsg rc != 1");
        assert_eq!(field(drp, "cl="), 0, "level-gate wrote control bytes");
        assert_eq!(field(drp, "cmsg="), 0, "level-gate installed a cmsg");
        assert_eq!(field(drp, " ok="), 1, "drp stage verdict != 1");
        // trn: recvmsg with no control buffer reports
        // MSG_CTRUNC (0x8) verbatim in msg_flags.
        let trn = log
            .lines()
            .find(|l| l.contains("w25sr trn rc="))
            .unwrap_or("");
        assert_eq!(sfield(trn, "rc="), 1, "trn recvmsg rc != 1");
        assert_eq!(field(trn, "fl="), 8, "MSG_CTRUNC flag not reported");
        assert_eq!(field(trn, " ok="), 1, "trn stage verdict != 1");
        // bad: a SOL_SOCKET cmsg of unknown type refuses the
        // whole sendmsg -EINVAL verbatim.
        let bad = log
            .lines()
            .find(|l| l.contains("w25sr bad rc="))
            .unwrap_or("");
        assert_eq!(sfield(bad, "rc="), -22, "unknown-type cmsg != -EINVAL");
        assert_eq!(field(bad, " ok="), 1, "bad stage verdict != 1");
        // cls: every descriptor the persona still owns closed
        // rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25sr cls n="))
            .unwrap_or("");
        assert_eq!(field(cls, "n="), 16, "cls did not close 16 fds");
        assert_eq!(field(cls, "cl="), 0, "close failure count != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 7 sendmsg doors (snd, tfd, nxh,
        // cex, drp, trn, bad), 6 recvmsg doors (rcv, tfd, nxh,
        // cex, drp, trn), 6 fds installed on this side (rcv,
        // tfd x2, nxh x2, cex).
        let cnt = log
            .lines()
            .find(|l| l.contains("w25sr cnt sm="))
            .unwrap_or("");
        assert_eq!(field(cnt, "sm="), 7, "cnt sm ledger != 7");
        assert_eq!(field(cnt, "rm="), 6, "cnt rm ledger != 6");
        assert_eq!(field(cnt, "rf="), 6, "cnt rf ledger != 6");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25sr all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "sp=", "fdp=", "snd=", "rcv=", "off=", "clf=", "tfd=", "nxh=", "cex=", "drp=",
            "trn=", "bad=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < sp < fdp < snd < rcv < off < clf < tfd < nxh
        // < cex < drp < trn < bad < cls < cnt < all < census.
        let ini = log.find("w25sr ini pid=").unwrap();
        let spp = log.find("w25sr sp a=").unwrap();
        let fdpp = log.find("w25sr fdp fd=").unwrap();
        let sndp = log.find("w25sr snd rc=").unwrap();
        let rcvp = log.find("w25sr rcv rc=").unwrap();
        let offp = log.find("w25sr off pre=Lin dat=").unwrap();
        let clfp = log.find("w25sr clf cl=").unwrap();
        let tfdp = log.find("w25sr tfd rc=").unwrap();
        let nxhp = log.find("w25sr nxh snt=").unwrap();
        let cexp = log.find("w25sr cex rc=").unwrap();
        let drpp = log.find("w25sr drp snt=").unwrap();
        let trnp = log.find("w25sr trn rc=").unwrap();
        let badp = log.find("w25sr bad rc=").unwrap();
        let clsp = log.find("w25sr cls n=").unwrap();
        let cntp = log.find("w25sr cnt sm=").unwrap();
        let al = log.find("w25sr all ini=").unwrap();
        let cen = log.find("w25sr done: ini=").unwrap();
        assert!(
            ini < spp
                && spp < fdpp
                && fdpp < sndp
                && sndp < rcvp
                && rcvp < offp
                && offp < clfp
                && clfp < tfdp
                && tfdp < nxhp
                && nxhp < cexp
                && cexp < drpp
                && drpp < trnp
                && trnp < badp
                && badp < clsp
                && clsp < cntp
                && cntp < al
                && al < cen,
            "scm-rights chain wire order wrong"
        );
    }

    /// The `w25sr done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire, zero refusal doors fired. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sr done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "sp=", "fdp=", "snd=", "rcv=", "off=", "clf=", "tfd=", "nxh=", "cex=", "drp=",
            "trn=", "bad=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // bnd is the refusal-door count: zero on a healthy run
        // -- every measured bound was answered, none refused.
        assert_eq!(field(line, "bnd="), 0, "census bnd != 0");
        // The sm/rm/rf ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 7 sendmsg doors,
        // 6 recvmsg doors, 6 fds installed.
        assert_eq!(field(line, "sm="), 7, "census sm != 7");
        assert_eq!(field(line, "rm="), 6, "census rm != 6");
        assert_eq!(field(line, "rf="), 6, "census rf != 6");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25sr ini ",
            "w25sr sp ",
            "w25sr fdp ",
            "w25sr snd ",
            "w25sr rcv ",
            "w25sr off ",
            "w25sr clf ",
            "w25sr tfd ",
            "w25sr nxh ",
            "w25sr cex ",
            "w25sr drp ",
            "w25sr trn ",
            "w25sr bad ",
            "w25sr cls ",
            "w25sr cnt ",
            "w25sr all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the seventeen
    /// w25sr arms + the sm/rm/rf ledger parses + `w25sr done`
    /// print grew the union ELF's first LOAD one page over the
    /// w25-userfaultfd heal tip; the lane's provenance entry
    /// records the measure verbatim in the loader's own chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal superseded by the
        // w25-mremap union re-aim (4067 -> 4068 -> 4069 after
        // the w25-madvise union); the lane + integrator clauses
        // are preserved verbatim upstream.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-scm-rights",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1702): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The lane-tip measure (160 PT_LOAD = demand 177, limit
        // 4064 -> 4065) is verbatim in the lane clause; the
        // integrator union supersession on top of the
        // w25-itimer union re-measured one more page (162
        // PT_LOAD = demand 179, limit 4066 -> 4067) -- both
        // clauses ride the chain.
        assert!(
            loader.contains("160 PT_LOAD pages (134+15+11) = demand 177"),
            "lane-tip re-measure clause missing"
        );
        assert!(
            loader.contains("162 PT_LOAD pages (135+16+11) = demand 179"),
            "integrator union re-measure clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-scm-rights",
            "socketpair",
            "sendmsg",
            "recvmsg",
            "SCM_RIGHTS",
            "SOCK_DGRAM",
            "MSG_CMSG_CLOEXEC",
            "MSG_CTRUNC",
            "EINVAL",
            "w25sr all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-scm-rights",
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
            tracker.contains("| w25-scm-rights |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_scm_rights\"",
            "\"| w25-scm-rights |\"",
            "pub mod r_w25_scm_rights;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-scm-rights/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_scm_rights;"));
        assert!(successor_admits("| w25-scm-rights |"));
    }
}
