//! Lane `w25-inotify`: host pins for the guest's inotify path
//! proven end to end for the first time as a dedicated persona
//! path. Evidence carried verbatim in
//! `kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved kernel-object fd notification
//! (w25-fd-notify: timerfd/eventfd/signalfd on a dedicated poll)
//! and readiness multiplexing (w25-epoll) -- no filesystem
//! namespace. This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox) mounts `/dev/vda1`
//! (the byte-deterministic authored ext2 image riding as the
//! `disk.img` cpio member, staged into the virtio_blk model's
//! private frames) RW on /tmp, mkdirs `/tmp/w25in`, and binds an
//! `inotify_init1(NONBLOCK|CLOEXEC)` instance to it for
//! CREATE|MODIFY|ATTRIB|MOVED_FROM|MOVED_TO|DELETE|IGNORED. Each
//! file op's events are drained off the packed `inotify_event`
//! queue (16-byte header + name) and printed verbatim: IN_CREATE
//! named w25ina on the O_CREAT open, IN_MODIFY on its write,
//! IN_ATTRIB on chmod, the rename's IN_MOVED_FROM->IN_MOVED_TO
//! pair carrying one nonzero cookie, IN_DELETE on unlink, a bare
//! -EAGAIN on the drained queue, IN_IGNORED queued by
//! inotify_rm_watch, and the suppression proof -- a create after
//! the removal queues nothing. Every stage field is a recorded
//! event -- a stubbed leg changes a printed field or drops its
//! mark, which the census counts. The leg's new `w25in done`
//! census counts the fifteen stage markers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-inotify-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-inotify-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-inotify-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_INOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-inotify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log";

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

    /// Parse a hex `key=<hex8>` field (the event mask/cookie
    /// read-outs print as fixed eight-digit hex).
    fn hfield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .map(|s| u64::from_str_radix(s, 16).unwrap_or(0))
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the fifteen per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, each counting
    /// site on the abort-capable stages carrying the fail-mark
    /// exclusion, and the `w25in done` census print naming
    /// every counter -- printing strictly after w25-fifo-pipe's
    /// own `w25fp done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25in_ini",
            "let mut w25in_pw",
            "let mut w25in_mnt",
            "let mut w25in_mkd",
            "let mut w25in_ino",
            "let mut w25in_adw",
            "let mut w25in_cre",
            "let mut w25in_mod",
            "let mut w25in_att",
            "let mut w25in_mov",
            "let mut w25in_del",
            "let mut w25in_ega",
            "let mut w25in_rmw",
            "let mut w25in_sup",
            "let mut w25in_all",
            "contains(\"w25in init \")",
            "contains(\"w25in pw \")",
            "contains(\"w25in mnt \")",
            "contains(\"w25in mkd \")",
            "contains(\"w25in ino \")",
            "contains(\"w25in adw \")",
            "contains(\"w25in cre \")",
            "contains(\"w25in mod \")",
            "contains(\"w25in att \")",
            "contains(\"w25in mov \")",
            "contains(\"w25in del \")",
            "contains(\"w25in ega \")",
            "contains(\"w25in rmw \")",
            "contains(\"w25in sup \")",
            "contains(\"w25in all \")",
            "w25in done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fifteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25in_ini += 1",
            "w25in_pw += 1",
            "w25in_mnt += 1",
            "w25in_mkd += 1",
            "w25in_ino += 1",
            "w25in_adw += 1",
            "w25in_cre += 1",
            "w25in_mod += 1",
            "w25in_att += 1",
            "w25in_mov += 1",
            "w25in_del += 1",
            "w25in_ega += 1",
            "w25in_rmw += 1",
            "w25in_sup += 1",
            "w25in_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // every abort-capable stage -- a `mnt fail`/`adw fail`
        // line can never count as its stage.
        for fail in [
            "init fail",
            "pw fail",
            "mnt fail",
            "mkd fail",
            "ino fail",
            "adw fail",
        ] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // This lane's census prints strictly after
        // w25-fifo-pipe's `w25fp done: ini=` line.
        let fifo = leg.find("w25fp done: ini=").unwrap();
        let mine = leg.find("w25in done: ini=").unwrap();
        assert!(fifo < mine, "inotify census must print after fifo's");
    }

    /// The persona carries the inotify chain the evidence flows
    /// through: RW ext2 mount -> mkdir the watched dir ->
    /// inotify_init1 -> add_watch -> create -> write -> chmod ->
    /// rename -> unlink -> drained-queue -EAGAIN -> rm_watch +
    /// IN_IGNORED -> post-removal suppression -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
            "w25_mkdir(\"/tmp/w25in\", 0755)",
            "w25_inotify_init1(W25_IN_NONBLOCK | W25_IN_CLOEXEC)",
            "w25_inotify_add_watch((int)ifd, \"/tmp/w25in\",",
            "W25_IN_WATCH_MASK",
            "w25_open(\"/tmp/w25in/w25ina\",",
            "O_WRONLY | W25_O_CREAT",
            "w25_write((int)cfd, \"x\", 1)",
            "w25_chmod(\"/tmp/w25in/w25ina\", 0600)",
            "w25_rename(\"/tmp/w25in/w25ina\", \"/tmp/w25in/w25inb\")",
            "w25_unlink(\"/tmp/w25in/w25inb\")",
            "w25_read((int)ifd, eb, sizeof(eb))",
            "w25_inotify_rm_watch((int)ifd, (unsigned long)wd)",
            "w25_open(\"/tmp/w25in/w25inc\",",
            "suprc == -W25_EAGAIN",
            "a.n == 2 && a.ck1 != 0 && a.ck1 == a.ck2",
            "off += 16 + ev->len",
            "in_drain((int)ifd, &a)",
            "w25in init pid=",
            "w25in pw tries=",
            "w25in mnt rc=",
            "w25in mkd rc=",
            "w25in ino fd=",
            "w25in adw wd=",
            "w25in mov n=",
            "w25in ega rc=",
            "w25in rmw rc=",
            "w25in sup rc=",
            "w25in all pw=",
            "in_emit_ev(&ln, \"cre\"",
            "in_emit_ev(&ln, \"mod\"",
            "in_emit_ev(&ln, \"att\"",
            "in_emit_ev(&ln, \"del\"",
        ] {
            assert!(init.contains(needle), "w25-inotify-init.c missing {needle}");
        }
        // The door carries the inotify syscalls verbatim:
        // init1/add_watch/rm_watch plus the event-generating
        // file ops (mkdir/chmod/rename/unlink), the IN_* mask
        // constants, and the packed record layout.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_rename            82",
            "W25_SYS_mkdir             83",
            "W25_SYS_unlink            87",
            "W25_SYS_chmod             90",
            "W25_SYS_inotify_add_watch 254",
            "W25_SYS_inotify_rm_watch  255",
            "W25_SYS_inotify_init1     294",
            "W25_IN_NONBLOCK  0x00000800",
            "W25_IN_CLOEXEC   0x00080000",
            "W25_IN_CREATE     0x00000100",
            "W25_IN_DELETE     0x00000200",
            "W25_IN_MOVED_FROM 0x00000040",
            "W25_IN_MOVED_TO   0x00000080",
            "W25_IN_IGNORED    0x00008000",
            "W25_IN_WATCH_MASK 0x000083c6",
            "W25_EAGAIN 11",
            "unsigned int mask;",
            "unsigned int cookie;",
            "unsigned int len;",
            "char name[];",
        ] {
            assert!(uart.contains(needle), "w25-inotify-uart.h missing {needle}");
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
        for needle in ["w25-inotify-init.c", "-nostdlib", "disk.img", "mke2fs"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: inotify e2e -- a watch bound to a directory on
    /// the RW-mounted ext2 drains IN_CREATE/IN_MODIFY/IN_ATTRIB
    /// for the child file, the rename's MOVED_FROM->MOVED_TO
    /// pair under one nonzero cookie, IN_DELETE, a bare -EAGAIN
    /// on the drained queue, rm_watch's IN_IGNORED, and the
    /// suppression proof (create after removal -> -EAGAIN), with
    /// the aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_inotify_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25in init pid=1 ppid=0",
            "w25in pw tries=",
            "w25in mnt rc=0 dev=vda1 fstype=ext4",
            "w25in mkd rc=0",
            "w25in ino fd=",
            "w25in adw wd=",
            "mask=000083c6",
            "w25in cre n=1 ev=00000100 nm=w25ina ok=1",
            "w25in mod n=1 ev=00000002",
            "w25in att n=1 ev=00000004",
            "w25in mov n=2 f=00000040 t=00000080",
            "w25in del n=1 ev=00000200 nm=w25inb ok=1",
            "w25in ega rc=-11 ok=1",
            "w25in rmw rc=0 n=1 ev=00008000 ok=1",
            "w25in sup rc=-11 ok=1",
            "w25in all pw=",
            "w25in done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The event read-outs: the rename pair's cookie is
        // nonzero and identical across the two records (the
        // pairing proof), the delete names w25inb, the drained
        // and post-removal reads both answer -EAGAIN.
        let mov = log
            .lines()
            .find(|l| l.contains("w25in mov n="))
            .unwrap_or("");
        assert_eq!(field(mov, "n="), 2, "rename posted != 2 events");
        assert_eq!(hfield(mov, "f="), 0x40, "first event != IN_MOVED_FROM");
        assert_eq!(hfield(mov, "t="), 0x80, "second event != IN_MOVED_TO");
        assert_ne!(hfield(mov, "ck="), 0, "rename cookie is zero");
        assert_eq!(field(mov, "eq="), 1, "rename cookies not equal");
        assert_eq!(field(mov, "ok="), 1, "mov stage verdict != 1");
        let ega = log
            .lines()
            .find(|l| l.contains("w25in ega rc="))
            .unwrap_or("");
        assert_eq!(sfield(ega, "rc="), -11, "drained read != -EAGAIN");
        let sup = log
            .lines()
            .find(|l| l.contains("w25in sup rc="))
            .unwrap_or("");
        assert_eq!(sfield(sup, "rc="), -11, "post-removal read != -EAGAIN");
        let all = log
            .lines()
            .find(|l| l.contains("w25in all pw="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "aggregate verdict != 1");
        // Wire order IS the causal proof -- single-process
        // persona, every mark emitted in call order:
        // init < pw < mnt < mkd < ino < adw < cre < mod < att
        //   < mov < del < ega < rmw < sup < all < census.
        let ini = log.find("w25in init pid=").unwrap();
        let pw = log.find("w25in pw tries=").unwrap();
        let mnt = log.find("w25in mnt rc=").unwrap();
        let mkd = log.find("w25in mkd rc=").unwrap();
        let ino = log.find("w25in ino fd=").unwrap();
        let adw = log.find("w25in adw wd=").unwrap();
        let cre = log.find("w25in cre n=").unwrap();
        let mdo = log.find("w25in mod n=").unwrap();
        let att = log.find("w25in att n=").unwrap();
        let movp = log.find("w25in mov n=").unwrap();
        let del = log.find("w25in del n=").unwrap();
        let egap = log.find("w25in ega rc=").unwrap();
        let rmw = log.find("w25in rmw rc=").unwrap();
        let supp = log.find("w25in sup rc=").unwrap();
        let allp = log.find("w25in all pw=").unwrap();
        let cen = log.find("w25in done: ini=").unwrap();
        assert!(
            ini < pw
                && pw < mnt
                && mnt < mkd
                && mkd < ino
                && ino < adw
                && adw < cre
                && cre < mdo
                && mdo < att
                && att < movp
                && movp < del
                && del < egap
                && egap < rmw
                && rmw < supp
                && supp < allp
                && allp < cen,
            "inotify chain wire order wrong"
        );
    }

    /// The `w25in done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25in done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "pw=", "mnt=", "mkd=", "ino=", "adw=", "cre=", "mod=", "att=", "mov=", "del=",
            "ega=", "rmw=", "sup=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25in init "), 1);
        assert_eq!(find(&log, "w25in pw "), 1);
        assert_eq!(find(&log, "w25in mnt "), 1);
        assert_eq!(find(&log, "w25in mkd "), 1);
        assert_eq!(find(&log, "w25in ino "), 1);
        assert_eq!(find(&log, "w25in adw "), 1);
        assert_eq!(find(&log, "w25in cre "), 1);
        assert_eq!(find(&log, "w25in mod "), 1);
        assert_eq!(find(&log, "w25in att "), 1);
        assert_eq!(find(&log, "w25in mov "), 1);
        assert_eq!(find(&log, "w25in del "), 1);
        assert_eq!(find(&log, "w25in ega "), 1);
        assert_eq!(find(&log, "w25in rmw "), 1);
        assert_eq!(find(&log, "w25in sup "), 1);
        assert_eq!(find(&log, "w25in all "), 1);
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
            "limit: 4096", /* Re-aim (integrator): inotify union */
            "Re-aim (w25-inotify union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)", /* Re-aim (integrator): inotify union */
            "demand 153",                    /* Re-aim (integrator): inotify union */
            "3840..4096",                    /* Re-aim (integrator): inotify union */
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1675): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-inotify",
            "inotify_init1",
            "inotify_add_watch",
            "inotify_rm_watch",
            "IN_CREATE",
            "IN_MOVED_FROM",
            "IN_MOVED_TO",
            "IN_IGNORED",
            "EAGAIN",
            "w25in all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-inotify",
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
        assert!(tracker.contains("| w25-inotify |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_inotify\"",
            "\"| w25-inotify |\"",
            "pub mod r_w25_inotify;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-inotify/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_inotify.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_inotify;"));
        assert!(successor_admits("| w25-inotify |"));
    }
}
