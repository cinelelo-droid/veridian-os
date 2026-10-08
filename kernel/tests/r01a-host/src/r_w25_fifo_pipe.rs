//! Lane `w25-fifo-pipe`: host pins for the guest's FIFO
//! (named pipe) path proven end to end for the first time as
//! a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the anonymous-pipe-adjacent semantics by
//! socketpair (w25-unix-socket: the AF_UNIX bidirectional +
//! SCM_RIGHTS chain -- no filesystem namespace is touched) and
//! the mounted-ext2 path (w25-mount-fs read-only mount +
//! readdir/read; w25-fileio-persist file write + cross-reset
//! persistence). The FIFO path -- mknod creating a S_IFIFO
//! node on a mounted filesystem, the open-order rendezvous
//! (O_RDONLY blocks until a writer arrives), O_NONBLOCK's
//! -EAGAIN (not EOF) on an empty fifo that HAS a writer,
//! poll() posting POLLIN when the write lands -- was never
//! exercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox) mounts
//! `/dev/vda1` (the byte-deterministic authored ext2 image
//! riding as the `disk.img` cpio member, staged into the
//! virtio_blk model's private frames) RW on /tmp, mknods
//! `/tmp/w25fp` + `/tmp/w25fq` S_IFIFO|0644, stats both as
//! S_IFIFO, forks: the child marks `orw` then blocks inside
//! open(fifo1, O_RDONLY) -- the parent's /proc/<pid>/stat
//! sample reads state S -- the parent's O_WRONLY open wakes
//! it, "W25FP-A2B" crosses parent->child byte-exact, the
//! parent opens fifo2 O_RDONLY|O_NONBLOCK, the child's
//! O_WRONLY open on fifo2 (reader already held) is followed
//! by the parent's -EAGAIN read on the writer-present empty
//! fifo, the child's "W25FP-B2A" write is what poll reports
//! as POLLIN, read drains it byte-exact, the child exits 7
//! and is wait4'd. Every stage field is a recorded event --
//! a stubbed leg changes a printed field or drops its mark,
//! which the census counts. The leg's new `w25fp done`
//! census counts the twenty stage markers (fifteen `w25fp`
//! parent + five `w25fc` child).
//!
//! Namespace note: the `w25fp-`-dash marks and the earlier
//! `w25fp done: img=` census belong to w25-fileio-persist;
//! this lane's space-form `w25fp <stage>` needles never match
//! its lines and this census prints strictly after it (the
//! first-occurrence pins hold both ways).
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
    const INIT_C: &str = "tools/linux-guest/src/w25-fifo-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fifo-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fifo-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FIFO_PIPE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-11).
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
    /// the THR-line arm AND the tail-flush mirror, each
    /// counting site on the abort-capable stages carrying the
    /// fail-mark exclusion, and the `w25fp done` census print
    /// naming every counter -- printing after
    /// w25-fileio-persist's own `w25fp done: img=` line.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fp_ini",
            "let mut w25fp_pw",
            "let mut w25fp_mntr",
            "let mut w25fp_mkn",
            "let mut w25fp_stt",
            "let mut w25fp_frk",
            "let mut w25fp_chk",
            "let mut w25fp_opw",
            "let mut w25fp_wrr",
            "let mut w25fp_nbr",
            "let mut w25fp_nbb",
            "let mut w25fp_pol",
            "let mut w25fp_b2a",
            "let mut w25fp_rep",
            "let mut w25fp_all",
            "let mut w25fc_orw",
            "let mut w25fc_ord",
            "let mut w25fc_rdd",
            "let mut w25fc_o2w",
            "let mut w25fc_w2r",
            "contains(\"w25fp init \")",
            "contains(\"w25fp pw \")",
            "contains(\"w25fp mnt \")",
            "contains(\"w25fp mkn \")",
            "contains(\"w25fp stt \")",
            "contains(\"w25fp frk \")",
            "contains(\"w25fp chk \")",
            "contains(\"w25fp opw \")",
            "contains(\"w25fp wrr \")",
            "contains(\"w25fp nbr \")",
            "contains(\"w25fp nbb \")",
            "contains(\"w25fp pol \")",
            "contains(\"w25fp b2a \")",
            "contains(\"w25fp rep \")",
            "contains(\"w25fp all \")",
            "contains(\"w25fc orw\")",
            "contains(\"w25fc ord \")",
            "contains(\"w25fc rdd \")",
            "contains(\"w25fc o2w \")",
            "contains(\"w25fc w2r \")",
            "w25fp done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fp_ini += 1",
            "w25fp_pw += 1",
            "w25fp_mntr += 1",
            "w25fp_mkn += 1",
            "w25fp_stt += 1",
            "w25fp_frk += 1",
            "w25fp_chk += 1",
            "w25fp_opw += 1",
            "w25fp_wrr += 1",
            "w25fp_nbr += 1",
            "w25fp_nbb += 1",
            "w25fp_pol += 1",
            "w25fp_b2a += 1",
            "w25fp_rep += 1",
            "w25fp_all += 1",
            "w25fc_orw += 1",
            "w25fc_ord += 1",
            "w25fc_rdd += 1",
            "w25fc_o2w += 1",
            "w25fc_w2r += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `mnt fail`/`opw fail`
        // line can never count as its stage.
        for fail in [
            "pw fail", "mnt fail", "mkn fail", "stt fail", "frk fail", "opw fail", "nbr fail",
        ] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // This lane's census prints strictly after the
        // w25-fileio-persist `w25fp done: img=` line.
        let fileio = leg.find("w25fp done: img=").unwrap();
        let mine = leg.find("w25fp done: ini=").unwrap();
        assert!(fileio < mine, "fifo census must print after fileio's");
    }

    /// The persona carries the FIFO chain the evidence flows
    /// through: RW ext2 mount -> mknod pair -> S_IFIFO stat ->
    /// fork -> child pre-open mark -> parent /proc stat sample
    /// -> writer open -> payload write -> child drain -> fifo2
    /// nonblocking open -> EAGAIN read -> poll -> B2A read ->
    /// reap -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
            "w25_mknod(\"/tmp/w25fp\", W25_S_IFIFO | 0644, 0)",
            "w25_mknod(\"/tmp/w25fq\", W25_S_IFIFO | 0644, 0)",
            "w25_stat(\"/tmp/w25fp\", &st1)",
            "w25_stat(\"/tmp/w25fq\", &st2)",
            "(st1.st_mode & W25_S_IFMT) == W25_S_IFIFO",
            "(st2.st_mode & W25_S_IFMT) == W25_S_IFIFO",
            "w25_fork()",
            "w25_open(\"/tmp/w25fp\", O_RDONLY, 0)",
            "w25_open(\"/tmp/w25fp\", O_WRONLY, 0)",
            "w25_write((int)ofd, \"W25FP-A2B\", 9)",
            "w25_open(\"/tmp/w25fq\", O_RDONLY | O_NONBLOCK, 0)",
            "w25_open(\"/tmp/w25fq\", O_WRONLY, 0)",
            "w25_write((int)fd, B2A, 9)",
            "w25_poll(&pfd, 1, 10000)",
            "nbb == -W25_EAGAIN",
            "w25_wait4(c, &st, 0)",
            "w25fp init pid=",
            "w25fp pw tries=",
            "w25fp mnt rc=",
            "w25fp mkn rc=",
            "w25fp stt m1=",
            "w25fp frk rc=",
            "w25fp chk st=",
            "w25fp opw fd=",
            "w25fp wrr n=",
            "w25fp nbr fd=",
            "w25fp nbb rc=",
            "w25fp pol pre=",
            "w25fp b2a n=",
            "w25fp rep rc=",
            "w25fp all pw=",
            "w25fc orw",
            "w25fc ord fd=",
            "w25fc rdd n=",
            "w25fc o2w fd=",
            "w25fc w2r n=",
        ] {
            assert!(init.contains(needle), "w25-fifo-init.c missing {needle}");
        }
        // The pipe go/ack serializer gates every child emission
        // behind a parent block -- the byte-interleave class the
        // w25-process-lifecycle lane's wire shows.
        for needle in ["w25_pipe(go)", "w25_pipe(ack)", "fp_proc_state"] {
            assert!(
                init.contains(needle),
                "serializer machinery missing {needle}"
            );
        }
        // The door carries the FIFO syscalls verbatim: mknod,
        // newstat, poll plus the shared layer's file/process
        // calls.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_newstat 4",
            "W25_SYS_poll    7",
            "W25_SYS_mknod   133",
            "W25_S_IFMT  00170000",
            "W25_S_IFIFO 0010000",
            "W25_POLLIN 0x0001",
            "W25_EAGAIN 11",
        ] {
            assert!(uart.contains(needle), "w25-fifo-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-fifo-init.c", "-nostdlib", "disk.img", "mke2fs"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: FIFO named-pipe e2e -- mknod S_IFIFO nodes on
    /// the RW-mounted ext2, the cross-process open/read/write
    /// rendezvous (child's blocking O_RDONLY open sampled as
    /// state S inside the open, woken by the parent's O_WRONLY),
    /// byte-exact A2B payload, the second fifo's O_RDONLY|
    /// O_NONBLOCK reader returning -EAGAIN (writer open, empty),
    /// poll() POLLIN when the B2A write lands, byte-exact B2A
    /// drain, exit-7 reap -- the aggregate and the census, with
    /// the wire order asserted.
    #[test]
    fn carrier_log_fifo_pipe_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fp init pid=1 ppid=0",
            "w25fp pw tries=",
            "w25fp mnt rc=0 dev=vda1 fstype=ext4",
            "w25fp mkn rc=0",
            "w25fp stt m1=",
            "w25fp frk rc=",
            "w25fc orw",
            "w25fp chk st=S",
            "w25fp opw fd=",
            "w25fp wrr n=9",
            "w25fc ord fd=",
            "w25fc rdd n=9 ok=1",
            "w25fp nbr fd=",
            "w25fc o2w fd=",
            "w25fp nbb rc=-11 ok=1",
            "w25fc w2r n=9",
            "w25fp pol pre=0 n=1 ev=1",
            "w25fp b2a n=9 ok=1",
            "w25fp rep rc=",
            "w25fp all pw=",
            "w25fp done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The rendezvous half: the child's `chk` sample shows
        // it state-S blocked inside the read-end open when the
        // parent's writer landed; the payload crossed 9 bytes
        // byte-exact (ok=1 on the child's drain verdict).
        let chk = log
            .lines()
            .find(|l| l.contains("w25fp chk st="))
            .unwrap_or("");
        assert!(chk.contains("st=S"), "child not S-blocked in open");
        let nbb = log
            .lines()
            .find(|l| l.contains("w25fp nbb rc="))
            .unwrap_or("");
        assert_eq!(sfield(nbb, "rc="), -11, "empty read != -EAGAIN");
        let pol = log
            .lines()
            .find(|l| l.contains("w25fp pol pre="))
            .unwrap_or("");
        assert_eq!(sfield(pol, "pre="), 0, "pre-poll found events");
        assert_eq!(field(pol, "n="), 1, "poll rc != 1");
        assert_eq!(field(pol, "ev="), 1, "poll revents lacks POLLIN");
        let rep = log
            .lines()
            .find(|l| l.contains("w25fp rep rc="))
            .unwrap_or("");
        assert_eq!(field(rep, "xst="), 7, "child exit != 7");
        // Wire order IS the causal proof:
        // init < pw < mnt < mkn < stt < frk < orw < chk < opw <
        // wrr < ord < rdd < nbr < o2w < nbb < pol < w2r < b2a <
        // rep < all < census. (`pol` precedes `w2r`: the child
        // emits its write mark only after the parent's pol mark
        // is flushed -- the COM1 interleave serializer.)
        let ini = log.find("w25fp init pid=").unwrap();
        let pw = log.find("w25fp pw tries=").unwrap();
        let mnt = log.find("w25fp mnt rc=").unwrap();
        let mkn = log.find("w25fp mkn rc=").unwrap();
        let stt = log.find("w25fp stt m1=").unwrap();
        let frk = log.find("w25fp frk rc=").unwrap();
        let orw = log.find("w25fc orw").unwrap();
        let chkp = log.find("w25fp chk st=").unwrap();
        let opw = log.find("w25fp opw fd=").unwrap();
        let wrr = log.find("w25fp wrr n=").unwrap();
        let ord = log.find("w25fc ord fd=").unwrap();
        let rdd = log.find("w25fc rdd n=").unwrap();
        let nbr = log.find("w25fp nbr fd=").unwrap();
        let o2w = log.find("w25fc o2w fd=").unwrap();
        let nbbp = log.find("w25fp nbb rc=").unwrap();
        let w2r = log.find("w25fc w2r n=").unwrap();
        let polp = log.find("w25fp pol pre=").unwrap();
        let b2a = log.find("w25fp b2a n=").unwrap();
        let rep2 = log.find("w25fp rep rc=").unwrap();
        let all = log.find("w25fp all pw=").unwrap();
        let cen = log.find("w25fp done: ini=").unwrap();
        assert!(
            ini < pw
                && pw < mnt
                && mnt < mkn
                && mkn < stt
                && stt < frk
                && frk < orw
                && orw < chkp
                && chkp < opw
                && opw < wrr
                && wrr < ord
                && ord < rdd
                && rdd < nbr
                && nbr < o2w
                && o2w < nbbp
                && nbbp < polp
                && polp < w2r
                && w2r < b2a
                && b2a < rep2
                && rep2 < all
                && all < cen,
            "fifo-pipe chain wire order wrong"
        );
    }

    /// The `w25fp done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on each side -- with the raw log's own marker
    /// counts agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fp done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "pw=", "mnt=", "mkn=", "stt=", "frk=", "chk=", "opw=", "wrr=", "nbr=", "nbb=",
            "pol=", "b2a=", "rep=", "all=", "orw=", "ord=", "rdd=", "o2w=", "w2r=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage per side.
        assert_eq!(find(&log, "w25fp init "), 1);
        assert_eq!(find(&log, "w25fp pw "), 1);
        assert_eq!(find(&log, "w25fp mnt "), 1);
        assert_eq!(find(&log, "w25fp mkn "), 1);
        assert_eq!(find(&log, "w25fp stt "), 1);
        assert_eq!(find(&log, "w25fp frk "), 1);
        assert_eq!(find(&log, "w25fp chk "), 1);
        assert_eq!(find(&log, "w25fp opw "), 1);
        assert_eq!(find(&log, "w25fp wrr "), 1);
        assert_eq!(find(&log, "w25fp nbr "), 1);
        assert_eq!(find(&log, "w25fp nbb "), 1);
        assert_eq!(find(&log, "w25fp pol "), 1);
        assert_eq!(find(&log, "w25fp b2a "), 1);
        assert_eq!(find(&log, "w25fp rep "), 1);
        assert_eq!(find(&log, "w25fp all "), 1);
        assert_eq!(find(&log, "w25fc orw"), 1);
        assert_eq!(find(&log, "w25fc ord "), 1);
        assert_eq!(find(&log, "w25fc rdd "), 1);
        assert_eq!(find(&log, "w25fc o2w "), 1);
        assert_eq!(find(&log, "w25fc w2r "), 1);
    }

    /// The stage_span re-aim this lane's census page demanded:
    /// re-measured on the FEATURED union ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on) -- the numbers live in the
    /// loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
            "Re-aim (w25-fifo-pipe union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
            "demand 153", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
            "3840..4096", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1668): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fifo-pipe",
            "S_IFIFO",
            "mknod",
            "O_NONBLOCK",
            "EAGAIN",
            "POLLIN",
            "W25FP-A2B",
            "W25FP-B2A",
            "w25fp all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fifo-pipe",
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
        assert!(tracker.contains("| w25-fifo-pipe |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fifo_pipe\"",
            "\"| w25-fifo-pipe |\"",
            "pub mod r_w25_fifo_pipe;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fifo-pipe/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fifo_pipe;"));
        assert!(successor_admits("| w25-fifo-pipe |"));
    }
}
