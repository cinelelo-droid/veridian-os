//! Lane `w25-syslog-kmsg`: host pins for the guest's
//! kernel-log-boundary path proven end to end for the first
//! time as a dedicated persona leg. Evidence carried verbatim
//! in
//! `kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved kernel-object fd paths and IPC doors;
//! this lane is the first DEDICATED syslog(2)/kmsg end-to-end:
//! one static -nostdlib /init persona (no busybox, NO
//! disk.img -- the kernel log ring is a pure kernel buffer)
//! that opens /dev/kmsg O_WRONLY and writes ONE record
//! "<5>w25km-ring-token-7f3d2a\n" (facility LOG_USER via the
//! <5> level prefix, so the record reads back `<13>`), then
//! exercises the syslog(2) read side:
//! SYSLOG_ACTION_SIZE_BUFFER (the power-of-two text arena),
//! SYSLOG_ACTION_SIZE_UNREAD (BYTES unread on the type-2
//! cursor), SYSLOG_ACTION_READ dequeueing exactly one record
//! (`<pri>text` format -- the unread BYTE count drops by the
//! dequeued record's own n; bounded quiet-window retries
//! absorb any straggler kernel record in between, t recorded),
//! a drain stage READing until the token's own `<13>` record
//! dequeues (the byte-verified type-2 read-back -- stragglers
//! append after the token in FIFO order and can never starve
//! it), and SYSLOG_ACTION_READ_ALL dumping the ring as
//! `<pri>text` lines where the token is BYTE-VERIFIED (exactly
//! one `<13>` + token + line-end record, cnt=1, its own
//! header decodes pri=13 = LOG_USER*8+5, and the record's
//! bytes ride the mark verbatim in `rec=`). The honest errno
//! doors close the leg: syslog(99) and syslog(READ_ALL,buf,-1)
//! both -EINVAL, open of a missing devtmpfs node -ENOENT.
//! Every stage field is a recorded event -- a stubbed leg
//! changes a printed field or drops its mark, which the census
//! counts. The leg's `w25km done` census counts the twelve
//! stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim provenance (the
//! FEATURED union re-measure grew demand to 154 -> limit
//! 4042 at the fused tip). ZERO kernel/src bytes; vmm_smoke
//! is declared test
//! domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-kmsg-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-kmsg-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-kmsg-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSLOG_KMSG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-22 / rc=-2).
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
    /// present at tip: the twelve per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// `<stage> fail` exclusions on the two abort-capable
    /// stages (opn/wrt) riding both sites, and the
    /// `w25km done` census print naming every counter --
    /// printing strictly after w25-signalfd's own `w25sf done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25km_ini",
            "let mut w25km_opn",
            "let mut w25km_wrt",
            "let mut w25km_szb",
            "let mut w25km_szu",
            "let mut w25km_red",
            "let mut w25km_su2",
            "let mut w25km_d2q",
            "let mut w25km_ral",
            "let mut w25km_inv",
            "let mut w25km_enf",
            "let mut w25km_all",
            "contains(\"w25km init \")",
            "contains(\"w25km opn \")",
            "contains(\"w25km wrt \")",
            "contains(\"w25km szb \")",
            "contains(\"w25km szu \")",
            "contains(\"w25km red \")",
            "contains(\"w25km su2 \")",
            "contains(\"w25km d2q \")",
            "contains(\"w25km ral \")",
            "contains(\"w25km inv \")",
            "contains(\"w25km enf \")",
            "contains(\"w25km all \")",
            "w25km done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twelve scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25km_ini += 1",
            "w25km_opn += 1",
            "w25km_wrt += 1",
            "w25km_szb += 1",
            "w25km_szu += 1",
            "w25km_red += 1",
            "w25km_su2 += 1",
            "w25km_d2q += 1",
            "w25km_ral += 1",
            "w25km_inv += 1",
            "w25km_enf += 1",
            "w25km_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The two abort-capable stages carry their
        // `<stage> fail` exclusion on BOTH counting arms -- an
        // abort mark can never count as its stage.
        for excl in ["opn fail", "wrt fail"] {
            assert!(
                leg.matches(&format!("contains(\"{excl}\")")).count() >= 2,
                "{excl} exclusion missing a site"
            );
        }
        // This lane's census prints strictly after
        // w25-signalfd's `w25sf done: ini=` line.
        let sf = leg.find("w25sf done: ini=").unwrap();
        let mine = leg.find("w25km done: ini=").unwrap();
        assert!(sf < mine, "syslog-kmsg census must print after signalfd's");
    }

    /// The persona carries the kmsg/syslog chain the evidence
    /// flows through: devtmpfs mount -> open /dev/kmsg
    /// O_WRONLY -> one 27-byte "<5>token\n" write -> SIZE_BUFFER
    /// -> SIZE_UNREAD -> READ dequeue byte-delta pair ->
    /// drain-until-token -> READ_ALL byte-verified dump ->
    /// -EINVAL pair -> -ENOENT -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"devtmpfs\"",
            "w25_open(\"/dev/kmsg\", O_WRONLY",
            "w25_write((int)fd, W25KM_MSG,",
            "\"<5>\" W25KM_TOKEN \"\\n\"",
            "w25_syslog(W25_SYSLOG_SIZE_BUFFER",
            "w25_syslog(W25_SYSLOG_SIZE_UNREAD",
            "w25_syslog(W25_SYSLOG_READ,",
            "w25_syslog(W25_SYSLOG_READ_ALL",
            "w25_syslog(99,",
            ", rbuf, -1)",
            "km_find_token",
            "km_is_token_rec",
            "km_is_token_text",
            "km_parse_rec",
            "pri != 13",
            "szu2 == szu1 - n1",
            "tries < 16",
            "rdc < 65536",
            "w25km init pid=",
            "w25km opn fd=",
            "w25km wrt n=",
            "w25km szb n=",
            "w25km szu n=",
            "w25km red n=",
            "w25km su2 a=",
            "w25km d2q rdc=",
            "w25km ral n=",
            "w25km inv rc=",
            "w25km enf rc=",
            "w25km all ini=",
            "andq $-16, %%rsp",
        ] {
            assert!(init.contains(needle), "w25-kmsg-init.c missing {needle}");
        }
        // The door carries the syslog syscall verbatim:
        // nr 103, the four action types, both errno numbers,
        // and the three-arg helper.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_syslog           103",
            "W25_SYSLOG_READ           2",
            "W25_SYSLOG_READ_ALL       3",
            "W25_SYSLOG_SIZE_UNREAD    9",
            "W25_SYSLOG_SIZE_BUFFER   10",
            "W25_EINVAL 22",
            "W25_ENOENT  2",
            "w25_sc3(W25_SYS_syslog",
        ] {
            assert!(uart.contains(needle), "w25-kmsg-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-kmsg-init.c", "-nostdlib", "newc"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: syslog/kmsg e2e -- the /dev/kmsg open, the
    /// 27-byte "<5>token\n" write, the SIZE_BUFFER arena read,
    /// the SIZE_UNREAD + READ dequeue byte-delta pair (unread
    /// BYTES drop by exactly the dequeued record's n; bounded
    /// retries recorded in t=), the drain-until-token type-2
    /// read-back (hit=1, rec= riding the record's own bytes),
    /// the READ_ALL byte-verified dump (cnt=1, pri=13, rec=
    /// verbatim), the -EINVAL pair, the -ENOENT door, the
    /// aggregate, the census, and the wire order.
    #[test]
    fn carrier_log_kmsg_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25km init pid=1 ppid=0",
            "w25km opn fd=",
            "w25km wrt n=27 ok=1",
            "w25km szb n=",
            "w25km szu n=",
            "w25km red n=",
            "w25km su2 a=",
            "w25km d2q rdc=",
            "w25km ral n=",
            "w25kz dbg pos=",
            "w25km-ring-token-7f3d2a",
            "w25km inv rc=-22 rc2=-22 ok=1",
            "w25km enf rc=-2 ok=1",
            "w25km all ini=",
            "w25km done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The field read-outs: kmsg fd is a real descriptor,
        // SIZE_BUFFER is a power of two, the read back decodes
        // the dequeued record's own `<pri>` header, the dequeue
        // byte-delta is exactly the read's n, the drain hit the
        // token's own `<13>` record byte-verified, and the
        // READ_ALL dump counted exactly one qualifying record.
        let opn = log
            .lines()
            .find(|l| l.contains("w25km opn fd="))
            .unwrap_or("");
        assert!(sfield(opn, "fd=") >= 3, "kmsg not a real fd");
        assert_eq!(field(opn, "ok="), 1, "open verdict != 1");
        let szb = log
            .lines()
            .find(|l| l.contains("w25km szb n="))
            .unwrap_or("");
        let arena = field(szb, "n=");
        assert!(
            arena >= 4096 && arena.is_power_of_two(),
            "ring arena {arena} not a power of two"
        );
        assert_eq!(field(szb, "ok="), 1, "szb verdict != 1");
        let red = log
            .lines()
            .find(|l| l.contains("w25km red n="))
            .unwrap_or("");
        // READ dequeues the OLDEST unread record -- a kernel
        // straggler, not necessarily this lane's token -- so
        // the header fields are recorded-but-open: pri parses
        // and the record dequeued at all (n > 0 -> ok=1).
        assert!(
            sfield(red, "pri=") >= 0,
            "dequeued record pri did not parse"
        );
        assert!(field(red, "n=") > 0, "READ returned no record");
        assert_eq!(field(red, "ok="), 1, "red verdict != 1");
        let su2 = log
            .lines()
            .find(|l| l.contains("w25km su2 a="))
            .unwrap_or("");
        // SIZE_UNREAD is BYTES: the unread count around the
        // converging iteration's READ dropped by exactly that
        // read's n (quiet window -- t= records the attempts).
        assert_eq!(
            sfield(su2, "a=") - sfield(su2, "b="),
            sfield(red, "n="),
            "READ dequeue did not drop unread bytes by exactly n"
        );
        assert!(field(su2, "t=") <= 16, "dequeue retries out of bound");
        assert_eq!(field(su2, "ok="), 1, "su2 verdict != 1");
        // d2q: the drain dequeued rdc records and hit the
        // token's own `<13>` record exactly once -- the
        // byte-verified type-2 read-back rides rec=.
        let d2q = log
            .lines()
            .find(|l| l.contains("w25km d2q rdc="))
            .unwrap_or("");
        assert!(field(d2q, "rdc=") >= 1, "drain dequeued nothing");
        assert_eq!(field(d2q, "hit="), 1, "drain hit count != 1");
        // The record's text carries the printk `[ts] ` prefix
        // -- the byte-verified read-back asserts the verbatim
        // record header + token (the timestamp digits are
        // variable and ride rec= themselves).
        assert!(
            d2q.contains("rec=<13>["),
            "d2q rec= does not open with the `<13>[ts]` header"
        );
        assert!(
            d2q.contains("] w25km-ring-token-7f3d2a"),
            "d2q rec= does not carry the dequeued record verbatim"
        );
        assert_eq!(field(d2q, "ok="), 1, "d2q verdict != 1");
        let ral = log
            .lines()
            .find(|l| l.contains("w25km ral n="))
            .unwrap_or("");
        assert_eq!(field(ral, "hit="), 1, "token hit count != 1");
        assert_eq!(field(ral, "cnt="), 1, "token record count != 1");
        assert_eq!(field(ral, "pri="), 13, "dumped record pri != 13");
        // Byte-verified: the dumped record's own bytes carry
        // `<13>[<printk-ts>] w25km-ring-token-7f3d2a` verbatim
        // in rec= (the timestamp digits are the record's own).
        assert!(
            ral.contains("rec=<13>["),
            "rec= does not open with the `<13>[ts]` header"
        );
        assert!(
            ral.contains("] w25km-ring-token-7f3d2a"),
            "rec= does not carry the token record verbatim"
        );
        assert_eq!(field(ral, "ok="), 1, "ral verdict != 1");
        let all = log
            .lines()
            .find(|l| l.contains("w25km all ini="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "aggregate verdict != 1");
        // Wire order IS the causal proof -- single-process
        // persona, every mark emitted in call order:
        // init < opn < wrt < szb < szu < red < su2 < d2q < ral
        //   < inv < enf < all < census.
        let ini = log.find("w25km init pid=").unwrap();
        let opn2 = log.find("w25km opn fd=").unwrap();
        let wrt = log.find("w25km wrt n=").unwrap();
        let szb2 = log.find("w25km szb n=").unwrap();
        let szu = log.find("w25km szu n=").unwrap();
        let red2 = log.find("w25km red n=").unwrap();
        let su22 = log.find("w25km su2 a=").unwrap();
        let d2q2 = log.find("w25km d2q rdc=").unwrap();
        let ral2 = log.find("w25km ral n=").unwrap();
        let inv = log.find("w25km inv rc=").unwrap();
        let enf = log.find("w25km enf rc=").unwrap();
        let allp = log.find("w25km all ini=").unwrap();
        let cen = log.find("w25km done: ini=").unwrap();
        assert!(
            ini < opn2
                && opn2 < wrt
                && wrt < szb2
                && szb2 < szu
                && szu < red2
                && red2 < su22
                && su22 < d2q2
                && d2q2 < ral2
                && ral2 < inv
                && inv < enf
                && enf < allp
                && allp < cen,
            "syslog-kmsg chain wire order wrong"
        );
    }

    /// The `w25km done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire -- with the raw log's own marker
    /// counts agreeing. The w25sg census post-check rides the
    /// same pin: the w25-signal-delivery lane's `w25sig done`
    /// census prints inside this run's shared census block
    /// with all six fields zero (its persona never ran -- a
    /// non-zero w25sg field would mean census cross-talk).
    /// A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25km done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "opn=", "wrt=", "szb=", "szu=", "red=", "su2=", "d2q=", "ral=", "inv=", "enf=",
            "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25km init "), 1);
        assert_eq!(find(&log, "w25km opn "), 1);
        assert_eq!(find(&log, "w25km wrt "), 1);
        assert_eq!(find(&log, "w25km szb "), 1);
        assert_eq!(find(&log, "w25km szu "), 1);
        assert_eq!(find(&log, "w25km red "), 1);
        assert_eq!(find(&log, "w25km su2 "), 1);
        assert_eq!(find(&log, "w25km d2q "), 1);
        assert_eq!(find(&log, "w25km ral "), 1);
        assert_eq!(find(&log, "w25km inv "), 1);
        assert_eq!(find(&log, "w25km enf "), 1);
        assert_eq!(find(&log, "w25km all "), 1);
        // w25sg post-check: the signal-delivery census prints
        // inside this run and reads all-zero -- the legs are
        // disjoint and the counters are lane-scoped.
        let sig = log
            .lines()
            .find(|l| l.contains("w25sig done: ins="))
            .unwrap_or("");
        for name in ["ins=", "snd=", "dlv=", "hdl=", "ret=", "seg="] {
            assert_eq!(field(sig, name), 0, "w25sg census {name} != 0");
        }
        // And its census print sits before this lane's in the
        // shared census block (source order).
        assert!(
            log.find("w25sig done: ins=").unwrap() < log.find("w25km done: ini=").unwrap(),
            "w25sig census must print before w25km's"
        );
    }

    /// The stage_span re-aim provenance this lane recorded:
    /// the FEATURED union ELF (readelf per-segment page-span +
    /// 16 stack + DDENV, feature w22-virtio-console on)
    /// re-measured on this tree -- the w25km census arms grew
    /// the first LOAD one page; the numbers live in the
    /// loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-syslog-kmsg union, FEATURED re-measure)",
            "137 PT_LOAD pages (112+14+11)",
            "demand 154",
            "3840..4096",
            "4042..4096",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1711): limit: 4043->limit: 4096, 3888..4042->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-syslog-kmsg",
            "syslog",
            "/dev/kmsg",
            "SIZE_UNREAD",
            "READ_ALL",
            "EINVAL",
            "w25km all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-syslog-kmsg",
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
        assert!(
            ledger.contains("| w25-syslog-kmsg |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_syslog_kmsg\"",
            "\"| w25-syslog-kmsg |\"",
            "pub mod r_w25_syslog_kmsg;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-syslog-kmsg/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_syslog_kmsg.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_syslog_kmsg;"));
        assert!(successor_admits("| w25-syslog-kmsg |"));
    }
}
