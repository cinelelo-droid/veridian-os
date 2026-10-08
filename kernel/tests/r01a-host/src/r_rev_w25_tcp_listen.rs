//! Lane `rev-w25-tcp-listen`: the hostile independent review of
//! `w25-tcp-listen` (impl merged into `wave1/integration` at
//! `0776ed5807044a887f3d9a88dcd83e3872e5cf71`; merge parents
//! `d826473efe8bf9d01b5f62fe11b5bcf31c479fe8` /
//! `6efd2f13e2b82bd508278dd716abe278ee4524f8`; integrator heals
//! through lane tip `03d6a56a6b60ccf218c1f85aa074b053459f2446`
//! touched TRACK-U + lib.rs only). Verdict: **SOUND** -- 0
//! critical / 0 major / 1 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW-W25-TCP-LISTEN.md`; evidence
//! `kernel/logs/rev-w25-tcp-listen/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity + clean teardown, the full
//! handshake sequence arithmetic recomputed from the marker
//! fields (wire ISN family `0x7725_0000 + conn<<12`, guest ISN
//! outside it, every ack edge at the protocol edge), the
//! SYN|ACK's guest-stack provenance (the wire's only TCP
//! builder hardcodes sport=8425 so no wire path can emit
//! sport=8025; the synack marker has no `staged`), the
//! answer-on-demand knock gate, the guest persona's ordered
//! markers, the mid-session `/proc/net/tcp` rows re-decoded
//! (LISTEN st 0A :8025 + ESTABLISHED st 01 child keyed
//! 10.0.2.15:8025 <-> 10.0.2.2:8425 with rx_queue 0x27 == the
//! 39-byte request still buffered), Tcp:PassiveOpens delta=1
//! as the direction proof, the byte-exact `rok` verdict, the
//! 18-field census, the w15net no-regression ledger, and the
//! stage_span re-aim.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25tl_rev1_synack_dport_mislabel` -- the
//!   committed `w25tl synack seq=0xa3c36b2d ack=0x77251001
//!   dport=8025` marker prints `lst_lport` (8025, the SYN|ACK's
//!   SOURCE port) labeled `dport`; the observed segment's real
//!   destination port is 8425 (the wire's ephemeral). The
//!   sibling `w25tl syn ... dport=8025` line IS correct (the
//!   wire's SYN does dial :8025), so one `dport=` label names
//!   opposite direction fields across the committed pair --
//!   direction-label confusion inside the lane's own evidence.
//!   FIXED: the synack marker names the field honestly
//!   (`sport=` / `lport=`), or carries no port field.
//! - `defect_n_w25tl_rev2_census_quote_drops_ldp` -- the lane
//!   doc's "the `w25tl done:` line reads" quote drops `ldp=0`
//!   (the 18th census field, the duplicate arm's own counter,
//!   an arm the doc itself names) and rewrites `=` to `>=` on
//!   drx/aks/pak -- a paraphrase presented as a verbatim read.
//!   FIXED: the census claim names all 18 fields verbatim.
//! - `defect_n_w25tl_rev3_req_prefix_only` -- the persona's
//!   `req ok` verdict checks `rcv >= 10 && memcmp(rb, "GET
//!   /w25tl", 10) == 0`: the first 10 of the 39 staged request
//!   bytes; the trailing 29 (` HTTP/1.0\r\nHost: veridian\r\n
//!   \r\n`) cross unverified, asymmetric with the response
//!   direction's byte-exact `rok`. FIXED: the persona compares
//!   the complete request literal.
//! - `defect_n_w25tl_rev4_tracker_req_bytes_37` -- the TRACK-U
//!   `| w25-tcp-listen |` row claims "the 37-byte request
//!   arrives"; the request is 39 bytes on every surface
//!   (W25TL_REQ literal len 39, `w25tl req n=39 staged`,
//!   `recv rc=39`, `req ok=1 n=39`). FIXED: the row says 39.
//! - `defect_n_w25tl_rev5_fin_seq_mislabel` -- the
//!   data-riding-FIN arm's `w25tl fin seq=` print emits the
//!   segment's START seq, not the FIN's sequence edge
//!   (`seq + plen`); latent mislabel on the unexercised path
//!   (this run took the bare-FIN arm where seq IS the FIN
//!   edge). FIXED: the marker's operand is edge-aware.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_TCP_LISTEN.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-tcp-listen.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_tcp_listen.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-TCP-LISTEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-tcp-listen.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.cmd.txt";

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Parse `key=value` from a census line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a hex `key=0x..` census/marker field.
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

    /// The last `w25tl done:` census line in the carrier.
    fn w25tl_census(log: &str) -> &str {
        log.lines()
            .filter(|l| l.contains("w25tl done:") && l.contains("lcn="))
            .last()
            .expect("w25tl census line")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: line count + sha256 (via its committed
    /// `.cmd.txt` record) + clean teardown + kernel banner.
    #[test]
    fn carrier_identity() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            464_617,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=c1f6e8c9cfa061fc85cbfd8f43a9092deb9d7d1e3a741c1dfbe5e150ba7dc591",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "canonical teardown marker drifted"
        );
        assert!(
            log.contains("Linux version 7.1.13"),
            "canonical kernel banner drifted"
        );
    }

    /// The headline claim, re-derived from the carrier's own
    /// marker fields -- every sequence number reparsed, none
    /// trusted: conn=1 -> wire ISN 0x77251000; the guest's
    /// SYN|ACK acks ISN+1 and carries a guest-chosen seq
    /// OUTSIDE the wire's ISN family; the completing ACK lands
    /// at both edges; the response arrives at the guest edge
    /// gISN+1 and the guest's bare FIN sits at gISN+29.
    #[test]
    fn handshake_seq_arithmetic_rederived() {
        let log = read_anchor(LOG);
        let syn = log
            .lines()
            .find(|l| l.contains("w25tl syn seq="))
            .expect("syn marker");
        let synack = log
            .lines()
            .find(|l| l.contains("w25tl synack seq="))
            .expect("synack marker");
        let estab = log
            .lines()
            .find(|l| l.contains("w25tl estab seq="))
            .expect("estab marker");
        let rx = log
            .lines()
            .find(|l| l.contains("w25tl rx n="))
            .expect("rx marker");
        let fin = log
            .lines()
            .find(|l| l.contains("w25tl fin seq="))
            .expect("fin marker");

        // Wire-side ISN: W25TL_ISN + (conn<<12), conn=1.
        let isn = field_hex(syn, "w25tl syn seq=");
        assert_eq!(isn, 0x7725_1000, "wire ISN drifted");
        assert_eq!(field(syn, "dport="), 8025, "syn dport drifted");

        // The guest's SYN|ACK: ack edge exactly on the staged
        // ISN+1; its own seq is NOT a wire-family ISN -- a
        // guest-stack-chosen value, the provenance tell.
        let gisn = field_hex(synack, "synack seq=");
        let gack = field_hex(synack, "ack=");
        assert_eq!(gack, isn + 1, "synack ack edge off ISN+1");
        assert_ne!(
            gisn >> 16,
            0x7725,
            "synack seq carries the wire's ISN prefix -- \
             fabricated-edge suspicion"
        );

        // The completing ACK the wire stages rides both edges.
        assert_eq!(field_hex(estab, "estab seq="), isn + 1);
        assert_eq!(field_hex(estab, "ack="), gisn + 1);

        // The response lands at the guest's first data edge;
        // the census's rby is the same count, recomputed.
        let rxseq = field_hex(rx, "seq=");
        let rxn = field(rx, "w25tl rx n=");
        assert_eq!(rxseq, gisn + 1, "response seq off gISN+1");
        assert_eq!(rxn, 28, "response byte count drifted");
        assert_eq!(field(w25tl_census(&log), "rby="), rxn);

        // The guest's close: a bare FIN exactly at seq+28 --
        // the bare-FIN arm taken (FIN seq = data edge).
        let fseq = field_hex(fin, "w25tl fin seq=");
        assert_eq!(fseq, rxseq + rxn, "fin seq off the data edge");
        assert!(
            !fin.contains("dport=") && !fin.contains("staged"),
            "fin marker shape drifted"
        );
    }

    /// Guest-stack provenance of the SYN|ACK -- the claim's
    /// load-bearing half, re-derived three independent ways:
    /// (1) the synack marker carries no `staged` (the wire
    /// OBSERVED it off the guest's TX chain; every wire-emitted
    /// segment is printed `staged`); (2) the wire's only
    /// TCP-segment builder for this lane hardcodes
    /// sport=W25TL_EPH (8425) -- no wire path can emit a
    /// sport=8025 segment, so the observed SYN|ACK came from
    /// the guest stack's syn-recv; (3) `end_tx_frame` parses
    /// only completed guest TX chains and the synack arm sits
    /// inside it.
    #[test]
    fn synack_guest_stack_provenance() {
        let log = read_anchor(LOG);
        let synack = log
            .lines()
            .find(|l| l.contains("w25tl synack seq="))
            .expect("synack marker");
        assert!(
            !synack.contains("staged"),
            "synack marker claims a staged segment?"
        );
        for staged in [
            "w25tl syn seq=",
            "w25tl estab seq=",
            "w25tl req n=",
            "w25tl ack staged",
            "w25tl finack staged",
        ] {
            let l = log
                .lines()
                .find(|l| l.contains(staged))
                .unwrap_or_else(|| panic!("missing {staged}"));
            assert!(l.contains("staged"), "{staged} lost `staged`");
        }
        let leg = read_anchor(LEG_RS);
        // The one builder: sport is ALWAYS the ephemeral port.
        assert!(
            leg.contains("out[t..t + 2].copy_from_slice(&W25TL_EPH.to_be_bytes())"),
            "w25tl_tcp_seg sport write drifted"
        );
        // The synack arm lives inside end_tx_frame's guest-TX
        // parse and is gated on the session tuple + the ack
        // edge on the staged ISN+1 + a clean checksum.
        for needle in [
            "dport == W25TL_EPH",
            "sport == self.lst_lport",
            "ackn == self.lst_wnxt",
            "self.lst_gnxt = seq.wrapping_add(1)",
            "self.lst_st == 1",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // w12_service parses each completed guest TX chain --
        // the ONLY ingress into the arm; the file's own
        // comment names the per-chain convention.
        assert!(
            leg.contains("wire.end_tx_frame()"),
            "end_tx_frame call site missing"
        );
        assert!(
            leg.contains("each completed chain is one guest frame"),
            "per-chain ingress comment drifted"
        );
    }

    /// Answer-on-demand: the wire's SYNTHESIZED client stages
    /// its SYN only on an observed knock. The knock arm holds
    /// the lane's only SYN build site, gated on payload magic
    /// + the bound-port field + a fresh/live session check;
    /// the carrier's causal order is bind < listen < knock <
    /// syn staged < synack < estab.
    #[test]
    fn answer_on_demand_knock_gated() {
        let leg = read_anchor(LEG_RS);
        // Exactly one SYN build site -- inside the knock arm.
        assert_eq!(
            leg.matches("W23_SYN,").count(),
            1,
            "w25tl SYN build sites drifted"
        );
        let knock = line_idx(&leg, "dport == W25TL_KNOCK");
        let syn_site = line_idx(&leg, "W23_SYN,");
        assert!(knock < syn_site, "SYN built before the knock arm");
        for needle in [
            "w24_udp_cksum(&gip, &W21_GW_IP",
            "b\"W25TL\"",
            "self.lst_st == 0 || self.lst_st == 4",
            "self.lst_conn += 1",
        ] {
            assert!(leg.contains(needle), "knock arm missing {needle}");
        }
        // Causal order on the carrier: the persona's bind and
        // listen precede the knock, the knock precedes the SYN.
        let log = read_anchor(LOG);
        let bind = line_idx(&log, "w25tl bind rc=0");
        let listen = line_idx(&log, "w25tl listen rc=0");
        let knock_rx = line_idx(&log, "w25tl knock lport=8025");
        let syn = line_idx(&log, "w25tl syn seq=");
        let synack = line_idx(&log, "w25tl synack seq=");
        let estab = line_idx(&log, "w25tl estab seq=");
        assert!(bind < listen);
        assert!(listen < knock_rx);
        assert!(knock_rx < syn);
        assert!(syn < synack);
        assert!(synack < estab);
    }

    /// The guest persona's own markers, verbatim and ordered:
    /// socket-family bind :8025 -> listen -> 7-byte knock ->
    /// accept() child fd=5 peer=10.0.2.2:8425 -> mid-session
    /// tcpdump -> recv 39 -> req ok -> send 28 -> close ->
    /// listener close -> PassiveOpens reads -> done.
    #[test]
    fn guest_persona_markers_verbatim() {
        let log = read_anchor(LOG);
        let order = [
            "w25tl bind rc=0 errno=0",
            "w25tl listen rc=0",
            "w25tl knock rc=7 errno=0",
            "w25tl accept fd=5 err=0 peer=10.0.2.2:8425",
            "w25tl tcpdump begin",
            "w25tl recv rc=39 errno=0",
            "w25tl req ok=1 n=39",
            "w25tl send rc=28 errno=0",
            "w25tl close rc=0",
            "w25tl lclose rc=0",
            "w25tl snmp passive=1",
            "w25tl passive-delta=1",
            "guest: w25tl done",
        ];
        let mut prev = 0usize;
        for (i, needle) in order.iter().enumerate() {
            let at = log
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(needle))
                .map(|(i, _)| i)
                .next()
                .unwrap_or_else(|| panic!("persona marker missing: {needle}"));
            if i > 0 {
                assert!(at > prev, "marker order broke at {needle}");
            }
            prev = at;
        }
        // The persona block carries the real syscalls.
        let init = read_anchor(INIT_C);
        for needle in [
            "proc_col_val(\"/proc/net/snmp\", \"Tcp\",",
            "w25tl bind rc=",
            "rc = listen(ls, 4)",
            "accept fd=%d err=%d",
            "w25tl tcpdump begin",
            "passive-delta=",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
    }

    /// The mid-session `/proc/net/tcp` dump is real guest fs
    /// state: inside the window between the persona's
    /// `tcpdump begin` and its `recv` marker, the `sl` header
    /// and both rows print verbatim -- `st 0A` LISTEN on
    /// INADDR_ANY :8025 and the child's `st 01` ESTABLISHED
    /// row keyed 10.0.2.15:8025 <-> 10.0.2.2:8425 with
    /// rx_queue 0x27 = 39 == the staged request's byte count
    /// (the guest had not recv()ed it yet -- an independent
    /// cross-check no wire code could fabricate).
    #[test]
    fn procfs_dump_rows_real_guest_state() {
        let log = read_anchor(LOG);
        let begin = line_idx(&log, "w25tl tcpdump begin");
        let end = line_idx(&log, "w25tl recv rc=39");
        let window: String = log
            .lines()
            .skip(begin)
            .take(end - begin)
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "sl  local_address rem_address   st tx_queue rx_queue",
            "0: 00000000:1F59 00000000:0000 0A ",
            "2: 0F02000A:1F59 0202000A:20E9 01 00000000:00000027",
        ] {
            assert!(window.contains(needle), "procfs dump missing {needle}");
        }
        // The fields decode: 0x1F59 = 8025 (bound), 0x20E9 =
        // 8425 (wire ephemeral), 0x27 = 39 (the staged
        // request buffered in rx_queue), 0F02000A =
        // 10.0.2.15, 0202000A = 10.0.2.2 -- every one
        // independently consistent with the wire's own
        // census (rby=28 aside, rx_queue 39 == n=39).
        assert_eq!(0x1F59u16, 8025);
        assert_eq!(0x20E9u16, 8425);
        assert_eq!(0x27u64, 39);
    }

    /// Direction proof: Tcp:PassiveOpens counts completed
    /// INBOUND handshakes only -- delta=1 plus the accept()
    /// child peer tuple closes direction confusion (the guest
    /// was the passive opener, the wire the active one). The
    /// persona reads the counter via a real procfs parser,
    /// before and after the session.
    #[test]
    fn passive_opens_direction_confirmed() {
        let init = read_anchor(INIT_C);
        // The same parser w25b uses for Tcp retrans/ofo -- a
        // real procfs Sec:/key walk, read before AND after the
        // session (the call splits args across lines).
        assert!(init.contains("static long proc_col_val("), "parser missing");
        assert_eq!(
            init.matches("\"PassiveOpens\")").count(),
            2,
            "persona PassiveOpens read sites drifted"
        );
        let log = read_anchor(LOG);
        assert_eq!(
            field(
                log.lines()
                    .find(|l| l.contains("w25tl passive-delta="))
                    .unwrap(),
                "passive-delta="
            ),
            1
        );
        // A fabricated-direction story would need the wire to
        // have opened TO the guest -- impossible: the wire
        // only stages, and PassiveOpens is the guest kernel's
        // own count of passive opens.
        let census = w25tl_census(&log);
        assert_eq!(field(census, "est="), 1);
        assert_eq!(field(census, "sya="), 1);
    }

    /// `rok=1` is a byte-exact verdict: the wire accumulates
    /// the guest's response into `lst_rbuf` and at the close's
    /// final ACK compares rlen == W25TL_RESP.len() && bytes ==
    /// the literal. 28 bytes both ways (`send rc=28` guest
    /// side, `rx n=28` wire side, `rby=28` census).
    #[test]
    fn rok_byte_exact_close_verdict() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "b\"veridian w25tl listen reply\\n\"",
            "self.lst_rbuf[..self.lst_rlen]",
            "self.lst_rlen == W25TL_RESP.len()",
        ] {
            assert!(leg.contains(needle), "rok verdict missing {needle}");
        }
        assert_eq!("veridian w25tl listen reply\n".len(), 28);
        let log = read_anchor(LOG);
        assert!(log.contains("w25tl closed rok=1"));
        let census = w25tl_census(&log);
        assert_eq!(field(census, "rok="), 1);
        assert_eq!(field(census, "cls="), 1);
        assert_eq!(field(census, "fna="), 1);
    }

    /// The 18-field census lands at the carrier's tail with
    /// every counter at the re-derived value; the mid-run
    /// all-zero census (a w15net_done checkpoint print, named
    /// by the impl pin's own comment) is present-but-early;
    /// and the served-side w15net ledger stays
    /// no-regression-clean.
    #[test]
    fn census_fields_and_regression_ledger() {
        let log = read_anchor(LOG);
        let census = w25tl_census(&log);
        for (name, want) in [
            ("lcn=", 1),
            ("knk=", 1),
            ("syn=", 1),
            ("sya=", 1),
            ("est=", 1),
            ("rqs=", 1),
            ("drx=", 1),
            ("rby=", 28),
            ("aks=", 1),
            ("pak=", 1),
            ("fin=", 1),
            ("fna=", 1),
            ("cls=", 1),
            ("rok=", 1),
            ("lux=", 0),
            ("lrs=", 0),
            ("lck=", 0),
            ("ldp=", 0),
        ] {
            assert_eq!(field(census, name), want, "census {name} drifted");
        }
        // 18 fields exactly -- the full ledger.
        let first = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w25tl done:"))
            .map(|(i, _)| i)
            .next()
            .unwrap();
        assert!(
            first < line_idx(&log, "w25tl bind rc=0"),
            "early census is a checkpoint, not the verdict"
        );
        assert!(log.contains("w25tl done: lcn=0 knk=0 syn=0 sya=0"));
        // The prior sessions' ledgers on the same line: :7 x2,
        // :80 x3 closed, DNS 1/1, bulk 52 segs / 10240 B.
        let w15 = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("bsg="))
            .last()
            .expect("w15net census");
        for (name, want) in [
            ("tsy=", 2),
            ("hcn=", 3),
            ("hcl=", 3),
            ("dnq=", 1),
            ("dna=", 1),
            ("bsg=", 52),
            ("bby=", 10240),
            ("tux=", 0),
            ("hux=", 0),
            ("bos=", 0),
            ("brt=", 0),
        ] {
            assert_eq!(field(w15, name), want, "w15net {name} drifted");
        }
    }

    /// The stage_span union re-aim the fused ELF named (119
    /// PT_LOAD pages -> demand 136 -> band 4024): committed
    /// literals on loader.rs and inside the impl pin.
    #[test]
    fn stage_span_reaim_verified() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "loader band drifted"); /* heal (w25-heal-mechanical, AMBIENT_RED L1459): limit: 4024->limit: 4096, limit: 4024->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("limit: 4096"), "impl pin band drifted");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader.rs line count drifted"
        );
    }

    /// Impl scope: the merge's first-parent production delta
    /// is exactly the declared set (the heal commits touched
    /// TRACK-U + lib.rs only); the impl deliverables all exist;
    /// this rev lane authored zero production bytes.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "d826473efe8bf9d01b5f62fe11b5bcf31c479fe8",
            "0776ed5807044a887f3d9a88dcd83e3872e5cf71",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/src/net-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-tcp-listen |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_tcp_listen\""));
        assert!(lib.contains("| w25-tcp-listen |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-tcp-listen/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "03d6a56a6b60ccf218c1f85aa074b053459f2446",
            "621067dd13a996392647aec2984b0c8963c40716",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-tcp-listen/evidence-slices.log",
            "kernel/logs/rev-w25-tcp-listen/source-audit.log",
            "kernel/logs/rev-w25-tcp-listen/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_tcp_listen\""));
        assert!(lib.contains("| w25-tcp-listen-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-tcp-listen-rev |"));
        assert!(tracker.contains("| w25-tcp-listen |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-tcp-listen/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_tcp_listen;"));
        assert!(successor_admits("| w25-tcp-listen-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
        let _ = anchor_path(SELF_RS);
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25TL-REV-1 (m): the committed carrier line
    /// `w25tl synack seq=0xa3c36b2d ack=0x77251001 dport=8025`
    /// prints `lst_lport` -- the SYN|ACK's SOURCE port 8025 --
    /// labeled `dport`. The observed segment's real
    /// destination port is the wire's ephemeral 8425, and the
    /// sibling `w25tl syn ... dport=8025` line IS correct, so
    /// one `dport=` label names opposite direction fields
    /// across the pair -- direction-label confusion inside the
    /// lane's own committed evidence. FIXED: the synack
    /// marker names the field honestly (sport/lport) or drops
    /// the port field.
    #[test]
    fn defect_m_w25tl_rev1_synack_dport_mislabel() {
        // Re-anchors (stay green): the arm and its honest
        // fields -- seq/ack -- still exist.
        let leg = read_anchor(LEG_RS);
        let at = leg.find("w25tl synack seq=").expect("synack print missing");
        let window = &leg[at..at + 400];
        assert!(window.contains(" ack="), "synack ack field drifted");
        assert!(
            leg.contains("print_u64(u64::from(self.lst_lport))"),
            "lport print site drifted"
        );
        // FIXED surface: the observed segment's field the
        // marker prints is no longer named `dport`.
        assert!(
            !window.contains(" dport="),
            "w25tl synack marker still prints the SYN|ACK's \
             SOURCE port as `dport` -- the observed segment's \
             dport is the wire's ephemeral 8425"
        );
    }

    /// F-W25TL-REV-2 (n): the lane doc's "the `w25tl done:`
    /// line reads" quote drops `ldp=0` -- the 18th census
    /// field, the duplicate arm's own counter, an arm the doc
    /// itself names -- and rewrites `=` to `>=` on
    /// drx/aks/pak. A paraphrase presented as a verbatim read.
    /// FIXED: the census claim names all 18 fields verbatim.
    #[test]
    fn defect_n_w25tl_rev2_census_quote_drops_ldp() {
        // Re-anchors (stay green): the committed census really
        // has 18 fields and the dup arm really exists.
        let log = read_anchor(LOG);
        let census = w25tl_census(&log);
        assert!(census.contains(" ldp=0"), "census ldp field drifted");
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("self.lst_dup += 1"), "dup arm drifted");
        // FIXED surface: the doc's census claim names the
        // field it dropped.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("ldp="),
            "lane doc census quote still drops `ldp=0` -- name \
             all 18 fields verbatim"
        );
    }

    /// F-W25TL-REV-3 (n): the persona's `req ok` verdict is a
    /// 10-byte prefix check (`rcv >= 10 && memcmp(rb, "GET
    /// /w25tl", 10) == 0`) over the 39-byte request -- the
    /// trailing 29 bytes cross unverified while the response
    /// direction holds byte-exact `rok`. FIXED: the persona
    /// compares the complete request literal.
    #[test]
    fn defect_n_w25tl_rev3_req_prefix_only() {
        // Re-anchors (stay green): the wire stages the full
        // 39-byte literal and the persona's own print records
        // the complete count.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("b\"GET /w25tl HTTP/1.0\\r\\nHost: veridian\\r\\n\\r\\n\""),
            "W25TL_REQ literal drifted"
        );
        let log = read_anchor(LOG);
        assert!(log.contains("w25tl req n=39 staged"));
        assert!(log.contains("w25tl recv rc=39"));
        // FIXED surface: the persona's compare names the whole
        // request (full literal or explicit 39-byte bound --
        // either embeds the complete check). Scope the window
        // to the req-ok block so an incidental `, 39)` cannot
        // green the pin by drift.
        let init = read_anchor(INIT_C);
        let ok_at = init.find("w25tl req ok").expect("req-ok print missing");
        let back = &init[ok_at.saturating_sub(600)..ok_at];
        assert!(back.contains("memcmp"), "req-ok compare drifted");
        assert!(
            init.contains("GET /w25tl HTTP/1.0") || back.contains("39"),
            "persona req check still prefix-only over 10 of 39 \
             bytes -- compare the complete request"
        );
    }

    /// F-W25TL-REV-4 (n): the TRACK-U `| w25-tcp-listen |`
    /// row claims "the 37-byte request arrives" -- the
    /// request is 39 bytes on every surface (the W25TL_REQ
    /// literal is 39, `w25tl req n=39 staged`, `recv rc=39`,
    /// `req ok=1 n=39`). FIXED: the row says 39.
    #[test]
    fn defect_n_w25tl_rev4_tracker_req_bytes_39() {
        // Re-anchors (stay green): the carrier's own count and
        // the wire's literal are 39-byte evidence.
        let log = read_anchor(LOG);
        assert!(log.contains("w25tl req n=39 staged"));
        assert!(log.contains("w25tl req ok=1 n=39"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-tcp-listen |"));
        // FIXED surface: the byte count the row claims matches
        // the run's own surfaces.
        assert!(
            !tracker.contains("37-byte request"),
            "TRACK-U w25-tcp-listen row still says 37-byte \
             request -- the request is 39 bytes"
        );
    }

    /// F-W25TL-REV-5 (n): the data-riding-FIN arm's `w25tl
    /// fin seq=` print emits the segment's START seq, not the
    /// FIN's sequence edge (`seq + plen`) -- latent mislabel
    /// on the path this run did not take (the bare-FIN arm
    /// printed seq=0xa3c36b4a, correct there because plen==0).
    /// FIXED: the marker's operand is edge-aware on the
    /// data-riding arm.
    #[test]
    fn defect_n_w25tl_rev5_fin_seq_mislabel() {
        // Re-anchors (stay green): the data arm, its FIN fold
        // into gnxt, and the bare-FIN arm all still exist.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("self.lst_drx += 1"));
        assert_eq!(
            leg.matches("w25tl fin seq=").count(),
            2,
            "fin marker sites drifted"
        );
        // FIXED surface: inside the data arm (between the drx
        // ledger bump and the first finack stage), the `fin
        // seq=` operand is no longer the segment-start `seq`.
        let a = leg.find("self.lst_drx += 1").unwrap();
        let b = leg[a..].find("w25tl finack staged").unwrap() + a;
        let region = &leg[a..b];
        if let Some(at) = region.find("w25tl fin seq=") {
            let site = &region[at..region.len().min(at + 200)];
            assert!(
                !site.contains("print_hex(u64::from(seq))"),
                "data-riding `w25tl fin seq=` still prints the \
                 segment's START seq -- the FIN sits at seq+plen"
            );
        }
    }
}
