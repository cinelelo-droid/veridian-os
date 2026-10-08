//! Lane `w25-udp-datagram`: host pins for the FIRST UDP
//! datagram exchange through the guest's real UDP stack --
//! guest sendto() -> the wire's synthesized peer -> guest
//! recvfrom(), checksum-verified in BOTH directions. Evidence
//! carried verbatim in
//! `kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.log`.
//!
//! Every prior UDP touch was an out-only probe: w22's DHCP
//! discover (no reply expected), w23's echo-datagram leg on
//! :7, w24's DNS-53 stub and the w25tl rendezvous knock --
//! the wire consumed datagrams but never handed a checksum-
//! clean REPLY back to the guest's dgram socket. This lane
//! is the full round trip: the persona sends `W25UDQ` + a
//! lane nonce BE32 (10 bytes) to the synthesized peer at
//! 10.0.2.2:9525 (answer-on-demand -- the reply stages on the
//! observed request, never by time). The wire folds the
//! request's UDP checksum before parsing (a zero field is
//! RFC 768's no-checksum, skipped not dropped), echoes the
//! nonce inside `W25UD-REPLY` (15 bytes), fills the reply's
//! own checksum AND verify-folds the emitted datagram before
//! it stages -- the wire-side half of the verification. The
//! guest's UDP stack only delivers a clean-checksum datagram
//! to recvfrom(), so the returned datagram IS the inbound
//! verification, and recvfrom's peer tuple (10.0.2.2:9525)
//! names the exchange's other endpoint. The guest stack's
//! own ledger corroborates: the still-open socket's
//! /proc/net/udp row, and Udp InDatagrams/OutDatagrams each
//! advancing exactly one across the block. The `w25ud done:`
//! census names the verdict: `udq` requests observed, `uda`
//! answers staged, `udv` verify-folds clean (== uda), `udb`
//! malformed / `udk` bad-checksum / `udf` verify-fold
//! failures -- all zero.
//!
//! Scope: evidence + pins + docs + bookkeeping + the leg-side
//! w25ud machinery (vmm_smoke is declared test domain) + the
//! persona's w25ud block + the init/src stage_span re-aim the
//! re-measured demand named (the loader's own denial line:
//! demand 137 vs band 3888..4024 -> 3888..4025, inside the
//! fence). ZERO kernel/src bytes; ZERO shared/libveridian
//! bytes; init touched only at loader.rs.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UDP_DATAGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-udp-datagram.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.log";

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

    /// The model-side datagram machinery and this lane's
    /// census fields are all present in the leg source.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25UD_PORT",
            "W25UD_REQ",
            "W25UD_ANS",
            "fn w25ud_pkt",
            "w24_udp_cksum",
            "ud_q",
            "ud_a",
            "ud_v",
            "ud_b",
            "ud_k",
            "ud_f",
            "dport == W25UD_PORT",
            "w25ud req nonce=",
            "w25ud ans staged",
            "w25ud badq",
            "w25ud ckbad",
            "w25ud vfail",
            "w25ud done: udq=",
            " uda=",
            " udv=",
            " udb=",
            " udk=",
            " udf=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The guest init carries the datagram scenario the
    /// evidence flows through (socket -> sendto -> nonce ->
    /// recvfrom -> verify -> udpdump -> close -> Udp deltas).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25ud sock errno=",
            "recvfrom_wait",
            "sendto(",
            "SOCK_DGRAM",
            "'W', '2', '5', 'U', 'D', 'Q'",
            // Re-aim (corr-w25-udp-datagram): F-3 derives the
            // tx mark's fields -- the format is `nonce=0x%08x`
            // fed from the request's own bytes, no literal.
            "nonce=0x%08x",
            "(unsigned)req[6] << 24",
            "w25ud req=%s",
            "w25ud rx ",
            "peer=%u.%u.%u.%u:%u",
            "W25UD-REPLY",
            "ans ok=%d peerok=%d",
            "udpdump begin",
            "/proc/net/udp",
            "w25ud snmp ",
            "udp-delta in=%ld out=%ld",
            "w25ud close ",
            "w25ud done",
            "htons(9525)",
            "InDatagrams",
            "OutDatagrams",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
    }

    /// THE GOAL: sendto -> the wire folds the checksum and
    /// stages the echo -> recvfrom returns the reply with the
    /// peer tuple -> guest verify -> close -> census. Verbatim
    /// markers, ordered.
    #[test]
    fn carrier_log_datagram_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ud tx nonce=0x25da1e05 len=10",
            "w25ud req=57323555445125da1e05",
            "w25ud req nonce=0x25da1e05 sport=",
            "w25ud ans staged",
            "w25ud rx len=15 peer=10.0.2.2:9525",
            "w25ud ans=57323555442d5245504c5925da1e05",
            "w25ud ans ok=1 peerok=1",
            "w25ud udpdump begin",
            "w25ud close rc=0",
            "w25ud udp-delta in=1 out=1",
            "w25ud done",
            "w25ud done: udq=",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Order: the wire observes the request (folded clean)
        // and stages the reply -> the guest's recvfrom returns
        // it with the peer tuple -> the guest verifies magic +
        // nonce -> the mid-exchange udpdump and close -> the
        // stack's Udp deltas -> the park-time census. (The
        // guest's own `w25ud tx` mark lands AFTER the wire
        // events its sendto causes -- the guest resumes its
        // print only once the trap returns -- so it is a
        // standalone find, not an ordered link.)
        let wreq = log.find("w25ud req nonce=0x25da1e05 sport=").unwrap();
        let staged = log.find("w25ud ans staged").unwrap();
        let rx = log.find("w25ud rx len=15").unwrap();
        let ansok = log.find("w25ud ans ok=1").unwrap();
        let dump = log.find("w25ud udpdump begin").unwrap();
        let close = log.find("w25ud close rc=0").unwrap();
        let delta = log.find("w25ud udp-delta in=1 out=1").unwrap();
        // The w25ud census prints at EVERY w15net_done call
        // (an early all-zeros line rides the mid-run teardown
        // dump); the ordered link is the LAST one.
        let census = log.rfind("w25ud done: udq=").unwrap();
        assert!(
            wreq < staged
                && staged < rx
                && rx < ansok
                && ansok < dump
                && dump < close
                && close < delta
                && delta < census,
            "datagram-proof order wrong"
        );
    }

    /// The `w25ud done:` census fields parse to the measured
    /// values -- one request observed and folded clean, one
    /// answer staged, the emitted datagram verify-folded,
    /// zero anomalies.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .filter(|l| l.contains("w25ud done:") && l.contains("udq="))
            .last()
            .unwrap_or("");
        assert!(!line.is_empty(), "no w25ud census line");
        assert_eq!(field(line, "udq="), 1);
        assert_eq!(field(line, "uda="), 1);
        assert_eq!(field(line, "udv="), 1);
        assert_eq!(field(line, "udb="), 0);
        assert_eq!(field(line, "udk="), 0);
        assert_eq!(field(line, "udf="), 0);
    }

    /// The peer tuple the guest saw is the wire's sport the
    /// request carried: `lport=` (guest decimal) names the
    /// same ephemeral endpoint as the wire's `sport=` and the
    /// /proc/net/udp row's hex local port -- one exchange,
    /// three ledgers agreeing.
    #[test]
    fn guest_stack_ledger_honest() {
        let log = read_anchor(CARRIER_LOG);
        // The guest's tx line names the ephemeral port the
        // stack auto-bound for the sendto.
        let tx = log
            .lines()
            .find(|l| l.contains("w25ud tx nonce="))
            .unwrap_or("");
        let lport = field(tx, "lport=");
        assert!(lport > 0, "guest lport missing");
        // The wire's sport= names the same endpoint.
        let req = log
            .lines()
            .find(|l| l.contains("w25ud req nonce=") && l.contains("sport="))
            .unwrap_or("");
        assert_eq!(
            field(req, "sport="),
            lport,
            "wire sport must equal guest lport"
        );
        // The mid-exchange /proc/net/udp dump carries the
        // still-open socket's row: local 00000000:<lport hex>
        // st 07, and the Udp ledger advanced exactly one in
        // each direction.
        let at = log.find("w25ud udpdump begin").unwrap();
        let tail = &log[at..];
        let end = tail.find("w25ud close rc=").unwrap_or(tail.len());
        let dump = &tail[..end];
        let lport_hex = format!(":{lport:04X}");
        assert!(
            dump.contains(lport_hex.as_str()),
            "udpdump missing the :{lport:04X} row"
        );
        let has_udp_row = dump
            .lines()
            .any(|l| l.contains(lport_hex.as_str()) && l.contains(" 07 "));
        assert!(has_udp_row, "no UDP (07) row for :{lport:04X}");
        let delta = log
            .lines()
            .find(|l| l.contains("w25ud udp-delta"))
            .unwrap_or("");
        assert_eq!(field(delta, "in="), 1, "InDatagrams delta must be 1");
        assert_eq!(field(delta, "out="), 1, "OutDatagrams delta must be 1");
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-udp-datagram",
            "w25ud_pkt",
            "sendto",
            "recvfrom",
            "checksum",
            "W25UD_PORT",
            "udq",
            "udv",
            "InDatagrams",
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
            "w25-udp-datagram",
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
            tracker.contains("| w25-udp-datagram |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_udp_datagram\"",
            "\"| w25-udp-datagram |\"",
            "pub mod r_w25_udp_datagram;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-udp-datagram/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_udp_datagram.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_udp_datagram;"));
        assert!(successor_admits("| w25-udp-datagram |"));
    }

    /// The stage_span re-aim the union ELF's demand named:
    /// the loader's own denial line on this tree measured
    /// demand 137 against the w25-tcp-listen band 3888..4024
    /// ("staging demand 137 exceeds declared span
    /// 3888..4024; denied") -- one more page inside the same
    /// fence, band 3888..4025.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor("init/src/loader.rs");
        for needle in ["limit: 4096", "Re-aim (w25-udp-datagram)", "demand 137"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1718): limit: 4025->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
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
