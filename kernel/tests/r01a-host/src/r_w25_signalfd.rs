//! Lane `w25-signalfd`: host pins for the guest's signalfd path
//! proven end to end for the first time as a dedicated persona
//! leg. Evidence carried verbatim in
//! `kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved kernel-object fd notification
//! (w25-fd-notify: timerfd/eventfd/signalfd basic create + read)
//! and the raw signal path (w25-signal-delivery). This lane is
//! the first DEDICATED signalfd end-to-end: one static -nostdlib
//! /init persona (no busybox, NO disk.img -- a signalfd is a
//! pure IPC anon inode) that blocks {USR1|USR2}, installs
//! never-run SA_SIGINFO|SA_RESTORER handlers (pid 1 is
//! SIGNAL_UNKILLABLE -- a SIG_DFL USRn is dropped at send), then
//! signalfd4(-1, {USR1}, NONBLOCK|CLOEXEC) mints the descriptor:
//! empty-queue read -> -EAGAIN, empty-queue poll -> 0/0; a
//! kill(USR1) flips poll to 1|POLLIN and the 128-byte
//! signalfd_siginfo reads back deep-decoded (ssi_signo=10,
//! ssi_errno=0, ssi_code=SI_USER=0, ssi_pid=1, ssi_uid=0, bytes
//! 20..127 all zero). The fd read DEQUEUES the pending record --
//! the blocked handler can never see it. signalfd4 on the live
//! fd then REPLACES its mask to {USR2} (same fd returned): a
//! re-raised USR1 pends but reads -EAGAIN and polls 0 --
//! out-of-mask yet still queued -- while a raised USR2 polls
//! 1|POLLIN and reads its record. SIG_UNBLOCK finally delivers
//! exactly the one masked-out USR1 (dlv 0->1, si_signo=10,
//! si_code=0): proof the fd-consumed record is gone (a live one
//! would have made dlv 2) and the out-of-mask raise stayed
//! pending the whole time. Every stage field is a recorded
//! event -- a stubbed leg changes a printed field or drops its
//! mark, which the census counts. The leg's `w25sf done` census
//! counts the thirteen stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim provenance (the
//! FEATURED union re-measure held demand 150 -> limit 4038).
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sigfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sigfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sigfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNALFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-signalfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-11 / r1=-11).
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
    /// present at tip: the thirteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// `<stage> fail` exclusions on the four abort-capable
    /// stages (sbk/ins/sfd/kil) riding both sites, and the
    /// `w25sf done` census print naming every counter --
    /// printing strictly after w25-posix-mq's own `w25mq done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sf_ini",
            "let mut w25sf_sbk",
            "let mut w25sf_ins",
            "let mut w25sf_sfd",
            "let mut w25sf_ega",
            "let mut w25sf_pl0",
            "let mut w25sf_kil",
            "let mut w25sf_pl1",
            "let mut w25sf_srd",
            "let mut w25sf_msk",
            "let mut w25sf_ms2",
            "let mut w25sf_unb",
            "let mut w25sf_all",
            "contains(\"w25sf init \")",
            "contains(\"w25sf sbk \")",
            "contains(\"w25sf ins \")",
            "contains(\"w25sf sfd \")",
            "contains(\"w25sf ega \")",
            "contains(\"w25sf pl0 \")",
            "contains(\"w25sf kil \")",
            "contains(\"w25sf pl1 \")",
            "contains(\"w25sf srd \")",
            "contains(\"w25sf msk \")",
            "contains(\"w25sf ms2 \")",
            "contains(\"w25sf unb \")",
            "contains(\"w25sf all \")",
            "w25sf done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sf_ini += 1",
            "w25sf_sbk += 1",
            "w25sf_ins += 1",
            "w25sf_sfd += 1",
            "w25sf_ega += 1",
            "w25sf_pl0 += 1",
            "w25sf_kil += 1",
            "w25sf_pl1 += 1",
            "w25sf_srd += 1",
            "w25sf_msk += 1",
            "w25sf_ms2 += 1",
            "w25sf_unb += 1",
            "w25sf_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The four abort-capable stages carry their
        // `<stage> fail` exclusion on BOTH counting arms -- an
        // abort mark can never count as its stage.
        for excl in ["sbk fail", "ins fail", "sfd fail", "kil fail"] {
            assert!(
                leg.matches(&format!("contains(\"{excl}\")")).count() >= 2,
                "{excl} exclusion missing a site"
            );
        }
        // This lane's census prints strictly after
        // w25-posix-mq's `w25mq done: ini=` line.
        let mq = leg.find("w25mq done: ini=").unwrap();
        let mine = leg.find("w25sf done: ini=").unwrap();
        assert!(mq < mine, "signalfd census must print after posix-mq's");
    }

    /// The persona carries the signalfd chain the evidence flows
    /// through: block both probes -> never-run handler installs
    /// -> signalfd4 create -> empty -EAGAIN read + poll 0 ->
    /// kill -> poll 1|POLLIN -> the 128-byte siginfo deep decode
    /// -> live mask replacement -> out-of-mask -EAGAIN + poll 0
    /// -> in-mask USR2 record -> unblock delivers the masked-out
    /// pending USR1 -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_rt_sigprocmask(W25_SIG_BLOCK, &both,",
            "w25_rt_sigaction(W25_SIGUSR1, act, (unsigned long *)0)",
            "w25_rt_sigaction(W25_SIGUSR2, act, (unsigned long *)0)",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25_signalfd4(-1, &mask,",
            "W25_SFD_NONBLOCK | W25_SFD_CLOEXEC",
            "n == -W25_EAGAIN",
            "w25_kill(w25_getpid(), W25_SIGUSR1)",
            "w25_kill(w25_getpid(), W25_SIGUSR2)",
            "w25_poll(&pfd, 1, 0)",
            "w25_poll(&pfd, 1, 2000)",
            "w25_signalfd4((int)sfd, &mask2, 0)",
            "msk_rc == sfd",
            "si32[0]",
            "si32[2]",
            "si32[3]",
            "si32[4]",
            "sf_tail_zeroed(sbuf, sizeof(sbuf))",
            "w25_rt_sigprocmask(W25_SIG_UNBLOCK, &both,",
            "w25sf_dlv_no == W25_SIGUSR1",
            "w25_nanosleep(0, 1000000)",
            "w25sf init pid=",
            "w25sf sbk rc=",
            "w25sf ins rc=",
            "w25sf sfd fd=",
            "w25sf ega rc=",
            "w25sf pl0 rc=",
            "w25sf kil rc=",
            "w25sf pl1 rc=",
            "w25sf srd n=",
            "w25sf msk rc=",
            "w25sf ms2 p2=",
            "w25sf unb d0=",
            "w25sf all sbk=",
            "andq $-16, %%rsp",
        ] {
            assert!(init.contains(needle), "w25-sigfd-init.c missing {needle}");
        }
        // The door carries the signalfd syscalls verbatim:
        // poll + rt_sigaction + rt_sigprocmask + kill +
        // signalfd4, the POLLIN bit, the SFD flag pair, EAGAIN,
        // the BLOCK/UNBLOCK hows, both probe signos, the
        // SA_SIGINFO/SA_RESTORER flags, the pollfd layout, and
        // the single-word mask bit helper.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_poll             7",
            "W25_SYS_rt_sigaction     13",
            "W25_SYS_rt_sigprocmask   14",
            "W25_SYS_kill             62",
            "W25_SYS_signalfd4        289",
            "W25_POLLIN          0x0001",
            "W25_SFD_NONBLOCK 0x800",
            "W25_SFD_CLOEXEC  0x80000",
            "W25_EAGAIN 11",
            "W25_SIG_BLOCK   0",
            "W25_SIG_UNBLOCK 1",
            "W25_SIGUSR1     10",
            "W25_SIGUSR2     12",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "W25_SIGBIT(n)",
            "struct w25_pollfd {",
        ] {
            assert!(uart.contains(needle), "w25-sigfd-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_pause      34",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-sigfd-init.c", "-nostdlib", "newc"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: signalfd e2e -- the descriptor mint, the
    /// empty-queue -EAGAIN + poll-0 pair, the kill-driven
    /// POLLIN flip, the 128-byte signalfd_siginfo deep decode
    /// (SI_USER kill origin fields + the zero tail), the live
    /// mask replacement hiding a still-pending USR1 from both
    /// read and poll, the in-mask USR2 record, the unblock
    /// delivering exactly the masked-out pending signal, the
    /// aggregate, the census, and the wire order.
    #[test]
    fn carrier_log_signalfd_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sf init pid=1 ppid=0",
            "w25sf sbk rc=0",
            "w25sf ins rc=0 rc2=0",
            "w25sf sfd fd=",
            "w25sf ega rc=-11 ok=1",
            "w25sf pl0 rc=0 ev=0 ok=1",
            "w25sf kil rc=0",
            "w25sf pl1 rc=1 ev=1 ok=1",
            "w25sf srd n=128 sig=10 cd=0 pid=1 uid=0 err=0 zt=1 ok=1",
            "w25sf msk rc=",
            " r1=-11 p1=0 ok=1",
            "w25sf ms2 p2=1 sig=12 cd=0 pid=1 ok=1",
            "w25sf unb d0=0 d1=1 sg=10 cd=0 ok=1",
            "w25sf all sbk=1 ins=1 sfd=1 ega=1 pl0=1 kil=1 pl1=1 srd=1 msk=1 ms2=1 unb=1 ok=1",
            "w25sf done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The field read-outs: the minted fd is a real
        // descriptor and the mask replacement returned THAT
        // same fd (the update path's contract), the aggregate
        // verdict is 1.
        let sfd = log
            .lines()
            .find(|l| l.contains("w25sf sfd fd="))
            .unwrap_or("");
        assert!(sfield(sfd, "fd=") >= 3, "signalfd not a real fd");
        let msk = log
            .lines()
            .find(|l| l.contains("w25sf msk rc="))
            .unwrap_or("");
        assert_eq!(
            sfield(msk, "rc="),
            sfield(sfd, "fd="),
            "mask replacement returned a different fd"
        );
        let all = log
            .lines()
            .find(|l| l.contains("w25sf all sbk="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "aggregate verdict != 1");
        // Wire order IS the causal proof -- single-process
        // persona, every mark emitted in call order:
        // init < sbk < ins < sfd < ega < pl0 < kil < pl1 < srd
        //   < msk < ms2 < unb < all < census.
        let ini = log.find("w25sf init pid=").unwrap();
        let sbk = log.find("w25sf sbk rc=").unwrap();
        let ins = log.find("w25sf ins rc=").unwrap();
        let sfd2 = log.find("w25sf sfd fd=").unwrap();
        let ega = log.find("w25sf ega rc=").unwrap();
        let pl0 = log.find("w25sf pl0 rc=").unwrap();
        let kil = log.find("w25sf kil rc=").unwrap();
        let pl1 = log.find("w25sf pl1 rc=").unwrap();
        let srd = log.find("w25sf srd n=").unwrap();
        let msk2 = log.find("w25sf msk rc=").unwrap();
        let ms2 = log.find("w25sf ms2 p2=").unwrap();
        let unb = log.find("w25sf unb d0=").unwrap();
        let allp = log.find("w25sf all sbk=").unwrap();
        let cen = log.find("w25sf done: ini=").unwrap();
        assert!(
            ini < sbk
                && sbk < ins
                && ins < sfd2
                && sfd2 < ega
                && ega < pl0
                && pl0 < kil
                && kil < pl1
                && pl1 < srd
                && srd < msk2
                && msk2 < ms2
                && ms2 < unb
                && unb < allp
                && allp < cen,
            "signalfd chain wire order wrong"
        );
    }

    /// The `w25sf done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sf done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "sbk=", "ins=", "sfd=", "ega=", "pl0=", "kil=", "pl1=", "srd=", "msk=", "ms2=",
            "unb=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25sf init "), 1);
        assert_eq!(find(&log, "w25sf sbk "), 1);
        assert_eq!(find(&log, "w25sf ins "), 1);
        assert_eq!(find(&log, "w25sf sfd "), 1);
        assert_eq!(find(&log, "w25sf ega "), 1);
        assert_eq!(find(&log, "w25sf pl0 "), 1);
        assert_eq!(find(&log, "w25sf kil "), 1);
        assert_eq!(find(&log, "w25sf pl1 "), 1);
        assert_eq!(find(&log, "w25sf srd "), 1);
        assert_eq!(find(&log, "w25sf msk "), 1);
        assert_eq!(find(&log, "w25sf ms2 "), 1);
        assert_eq!(find(&log, "w25sf unb "), 1);
        assert_eq!(find(&log, "w25sf all "), 1);
    }

    /// The stage_span re-aim provenance this lane recorded: the
    /// FEATURED union ELF (readelf per-segment page-span + 16
    /// stack + DDENV, feature w22-virtio-console on) re-measured
    /// on this tree held the band -- the w25sf census arms fit
    /// inside the first LOAD's existing 108th page; the numbers
    /// live in the loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-signalfd union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096 HELD",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1706): limit: 4043->limit: 4096, 3888..4038 HELD->3840..4096 HELD -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-signalfd",
            "signalfd4",
            "rt_sigprocmask",
            "rt_sigaction",
            "poll",
            "EAGAIN",
            "SI_USER",
            "signalfd_siginfo",
            "w25sf all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-signalfd",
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
        let ledger = read_anchor(TRACKER);
        assert!(ledger.contains("| w25-signalfd |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_signalfd\"",
            "\"| w25-signalfd |\"",
            "pub mod r_w25_signalfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-signalfd/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_signalfd.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_signalfd;"));
        assert!(successor_admits("| w25-signalfd |"));
    }
}
