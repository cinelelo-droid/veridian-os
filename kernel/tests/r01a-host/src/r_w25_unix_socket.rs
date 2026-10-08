//! Lane `w25-unix-socket`: host pins for the guest's AF_UNIX
//! transport proven end to end for the first time as a dedicated
//! persona path. Evidence carried verbatim in
//! `kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved virtio-net sockets e2e (w25-udp-datagram /
//! w25-tcp-listen / w25-tcp-bulk rode the NIC wire) and the
//! process/fs kernel paths the personas plumbed; the guest's own
//! unix-domain socket transport -- socketpair creation through
//! the proto_ops door, stream bytes in both directions on one
//! pair, readiness through BOTH the select and poll ABIs, and
//! SCM_RIGHTS ancillary fd passing -- was never exercised. This
//! lane's persona (one static binary packed as a standalone
//! initramfs, -nostdlib, no busybox) runs
//! `socketpair(AF_UNIX, SOCK_STREAM) -> write a->b + select()
//! empty->ready on b + byte-exact drain -> write b->a + poll()
//! empty->POLLIN on a + byte-exact drain -> open(ostype) +
//! consume "Lin" -> sendmsg(a, SCM_RIGHTS fd) -> recvmsg(b)
//! installs a new fd number on the SAME open file description
//! -> read(fd)="ux" the shared-offset continuation -> park`.
//! Every stage field is a recorded event: the socketpair's fd
//! pair, the select/poll pre=0->n=1 flips, the sendmsg/recvmsg
//! rcs, the receiver's fresh fd number, and the offset bytes --
//! a skipped stage changes a printed field. The leg's new
//! `w25ux done` census counts the eight stage markers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-unix-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-unix-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-unix-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UNIX_SOCKET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-unix-socket.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log";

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

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eight per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, each counting
    /// site carrying the abort-mark exclusion, and the `w25ux
    /// done` census print naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ux_sp",
            "let mut w25ux_sel",
            "let mut w25ux_a2b",
            "let mut w25ux_pol",
            "let mut w25ux_b2a",
            "let mut w25ux_scs",
            "let mut w25ux_scr",
            "let mut w25ux_off",
            "contains(\"w25ux sp \")",
            "contains(\"w25ux sel \")",
            "contains(\"w25ux a2b \")",
            "contains(\"w25ux pol \")",
            "contains(\"w25ux b2a \")",
            "contains(\"w25ux scs \")",
            "contains(\"w25ux scr \")",
            "contains(\"w25ux off \")",
            "w25ux done: sp=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eight scans -- the
        // THR-line arm and the tail-flush mirror.
        assert_eq!(
            leg.matches("w25ux_sp += 1").count(),
            2,
            "sp arm missing a site"
        );
        assert_eq!(
            leg.matches("w25ux_off += 1").count(),
            2,
            "off arm missing a site"
        );
        // The abort-mark exclusions ride both counting arms --
        // an `<stage> fail` line can never count as its stage.
        for fail in [
            "sp fail", "sel fail", "a2b fail", "pol fail", "b2a fail", "scs fail", "scr fail",
            "off fail",
        ] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the AF_UNIX chain the evidence flows
    /// through: socketpair -> a->b bytes with the select
    /// empty->ready witness -> b->a bytes with the poll
    /// empty->POLLIN witness -> ostype open + 3-byte consume ->
    /// sendmsg with the SCM_RIGHTS cmsg carrying the fd ->
    /// recvmsg delivering the payload byte plus a NEW fd number
    /// on the same open file description -> the shared-offset
    /// continuation read ("ux", not a fresh "Li") -> park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_socketpair(W25_AF_UNIX, W25_SOCK_STREAM, 0, sv)",
            "w25_select(b + 1, rset, 0, 0, &tv0)",
            "w25_poll(&pfd, 1, 0)",
            "w25_sendmsg(a, &msg_s, 0)",
            "w25_recvmsg(b, &msg_r, 0)",
            "cm->level = W25_SOL_SOCKET",
            "cm->type = W25_SCM_RIGHTS",
            "w25_open(\"/proc/sys/kernel/ostype\"",
            "ux_bytes_eq(rbuf, \"W25UX-A2B\", 9)",
            "ux_bytes_eq(rbuf, \"W25UX-B2A\", 9)",
            "ux_bytes_eq(rbuf, \"ux\", 2)",
            "w25ux sp a=",
            "w25ux sel pre=",
            "w25ux a2b w=",
            "w25ux pol pre=",
            "w25ux b2a w=",
            "w25ux scs rc=",
            "w25ux scr rc=",
            "w25ux off pre=",
            "w25ux all sp=",
            "w25ux init pid=",
        ] {
            assert!(init.contains(needle), "w25-unix-init.c missing {needle}");
        }
        // The socket door carries the AF_UNIX syscalls verbatim:
        // socketpair/sendmsg/recvmsg/poll/select numbers, the
        // family+type constants, the msghdr/cmsghdr/pollfd
        // layouts and the SCM_RIGHTS/SOL_SOCKET pair.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_poll       7",
            "W25_SYS_select     23",
            "W25_SYS_sendmsg    46",
            "W25_SYS_recvmsg    47",
            "W25_SYS_socketpair 53",
            "W25_AF_UNIX      1",
            "W25_SOCK_STREAM  1",
            "W25_POLLIN 0x0001",
            "W25_SOL_SOCKET 1",
            "W25_SCM_RIGHTS 1",
            "struct w25_msghdr",
            "struct w25_cmsghdr",
            "struct w25_pollfd",
            "W25_CMSG_LEN4",
        ] {
            assert!(uart.contains(needle), "w25-unix-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in ["W25_SYS_pause      34", "W25_SYS_exit_group 231"] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-unix-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the connected pair created, both directions
    /// byte-exact with the select/poll empty->ready flips
    /// witnessed, the SCM_RIGHTS fd passed and proven to name
    /// the same open file description by the shared offset --
    /// verbatim markers, with the wire order asserted (sel
    /// strictly precedes the a2b drain it enabled; scr strictly
    /// follows the scs handoff; off reads bytes the sender's fd
    /// consumed).
    #[test]
    fn carrier_log_unix_socket_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ux init pid=1 ppid=0",
            "w25ux sp a=",
            "rc=0",
            "w25ux sel pre=0 n=1",
            "rdy=1",
            "w25ux a2b w=9 r=9 ok=1",
            "w25ux pol pre=0 n=1 ev=1",
            "w25ux b2a w=9 r=9 ok=1",
            "w25ux scs rc=1",
            "w25ux scr rc=1",
            "cmsg=1",
            "w25ux off pre=Lin dat=ux ok=1",
            "w25ux all sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1 ok=1",
            "w25ux done: sp=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The passed fd is a NEW number on the SAME open file
        // description: g != f (the sender's printed fd) and the
        // receiver's read continues the sender's offset -- the
        // `off` line's dat=ux verdict IS the identity proof.
        let scline = log
            .lines()
            .find(|l| l.contains("w25ux scs rc=1"))
            .unwrap_or("");
        let scrline = log
            .lines()
            .find(|l| l.contains("w25ux scr rc=1"))
            .unwrap_or("");
        let f = field(scline, "f=");
        let g = field(scrline, "g=");
        assert!(f > 0 && g > 0 && g != f, "fd identity wrong: f={f} g={g}");
        assert_eq!(field(scrline, "cmsg="), 1, "cmsg verdict not 1");
        // The select/poll flips are causal: pre=0 empty BEFORE
        // each write, n=1 ready AFTER -- a stale flag could not
        // read pre=0.
        let selline = log
            .lines()
            .find(|l| l.contains("w25ux sel pre="))
            .unwrap_or("");
        let polline = log
            .lines()
            .find(|l| l.contains("w25ux pol pre="))
            .unwrap_or("");
        assert_eq!(field(selline, "pre="), 0);
        assert_eq!(field(selline, "n="), 1);
        assert_eq!(field(selline, "rdy="), 1);
        assert_eq!(field(polline, "pre="), 0);
        assert_eq!(field(polline, "n="), 1);
        assert_eq!(field(polline, "ev="), 1);
        // Wire order IS the causal proof: init < sp < sel < a2b
        // < pol < b2a < scs < scr < off < all < census.
        let init = log.find("w25ux init pid=").unwrap();
        let sp = log.find("w25ux sp a=").unwrap();
        let sel = log.find("w25ux sel pre=").unwrap();
        let a2b = log.find("w25ux a2b w=").unwrap();
        let pol = log.find("w25ux pol pre=").unwrap();
        let b2a = log.find("w25ux b2a w=").unwrap();
        let scs = log.find("w25ux scs rc=").unwrap();
        let scr = log.find("w25ux scr rc=").unwrap();
        let off = log.find("w25ux off pre=").unwrap();
        let all = log.find("w25ux all sp=").unwrap();
        let cen = log.find("w25ux done: sp=").unwrap();
        assert!(
            init < sp
                && sp < sel
                && sel < a2b
                && a2b < pol
                && pol < b2a
                && b2a < scs
                && scs < scr
                && scr < off
                && off < all
                && all < cen,
            "unix-socket chain wire order wrong"
        );
    }

    /// The `w25ux done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each of the
    /// eight stage marks -- with the raw log's own marker counts
    /// agreeing. A skipped stage would have shrunk its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ux done: sp="))
            .unwrap_or("");
        assert_eq!(field(line, "sp="), 1);
        assert_eq!(field(line, "sel="), 1);
        assert_eq!(field(line, "a2b="), 1);
        assert_eq!(field(line, "pol="), 1);
        assert_eq!(field(line, "b2a="), 1);
        assert_eq!(field(line, "scs="), 1);
        assert_eq!(field(line, "scr="), 1);
        assert_eq!(field(line, "off="), 1);
        // The persona's own accounting agrees: one line per stage.
        assert_eq!(find(&log, "w25ux sp a="), 1);
        assert_eq!(find(&log, "w25ux sel pre="), 1);
        assert_eq!(find(&log, "w25ux a2b w="), 1);
        assert_eq!(find(&log, "w25ux pol pre="), 1);
        assert_eq!(find(&log, "w25ux b2a w="), 1);
        assert_eq!(find(&log, "w25ux scs rc="), 1);
        assert_eq!(find(&log, "w25ux scr rc="), 1);
        assert_eq!(find(&log, "w25ux off pre="), 1);
    }

    /// The stage_span re-aim this lane's census page demanded:
    /// the FEATURED union ELF re-measured on this tree
    /// (w22-virtio-console, agent.ld-linked) is 124 PT_LOAD pages
    /// (100+13+11) -- the w25ux census arms + done print grew
    /// the first LOAD one page over the recorded 123 -- so
    /// demand is 141 and the band re-aimed 3888..4029 inside
    /// the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): union featured demand 142 -> band 4030 */
            "Re-aim (w25-unix-socket)",
            "124 PT_LOAD pages (100+13+11)",
            "demand 141",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1719): limit: 4030->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-unix-socket",
            "socketpair",
            "AF_UNIX",
            "SOCK_STREAM",
            "select",
            "poll",
            "sendmsg",
            "recvmsg",
            "SCM_RIGHTS",
            "w25ux all",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-unix-socket",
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
        assert!(
            tracker.contains("| w25-unix-socket |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_unix_socket\"",
            "\"| w25-unix-socket |\"",
            "pub mod r_w25_unix_socket;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-unix-socket/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_unix_socket.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_unix_socket;"));
        assert!(successor_admits("| w25-unix-socket |"));
    }
}
