//! Lane `w25-tcp-listen`: host pins for the FIRST INBOUND TCP
//! session through the guest's real TCP stack -- the guest as
//! SERVER, proven end to end. Evidence carried verbatim in
//! `kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.log`.
//!
//! Every prior TCP leg was OUTBOUND: w23 the handshake + small
//! req/resp on :7, w24 the HTTP fetch + multi-conn on :80, w25
//! the bulk stream -- all guest-connects a SYNTHESIZED peer
//! answered. The inbound path was never exercised: the guest's
//! socket()+bind()+listen(), a remote SYN on the wire, the
//! guest stack's real syn-recv/accept-queue path answering
//! SYN|ACK, accept() returning the child fd, request bytes in,
//! response bytes out, close. This lane proves all of it: the
//! persona binds :8025 and announces the listener with a UDP
//! knock to the wire's rendezvous port :9425 (payload `W25TL`
//! + the bound port BE16 -- answer-on-demand doctrine: the
//! peer's SYN is staged on the observed knock, never by time).
//! The wire's client (source port 8425, a distinct tuple) runs
//! the honest state walk syn_sent -> established -> last_ack ->
//! closed, and the guest's own ledgers corroborate: the
//! mid-session /proc/net/tcp dump carries the 0A LISTEN row
//! plus the child's 01 ESTABLISHED row, and Tcp PassiveOpens
//! counts the completed inbound handshake. The `w25tl done:`
//! census names the verdict: `sya` SYN|ACKs observed, `est`
//! handshakes completed, `drx`/`rby` response segments/bytes
//! drained, `rok` the byte-exact response verdict, `fin`/`fna`
//! the close, `cls` confirmed.
//!
//! Scope: evidence + pins + docs + bookkeeping + the leg-side
//! w25tl machinery (vmm_smoke is declared test domain) + the
//! persona's w25tl block + the init/src stage_span re-aim the
//! re-measured demand named (119 PT_LOAD + 16 stack + DDENV =
//! demand 136, band 3888..4024). ZERO kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_TCP_LISTEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-tcp-listen.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.log";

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

    /// The model-side inbound machinery and this lane's census
    /// fields are all present in the leg source.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25TL_KNOCK",
            "W25TL_EPH",
            "W25TL_ISN",
            "W25TL_REQ",
            "W25TL_RESP",
            "fn w25tl_tcp_seg",
            "lst_st",
            "lst_gnxt",
            "lst_rbuf",
            "w25tl knock lport=",
            "w25tl syn seq=",
            "w25tl synack seq=",
            "w25tl estab seq=",
            "w25tl req n=",
            "w25tl rx n=",
            "w25tl fin seq=",
            "w25tl closed rok=",
            "w25tl done: lcn=",
            " knk=",
            " syn=",
            " sya=",
            " est=",
            " rqs=",
            " drx=",
            " rby=",
            " rok=",
            " cls=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The guest init carries the listen scenario the evidence
    /// flows through (socket -> bind -> listen -> knock ->
    /// accept -> recv -> send -> close -> dumps + PassiveOpens).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25tl sock errno=",
            "w25tl bind rc=%d",
            "w25tl listen ",
            "'W', '2', '5', 'T', 'L'",
            "knock rc=%zd",
            "accept fd=%d",
            "w25tl tcpdump begin",
            "/proc/net/tcp",
            "recv rc=%zd",
            "GET /w25tl",
            "w25tl req ok=%d",
            "veridian w25tl listen reply",
            "send rc=%zd",
            "close rc=%d",
            "w25tl lclose ",
            "passive=%ld",
            "passive-delta=%ld",
            "PassiveOpens",
            "w25tl done",
            "htons(8025)",
            "htons(9425)",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
    }

    /// THE GOAL: bind -> listen -> knock -> the wire's SYN ->
    /// the guest's SYN|ACK -> completing ACK + request ->
    /// accept() returns the child -> request in -> response out
    /// -> close -> census. Verbatim markers, ordered.
    #[test]
    fn carrier_log_listen_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25tl bind rc=0 errno=0",
            "w25tl listen rc=0",
            "w25tl knock rc=7",
            "w25tl knock lport=8025",
            "w25tl syn seq=",
            "dport=8025 staged",
            "w25tl synack seq=",
            "w25tl estab seq=",
            "w25tl req n=39",
            "w25tl accept fd=",
            "peer=10.0.2.2:8425",
            "w25tl tcpdump begin",
            "w25tl recv rc=",
            "w25tl req ok=1",
            "w25tl send rc=28",
            "w25tl close rc=0",
            "w25tl closed rok=1",
            "w25tl snmp passive=",
            "w25tl done",
            "w25tl done: lcn=",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Order: guest bind -> listen -> the wire observes the
        // knock and stages the SYN -> the guest's SYN|ACK is
        // observed -> completing ACK + request staged ->
        // accept() returns the child -> request in -> response
        // out -> the guest's FIN rides the close -> the wire's
        // close completes (rok verdict) -> park-time census.
        // (The guest's own `knock rc=` and `close rc=` prints
        // land AFTER the wire events they cause -- the guest
        // resumes its print only once the trap returns -- so
        // they are standalone finds, not ordered links.)
        let bind = log.find("w25tl bind rc=0").unwrap();
        let listen = log.find("w25tl listen rc=0").unwrap();
        let wknock = log.find("w25tl knock lport=8025").unwrap();
        let syn = log.find("w25tl syn seq=").unwrap();
        let synack = log.find("w25tl synack seq=").unwrap();
        let estab = log.find("w25tl estab seq=").unwrap();
        let req = log.find("w25tl req n=").unwrap();
        let accept = log.find("w25tl accept fd=").unwrap();
        let recv = log.find("w25tl recv rc=").unwrap();
        let rok1 = log.find("w25tl req ok=1").unwrap();
        let send = log.find("w25tl send rc=28").unwrap();
        let fin = log.find("w25tl fin seq=").unwrap();
        let closed = log.find("w25tl closed rok=").unwrap();
        // The w25tl census prints at EVERY w15net_done call
        // (an early all-zeros line rides the mid-run teardown
        // dump); the ordered link is the LAST one.
        let census = log.rfind("w25tl done: lcn=").unwrap();
        assert!(
            bind < listen
                && listen < wknock
                && wknock < syn
                && syn < synack
                && synack < estab
                && estab < req
                && req < accept
                && accept < recv
                && recv < rok1
                && rok1 < send
                && send < fin
                && fin < closed
                && closed < census,
            "listen-proof order wrong"
        );
        // The response the wire drained is the persona's own
        // 28-byte reply, byte-exact (rok=1 at close).
        let closed_line = log
            .lines()
            .find(|l| l.contains("w25tl closed rok="))
            .unwrap_or("");
        assert_eq!(field(closed_line, "rok="), 1, "rok must be 1");
    }

    /// The `w25tl done:` census fields parse to the measured
    /// values -- one session initiated, one SYN staged, the
    /// guest's SYN|ACK observed, the handshake completed, the
    /// request staged, the response drained byte-exact, the
    //  orderly close confirmed, and zero anomalies.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .filter(|l| l.contains("w25tl done:") && l.contains("lcn="))
            .last()
            .unwrap_or("");
        assert!(!line.is_empty(), "no w25tl census line");
        assert_eq!(field(line, "lcn="), 1);
        assert!(field(line, "knk=") >= 1, "knk= must be >= 1");
        assert_eq!(field(line, "syn="), 1);
        assert_eq!(field(line, "sya="), 1);
        assert_eq!(field(line, "est="), 1);
        assert_eq!(field(line, "rqs="), 1);
        assert!(field(line, "drx=") >= 1, "drx= must be >= 1");
        // The persona's reply is exactly 28 bytes; the wire's
        // drain must carry all of them, byte-exact at close.
        assert_eq!(field(line, "rby="), 28);
        assert_eq!(field(line, "rok="), 1);
        assert!(field(line, "pak=") >= 1, "pak= must be >= 1");
        assert_eq!(field(line, "fin="), 1);
        assert_eq!(field(line, "fna="), 1);
        assert_eq!(field(line, "cls="), 1);
        assert_eq!(field(line, "lux="), 0);
        assert_eq!(field(line, "lrs="), 0);
        assert_eq!(field(line, "lck="), 0);
    }

    /// The guest stack's own ledger: the mid-session
    /// /proc/net/tcp dump carries the LISTEN row for the bound
    /// :8025 socket AND the child's ESTABLISHED row keyed by the
    /// wire peer's 10.0.2.2:8425 tuple, and Tcp PassiveOpens
    /// advanced by exactly one across the block.
    #[test]
    fn guest_stack_ledger_honest() {
        let log = read_anchor(CARRIER_LOG);
        // The dump block: between 'w25tl tcpdump begin' and the
        // next 'veridian-ldd guest: w25tl' marker.
        let at = log.find("w25tl tcpdump begin").unwrap();
        let tail = &log[at..];
        let end = tail.find("w25tl recv rc=").unwrap_or(tail.len());
        let dump = &tail[..end];
        // /proc/net/tcp rows: local_address / rem_address /
        // st. The bound socket reads 00000000:1F59 st 0A; the
        // child reads 0F02000A:1F59 (10.0.2.15:8025) rem
        // 0202000A:20E9 (10.0.2.2:8425) st 01.
        assert!(dump.contains(":1F59"), "tcpdump missing the :8025 rows");
        assert!(
            dump.contains("0202000A:20E9"),
            "tcpdump missing the peer tuple 10.0.2.2:8425"
        );
        let has_listen = dump
            .lines()
            .any(|l| l.contains(":1F59") && l.contains(" 0A "));
        assert!(has_listen, "no LISTEN (0A) row for :8025");
        let has_estab = dump
            .lines()
            .any(|l| l.contains("0202000A:20E9") && l.contains(" 01 "));
        assert!(has_estab, "no ESTABLISHED (01) child row");
        let delta = log
            .lines()
            .find(|l| l.contains("w25tl passive-delta="))
            .unwrap_or("");
        assert_eq!(
            field(delta, "passive-delta="),
            1,
            "PassiveOpens delta must be exactly 1"
        );
    }

    /// The stage_span re-aim the fused ELF named: 119 PT_LOAD +
    /// 16 stack + DDENV = declared demand 136, band
    /// 3888..4024, inside the fence.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-tcp-listen)", "demand 136"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1716): limit: 4024->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-tcp-listen",
            "w25tl_tcp_seg",
            "knock",
            "accept",
            "syn-recv",
            "SYN|ACK",
            "W25TL_KNOCK",
            "sya",
            "rok",
            "PassiveOpens",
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
            "w25-tcp-listen",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "test result:",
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
            tracker.contains("| w25-tcp-listen |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_tcp_listen\"",
            "\"| w25-tcp-listen |\"",
            "pub mod r_w25_tcp_listen;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-tcp-listen/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_tcp_listen.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_tcp_listen;"));
        assert!(successor_admits("| w25-tcp-listen |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- merge-base..HEAD
    /// touches zero bytes under kernel/src, shared, libveridian,
    /// and init beyond the loader.rs stage_span re-aim (the
    /// declared bookkeeping file the re-measured demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
        let diff_init = Command::new("git")
            .args(["diff", "--name-only", range.as_str(), "--", "init"])
            .current_dir(repo_root())
            .output()
            .expect("git diff init runs");
        assert!(diff_init.status.success(), "git diff init failed");
        for p in String::from_utf8_lossy(&diff_init.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            assert_eq!(
                p.trim(),
                "init/src/loader.rs",
                "init/ byte outside the stage_span re-aim: {p}"
            );
        }
    }
}
