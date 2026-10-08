//! Lane `w25-tcp-bulk`: host pins for the FIRST sustained
//! multi-segment TCP bulk transfer through the guest's real TCP
//! stack, proven end to end. Evidence carried verbatim in
//! `kernel/logs/w25-tcp-bulk/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved single-shot TCP: w23 the handshake + small
//! req/resp on :7, w24 the 3-segment HTTP exchange + multi-conn
//! concurrency on :80 -- every staged response fit the wire's
//! bounded 8x256 pending queue whole. This lane proves what none
//! of them could: a stream large enough (10 KiB across dozens of
//! seq-chained PSH|ACK segments) that the queue can only ever
//! hold a handful, so the response must be PUMPED -- staged
//! live as the guest drains -- while the guest's TCP stack does
//! real sliding seq/ack tracking and segment-boundary reassembly.
//! The persona connects :80, sends `GET /w25`, reads to the
//! peer's FIN mid-stream, and verifies the body byte-exact (a
//! position-mixed fill it re-derives + an FNV-1a fold both
//! sides print). The leg's `w15net done` census names the
//! verdict: `bsg` segments-served, `bby` bytes-delivered, `bos`
//! out-of-order count, `brt` retransmit count, `bak` the guest's
//! sliding-edge ACKs, `bfn` the closing FIN, `bsum` the fold.
//!
//! Scope: evidence + pins + docs + bookkeeping + the leg-side
//! w25 machinery (vmm_smoke is declared test domain) + the
//! persona's w25b block. ZERO kernel/src bytes; init/src carries
//! the stage_span re-aim the re-measured demand named (113
//! PT_LOAD + 16 stack + DDENV = demand 130, band 3888..4018).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_TCP_BULK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-tcp-bulk.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-tcp-bulk/carrier-release.host-smp1-m768.log";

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

    /// Parse a hex `key=0x..` census field (the FNV fold).
    fn field_hex(line: &str, name: &str) -> u64 {
        let Some(at) = line.find(name) else {
            return 0;
        };
        let v = line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0");
        u64::from_str_radix(v.trim_start_matches("0x"), 16).unwrap_or(0)
    }

    /// Parse `seq=0x.. n=NN` pairs out of one staged-segment log
    /// line -- returns (seq, payload_len).
    fn seg_fields(line: &str, from: usize) -> (u64, u64) {
        let rest = &line[from..];
        let seq = rest
            .split_whitespace()
            .next()
            .and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        let n = rest
            .find(" n=")
            .and_then(|a| {
                rest[a + 3..]
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
            })
            .unwrap_or(0);
        (seq, n)
    }

    /// The model-side bulk machinery and this lane's census
    /// fields are all present in the leg source.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25_BULK_PATH",
            "W25_BULK_LEN",
            "W25_BULK_SEG",
            "fn w25_bulk_byte",
            "fn w25_http_head",
            "fn w25_bulk_request",
            "fn w25_bulk_pump",
            "w25 bulk req n=",
            "w25 bulk hdr seq=",
            "w25 bulk seg seq=",
            "w25 bulk fin staged",
            " bsg=",
            " bby=",
            " bos=",
            " brt=",
            " bak=",
            " bsum=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The pump is fed from both sides: the frame tail (the
        // request's first fill + every ack-driven refill) and the
        // rx-drain pop (drain-side sustainment). Two call sites,
        // no third.
        assert_eq!(
            leg.matches("self.w25_bulk_pump()").count(),
            2,
            "w25_bulk_pump must be called exactly twice"
        );
    }

    /// The guest init carries the bulk-fetch scenario the
    /// evidence flows through (connect -> GET /w25 -> read to
    /// EOF -> byte-exact verify -> close).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_bulk_byte",
            "proc_col_val",
            "GET /w25 HTTP/1.0",
            "w25b connect",
            "w25b send",
            "w25b rx ",
            "status=%d clen=%d",
            "verify bad=%zu",
            "snmp retrans=%ld",
            "w25b close",
            "w25b done",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
    }

    /// THE GOAL: connect/estab -> the bulk request -> dozens of
    /// distinct seq-chained body segments -> guest reads to
    /// byte-exact completion -> FIN -> closed -> census.
    /// Verbatim markers, ordered.
    #[test]
    fn carrier_log_bulk_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25b connect pr=1 err=0",
            "w25b send rc=37",
            "w25 bulk req n=",
            "w25 bulk hdr seq=",
            "w25 bulk fin staged",
            "w25b rx total=",
            "w25b status=200 clen=10240 body=10240 eof=1 ok=1",
            "w25b verify bad=0 sum=",
            "w25b snmp retrans=",
            "w25b close rc=0",
            "w25b done",
            "w15net done:",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Order: connect -> req -> hdr -> fin staged -> rx done
        // -> verify -> close -> done -> teardown census.
        let conn = log.find("w25b connect pr=1").unwrap();
        let req = log.find("w25 bulk req n=").unwrap();
        let hdr = log.find("w25 bulk hdr seq=").unwrap();
        let fin = log.find("w25 bulk fin staged").unwrap();
        let rx = log.find("w25b rx total=").unwrap();
        let ok = log.find("w25b status=200").unwrap();
        let ver = log.find("w25b verify bad=0").unwrap();
        let cls = log.find("w25b close rc=0").unwrap();
        let done = log.find("w25b done").unwrap();
        assert!(
            conn < req
                && req < hdr
                && hdr < fin
                && fin < rx
                && rx < ok
                && ok < ver
                && ver < cls
                && cls < done,
            "bulk-proof order wrong"
        );
        // The stream itself: >= 10 body segments (the lane's bar;
        // the pin records the honest dozens), every one carrying
        // a DISTINCT seq that IS the chain edge -- seq[i] ==
        // seq[i-1] + n[i-1], and the first body segment follows
        // the staged headers exactly.
        let (hseq, hn) = {
            let l = log
                .lines()
                .find(|l| l.contains("w25 bulk hdr seq="))
                .unwrap_or("");
            let at = l.find("seq=").map(|a| a + 4).unwrap_or(0);
            seg_fields(l, at)
        };
        assert!(hseq != 0 && hn > 0, "hdr seq/n unparsed");
        let mut segs: Vec<(u64, u64)> = Vec::new();
        for l in log.lines() {
            if let Some(at) = l.find("w25 bulk seg seq=") {
                segs.push(seg_fields(l, at + "w25 bulk seg seq=".len()));
            }
        }
        assert!(
            segs.len() >= 10,
            "bulk needs >= 10 distinct segments, got {}",
            segs.len()
        );
        assert_eq!(
            segs[0].0,
            hseq.wrapping_add(hn as u64) & 0xffff_ffff,
            "first body seq must chain off the headers segment"
        );
        for w in segs.windows(2) {
            assert_eq!(
                w[1].0,
                w[0].0.wrapping_add(w[0].1) & 0xffff_ffff,
                "seq chain broken: {:?} -> {:?}",
                w[0],
                w[1]
            );
        }
        // The served payload total is the body length exactly.
        let served: u64 = segs.iter().map(|s| s.1).sum();
        assert_eq!(served, 10240, "served body bytes != 10240");
    }

    /// The `w15net done` census fields parse to the measured
    /// values -- segments-served, bytes-delivered, out-of-order
    /// count, retransmit count, the FIN flag, the sliding-ack
    /// count, and the fold that must equal the guest's own.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("bsg="))
            .last()
            .unwrap_or("");
        assert!(!line.is_empty(), "no bulk census line");
        // Dozens of seq-chained segments (>= the lane's 10 bar),
        // delivering exactly the 10 KiB body.
        assert!(field(line, "bsg=") >= 10, "bsg= must be >= 10");
        assert_eq!(field(line, "bby="), 10240);
        // The named counters, honest: no out-of-order stage, no
        // re-serve, the closing FIN staged, sliding-edge ACKs
        // observed while the stream flowed.
        assert_eq!(field(line, "bos="), 0);
        assert_eq!(field(line, "brt="), 0);
        assert_eq!(field(line, "bfn="), 1);
        assert!(field(line, "bak=") >= 1, "bak= must be >= 1");
        // Byte-exact across the whole stream: the wire's fold of
        // the SERVED body equals the guest's fold of the
        // RECEIVED body (a count alone could miss a swapped or
        // duplicated segment; the fold cannot).
        let ver = log
            .lines()
            .find(|l| l.contains("w25b verify bad="))
            .unwrap_or("");
        assert_eq!(field_hex(line, "bsum="), field_hex(ver, "sum="));
        assert_eq!(field(ver, "bad="), 0);
        // The guest stack's own view agrees: no retransmits, no
        // out-of-order queue events on its counters.
        let snmp = log
            .lines()
            .find(|l| l.contains("w25b snmp retrans="))
            .unwrap_or("");
        assert_eq!(field(snmp, "retrans="), 0);
        assert_eq!(field(snmp, "ofo="), 0);
        // The :80 close ledger moved for this session too --
        // hcl counts every server-then-guest FIN completion on
        // the port (w24's session + the w24mc pair precede it);
        // at least one means the bulk session's own close
        // landed.
        assert!(field(line, "hcl=") >= 1, "hcl= must be >= 1");
    }

    /// The stage_span re-aim the fused union's ELF named:
    /// 117 PT_LOAD + 16 stack + DDENV = declared demand 134,
    /// band 3888..4022, inside the fence (both sides
    /// solo-measured 116/133; the fused growths only
    /// partially overlap, netting +1 page).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-tcp-bulk)",
            "Demand = 117 + 16 + 1 = 134",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1715): limit: 4022->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-tcp-bulk",
            "w25_bulk_pump",
            "seq-chained",
            "GET /w25",
            "bsg",
            "bos",
            "brt",
            "bsum",
            "FIN",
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
            "w25-tcp-bulk",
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
        assert!(tracker.contains("| w25-tcp-bulk |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_tcp_bulk\"",
            "\"| w25-tcp-bulk |\"",
            "pub mod r_w25_tcp_bulk;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-tcp-bulk/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_tcp_bulk.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_tcp_bulk;"));
        assert!(successor_admits("| w25-tcp-bulk |"));
    }
}
