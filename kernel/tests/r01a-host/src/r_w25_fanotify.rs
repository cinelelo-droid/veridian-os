//! Lane `w25-fanotify`: host pins for the guest's fanotify path
//! proven end to end for the first time as a dedicated persona
//! path. Evidence carried verbatim in
//! `kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved kernel-object fd notification
//! (w25-fd-notify: timerfd/eventfd/signalfd on a dedicated poll),
//! readiness multiplexing (w25-epoll), and inotify's filesystem
//! namespace watch (w25-inotify: packed inotify_event records off
//! an inode's watch list) -- no fanotify door. This lane's
//! persona (one static binary packed as a standalone initramfs,
//! -nostdlib, no busybox) runs the fanotify chain as pid 1:
//! `fanotify_init(FAN_CLASS_NOTIF|FAN_NONBLOCK, O_RDONLY)` mints
//! the instance fd (a refusal records verbatim and tries
//! FAN_CLASS_CONTENT before the honest abort), the -ENOENT bound
//! on a mark for a path that does not exist, the -EINVAL bound
//! on FAN_MARK_MOUNT|FAN_MARK_FILESYSTEM together (two mark
//! types is an invalid flag combination), then the real
//! FAN_MARK_ADD mark on `/tmpfile` (a tmpfs inode on the
//! initramfs rootfs -- no mount leg, no disk.img member) under
//! mask 0x1b = ACCESS|MODIFY|CLOSE. A write+close drains to
//! FAN_MODIFY|FAN_CLOSE_WRITE and a read+close to FAN_ACCESS|
//! FAN_CLOSE_NOWRITE, each record verified as a real packed
//! `fanotify_event_metadata` (event_len/metadata_len/vers/fd/pid
//! fields printed verbatim). The FAN_MARK_IGNORED_MASK leg
//! suppresses the ACCESS post (only CLOSE_NOWRITE queues), the
//! FAN_MARK_REMOVE leg drops every mask bit so a write+close
//! queues nothing and the read answers -EAGAIN,
//! FAN_UNLIMITED_QUEUE is exercised as the queue-limit bound
//! (honest rc -- the capability can refuse), and a bare read on
//! the drained queue answers -EAGAIN. Every stage field is a
//! recorded rc or a drained record -- a stubbed leg changes a
//! printed field or drops its mark, which the census counts. The
//! leg's new `w25fn done` census counts the thirteen stage
//! markers; `w25fn fail <stage>` abort marks carry `fail`
//! between the prefix and the stage name so a fail line can
//! never alias a counted needle.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-fanotify-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fanotify-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fanotify-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FANOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fanotify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.log";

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

    /// Parse a hex `key=<hex8>` field (the event mask read-outs
    /// print as fixed eight-digit hex).
    fn hfield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .map(|s| u64::from_str_radix(s, 16).unwrap_or(0))
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the thirteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25fn done` census print naming every counter --
    /// printing strictly after w25-sched-dom's own `w25sd done:`
    /// census (source order). No fail-mark exclusions: the
    /// `w25fn fail <stage>` form puts `fail` between the prefix
    /// and the stage name, so a fail line can never contain a
    /// counted needle.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fn_ini",
            "let mut w25fn_fni",
            "let mut w25fn_eno",
            "let mut w25fn_fil",
            "let mut w25fn_inv",
            "let mut w25fn_mrk",
            "let mut w25fn_wr",
            "let mut w25fn_rd",
            "let mut w25fn_ign",
            "let mut w25fn_rmv",
            "let mut w25fn_unq",
            "let mut w25fn_ega",
            "let mut w25fn_all",
            "contains(\"w25fn init \")",
            "contains(\"w25fn fni \")",
            "contains(\"w25fn eno \")",
            "contains(\"w25fn fil \")",
            "contains(\"w25fn inv \")",
            "contains(\"w25fn mrk \")",
            "contains(\"w25fn wr \")",
            "contains(\"w25fn rd \")",
            "contains(\"w25fn ign \")",
            "contains(\"w25fn rmv \")",
            "contains(\"w25fn unq \")",
            "contains(\"w25fn ega \")",
            "contains(\"w25fn all \")",
            "w25fn done: init=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fn_ini += 1",
            "w25fn_fni += 1",
            "w25fn_eno += 1",
            "w25fn_fil += 1",
            "w25fn_inv += 1",
            "w25fn_mrk += 1",
            "w25fn_wr += 1",
            "w25fn_rd += 1",
            "w25fn_ign += 1",
            "w25fn_rmv += 1",
            "w25fn_unq += 1",
            "w25fn_ega += 1",
            "w25fn_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // This lane's census prints strictly after
        // w25-sched-dom's `w25sd done: ini=` line.
        let sched = leg.find("w25sd done: ini=").unwrap();
        let mine = leg.find("w25fn done: init=").unwrap();
        assert!(sched < mine, "fanotify census must print after sched-dom's");
    }

    /// The persona carries the fanotify chain the evidence flows
    /// through: fanotify_init(NOTIF|NONBLOCK) -> -ENOENT mark
    /// bound -> create /tmpfile -> -EINVAL two-mark-type bound
    /// -> FAN_MARK_ADD -> write+close drain -> read+close drain
    /// -> IGNORED_MASK -> REMOVE + -EAGAIN -> UNLIMITED_QUEUE ->
    /// bare -EAGAIN -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_fanotify_init(W25_FAN_CLASS_NOTIF | W25_FAN_NONBLOCK",
            "w25_fanotify_init(W25_FAN_CLASS_CONTENT |",
            "w25_fanotify_mark((int)ffd, W25_FAN_MARK_ADD",
            "\"/w25fn-noent\"",
            "w25_open(\"/tmpfile\", O_WRONLY | W25_O_CREAT, 0644)",
            "W25_FAN_MARK_ADD | W25_FAN_MARK_MOUNT |",
            "W25_FAN_MARK_FILESYSTEM",
            "W25_FAN_MARK_ADD | W25_FAN_MARK_IGNORED_MASK",
            "w25_fanotify_mark((int)ffd, W25_FAN_MARK_REMOVE",
            "W25_FAN_UNLIMITED_QUEUE",
            "fn_drain((int)ffd, &a)",
            "a.m1 == (W25_FAN_MODIFY | W25_FAN_CLOSE_WRITE)",
            "a.m1 == (W25_FAN_ACCESS | W25_FAN_CLOSE_NOWRITE)",
            "a.n == 1 && a.m1 == W25_FAN_CLOSE_NOWRITE",
            "eno == -W25_ENOENT",
            "inv == -W25_EINVAL",
            "rrc2 == -W25_EAGAIN",
            "ega == -W25_EAGAIN",
            "w25fn init pid=",
            "w25fn fni fd=",
            "w25fn eno rc=",
            "w25fn fil fd=",
            "w25fn inv rc=",
            "w25fn mrk rc=",
            "w25fn ign rc=",
            "w25fn rmv rc=",
            "w25fn unq fd=",
            "w25fn ega rc=",
            "w25fn all fni=",
            "veridian-ldd guest: w25fn fail ",
            "fn_emit_ev(&ln, \"wr\"",
            "fn_emit_ev(&ln, \"rd\"",
        ] {
            assert!(
                init.contains(needle),
                "w25-fanotify-init.c missing {needle}"
            );
        }
        // The door carries the fanotify syscalls verbatim:
        // init/mark plus the init-flag, mark-flag and event-mask
        // constants, the metadata record layout, and AT_FDCWD.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_fanotify_init 300",
            "W25_SYS_fanotify_mark 301",
            "W25_AT_FDCWD (-100)",
            "W25_FAN_NONBLOCK        0x00000002",
            "W25_FAN_CLASS_NOTIF     0x00000000",
            "W25_FAN_CLASS_CONTENT   0x00000004",
            "W25_FAN_UNLIMITED_QUEUE 0x00000010",
            "W25_FAN_MARK_ADD         0x00000001",
            "W25_FAN_MARK_REMOVE      0x00000002",
            "W25_FAN_MARK_MOUNT       0x00000010",
            "W25_FAN_MARK_IGNORED_MASK 0x00000020",
            "W25_FAN_MARK_FILESYSTEM  0x00000100",
            "W25_FAN_ACCESS        0x00000001",
            "W25_FAN_MODIFY        0x00000002",
            "W25_FAN_CLOSE_WRITE   0x00000008",
            "W25_FAN_CLOSE_NOWRITE 0x00000010",
            "W25_FN_WATCH_MASK",
            "W25_FANOTIFY_METADATA_VERSION 3",
            "W25_FANOTIFY_METADATA_LEN     24",
            "W25_EAGAIN 11",
            "W25_ENOENT 2",
            "W25_EINVAL 22",
            "unsigned int event_len;",
            "unsigned char vers;",
            "unsigned long mask;",
            "int fd;",
            "int pid;",
        ] {
            assert!(
                uart.contains(needle),
                "w25-fanotify-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_getpid     39",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-fanotify-init.c", "-nostdlib", "newc"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: fanotify e2e -- fanotify_init mints the
    /// NONBLOCK instance fd, the -ENOENT/-EINVAL bounds refuse
    /// verbatim, FAN_MARK_ADD binds the 0x1b mask to /tmpfile,
    /// write+close and read+close each drain one merged
    /// fanotify_event_metadata record (masks 0x0a / 0x11) out of
    /// real fanotify_event_metadata records (vers=3, len=24,
    /// fd>=0, pid=1), IGNORED_MASK suppresses ACCESS,
    /// MARK_REMOVE empties the mark (-EAGAIN holds),
    /// UNLIMITED_QUEUE returns a real fd, and the drained queue
    /// reads -EAGAIN -- with the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_fanotify_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fn init pid=1 ppid=0",
            "w25fn fni fd=",
            "w25fn eno rc=-2 ok=1",
            "w25fn fil fd=",
            "w25fn inv rc=-22 ok=1",
            "w25fn mrk rc=0 mask=0000001b ok=1",
            "w25fn wr n=1 m1=0000000a m2=00000000",
            "w25fn rd n=1 m1=00000011 m2=00000000",
            "w25fn ign rc=0 n=1 m1=00000010 ok=1",
            "w25fn rmv rc=0 rd=-11 ok=1",
            "w25fn unq fd=",
            "w25fn ega rc=-11 ok=1",
            "w25fn all fni=",
            "w25fn done: init=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The errno bounds and the drain read-outs: the metadata
        // header fields decode a real record (vers 3, len 24,
        // the delivered fd real, pid 1 = this persona), the
        // ignored-mask leg queued exactly the CLOSE_NOWRITE
        // post, the removal's follow-on read and the bare read
        // both answer -EAGAIN.
        let wr = log
            .lines()
            .find(|l| l.contains("w25fn wr n="))
            .unwrap_or("");
        // fsnotify coalesces same-mark posts before a drain:
        // one record carries the merged mask 0x0a.
        assert_eq!(field(wr, "n="), 1, "write posted != 1 merged record");
        assert_eq!(
            hfield(wr, "m1="),
            0xA,
            "merged mask != FAN_MODIFY|FAN_CLOSE_WRITE"
        );
        assert!(field(wr, "el=") >= 24, "event_len < metadata len");
        assert_eq!(field(wr, "v="), 3, "vers != FANOTIFY_METADATA_VERSION");
        assert_eq!(field(wr, "ml="), 24, "metadata_len != 24");
        assert_eq!(field(wr, "pid="), 1, "event pid != this persona");
        assert_eq!(field(wr, "ok="), 1, "wr stage verdict != 1");
        let rd = log
            .lines()
            .find(|l| l.contains("w25fn rd n="))
            .unwrap_or("");
        assert_eq!(field(rd, "n="), 1, "read posted != 1 merged record");
        assert_eq!(
            hfield(rd, "m1="),
            0x11,
            "merged mask != FAN_ACCESS|FAN_CLOSE_NOWRITE"
        );
        assert_eq!(field(rd, "v="), 3, "vers != FANOTIFY_METADATA_VERSION");
        assert_eq!(field(rd, "ml="), 24, "metadata_len != 24");
        assert_eq!(field(rd, "ok="), 1, "rd stage verdict != 1");
        let eno = log
            .lines()
            .find(|l| l.contains("w25fn eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "nonexistent mark != -ENOENT");
        let inv = log
            .lines()
            .find(|l| l.contains("w25fn inv rc="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc="), -22, "two-type mark != -EINVAL");
        let rmv = log
            .lines()
            .find(|l| l.contains("w25fn rmv rc="))
            .unwrap_or("");
        assert_eq!(sfield(rmv, "rd="), -11, "post-removal read != -EAGAIN");
        let ega = log
            .lines()
            .find(|l| l.contains("w25fn ega rc="))
            .unwrap_or("");
        assert_eq!(sfield(ega, "rc="), -11, "drained read != -EAGAIN");
        let all = log
            .lines()
            .find(|l| l.contains("w25fn all fni="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "aggregate verdict != 1");
        // Wire order IS the causal proof -- single-process
        // persona, every mark emitted in call order:
        // init < fni < eno < fil < inv < mrk < wr < rd < ign
        //   < rmv < unq < ega < all < census.
        let ini = log.find("w25fn init pid=").unwrap();
        let fni = log.find("w25fn fni fd=").unwrap();
        let eno = log.find("w25fn eno rc=").unwrap();
        let fil = log.find("w25fn fil fd=").unwrap();
        let inv = log.find("w25fn inv rc=").unwrap();
        let mrk = log.find("w25fn mrk rc=").unwrap();
        let wrp = log.find("w25fn wr n=").unwrap();
        let rdp = log.find("w25fn rd n=").unwrap();
        let ign = log.find("w25fn ign rc=").unwrap();
        let rmvp = log.find("w25fn rmv rc=").unwrap();
        let unq = log.find("w25fn unq fd=").unwrap();
        let egap = log.find("w25fn ega rc=").unwrap();
        let allp = log.find("w25fn all fni=").unwrap();
        let cen = log.find("w25fn done: init=").unwrap();
        assert!(
            ini < fni
                && fni < eno
                && eno < fil
                && fil < inv
                && inv < mrk
                && mrk < wrp
                && wrp < rdp
                && rdp < ign
                && ign < rmvp
                && rmvp < unq
                && unq < egap
                && egap < allp
                && allp < cen,
            "fanotify chain wire order wrong"
        );
    }

    /// The `w25fn done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fn done: init="))
            .unwrap_or("");
        for name in [
            "init=", "fni=", "eno=", "fil=", "inv=", "mrk=", "wr=", "rd=", "ign=", "rmv=", "unq=",
            "ega=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25fn init "), 1);
        assert_eq!(find(&log, "w25fn fni "), 1);
        assert_eq!(find(&log, "w25fn eno "), 1);
        assert_eq!(find(&log, "w25fn fil "), 1);
        assert_eq!(find(&log, "w25fn inv "), 1);
        assert_eq!(find(&log, "w25fn mrk "), 1);
        assert_eq!(find(&log, "w25fn wr "), 1);
        assert_eq!(find(&log, "w25fn rd "), 1);
        assert_eq!(find(&log, "w25fn ign "), 1);
        assert_eq!(find(&log, "w25fn rmv "), 1);
        assert_eq!(find(&log, "w25fn unq "), 1);
        assert_eq!(find(&log, "w25fn ega "), 1);
        assert_eq!(find(&log, "w25fn all "), 1);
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
            "limit: 4096", /* Re-aim (integrator): fanotify union; re-anchored 4051 -> 4054 across the timerfd/pidfd/clone3 unions (sanctioned armed-band re-anchor) */
            "Re-aim (w25-fanotify, FEATURED re-measure)",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1665): limit: 4055->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fanotify",
            "fanotify_init",
            "fanotify_mark",
            "FAN_MARK_IGNORED_MASK",
            "FAN_MARK_REMOVE",
            "FAN_MODIFY",
            "FAN_CLOSE_WRITE",
            "FAN_ACCESS",
            "EAGAIN",
            "w25fn all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fanotify",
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
        assert!(tracker.contains("| w25-fanotify |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fanotify\"",
            "\"| w25-fanotify |\"",
            "pub mod r_w25_fanotify;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fanotify/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fanotify.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fanotify;"));
        assert!(successor_admits("| w25-fanotify |"));
    }
}
