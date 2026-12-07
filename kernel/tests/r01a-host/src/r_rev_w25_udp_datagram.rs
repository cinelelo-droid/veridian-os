//! Lane `rev-w25-udp-datagram`: the hostile independent review
//! of `w25-udp-datagram` (impl merged into `wave1/integration`
//! at `077ec7088` -- merge parents `b202c7d21` / `4ed8327e3`).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W25-UDP-DATAGRAM.md`; evidence
//! `kernel/logs/rev-w25-udp-datagram/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `3999ab7a..3417`, 485,931
//! lines, `iter1_terminal_marker=observed`, `marker_misses=0`,
//! Re-aim (corr-w25-udp-datagram): the lane re-emitted the
//! carrier on the merged tip; sha/lines/ephemeral re-derived
//! from the new committed log).
//! clean SYS_PROCESS_EXIT teardown), the full mark chain +
//! ordering (req-fold -> ans staged -> tx -> req=hex -> rx+peer
//! -> ans=hex -> ok -> udpdump -> close -> snmp -> delta ->
//! census), byte-exact payload decodes (req = `W25UDQ`+nonce
//! BE32 10B, ans = `W25UD-REPLY`+nonce 15B, echo bound to
//! req+6), the wire's raw frame counters diffed against the
//! w25-tcp-listen carrier (txb +52 = the request frame, rxb +57
//! = the reply, txc/rxf +1 -- one frame each way, independent
//! of every w25ud mark), the live census counters (early
//! all-zeros emission), the checksum-both-ways mechanism
//! (NET_FEATURES offers MAC|STATUS only -- no offload either
//! direction; the arm folds before parse and verify-folds
//! before staging), the guest-stack ledger (sport==lport==45209,
//! `:B099` st-07 row, udp-delta in=1 out=1), the absent ICMP
//! leg (doc-named residual, honestly unclaimed), and the
//! loader arm == 5_218 live recount + `limit: 4028` demand 140
//! (union re-aim on the mount-fs/fileio/mmap merge).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25ud_rev1_tracku_pin_count_off_by_one` -- the
//!   `| w25-udp-datagram |` TRACK-U row claims "11 tests"; the
//!   pin file carries exactly 10 `#[test]` fns and the lane's
//!   own sidecar records "own 9/10 green". FIXED: the row names
//!   the real count.
//! - `defect_n_w25ud_rev2_nonce_template_overclaim` -- the
//!   `W25UD_ANS` comment claims "a staged template could never
//!   carry the guest's drawn value"; the nonce is a
//!   compile-time constant (`0x25da1e05` baked into the
//!   persona's `req[]`), so a template could carry it -- the
//!   honest claim is the extract-and-echo mechanism itself.
//!   FIXED: the comment names the echo mechanism, not nonce
//!   unpredictability.
//! - `defect_n_w25ud_rev3_tx_mark_literal_fields` -- the
//!   persona's `w25ud tx` mark prints `nonce=0x25da1e05
//!   len=%u`, both compile-time literals (format constant +
//!   `sizeof req`), among the measured `rc=`/`lport=` fields.
//!   FIXED: `len` names the sendto result or the literals are
//!   dropped.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UDP_DATAGRAM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-udp-datagram.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_udp_datagram.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-UDP-DATAGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-udp-datagram.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.cmd.txt";
    const TCP_LOG: &str = "kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.log";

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

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Decode a `key=<hex>` mark field to bytes.
    fn hex_bytes(line: &str, name: &str) -> Vec<u8> {
        let at = line.find(name).expect("hex field missing");
        let v: String = line[at + name.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        (0..v.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&v[i..i + 2], 16).unwrap_or(0))
            .collect()
    }

    /// The LAST census line carrying `key` on `log`.
    fn last_census<'a>(log: &'a str, key: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(key))
            .last()
            .unwrap_or_else(|| panic!("no census line carrying {key}"))
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, the
    /// `.cmd.txt` iter/marker claims, kernel banner, teardown.
    #[test]
    fn carrier_identity() {
        let log = read_anchor(LOG);
        // Re-aim (corr-w25-udp-datagram): the re-emitted carrier
        // is 485,931 lines (485,927 at review; +4 run variance).
        assert_eq!(log.lines().count(), 485_931, "carrier line count");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(LOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        assert!(
            // Re-aim (corr-w25-udp-datagram): sha of the
            // carrier re-emitted on the merged tip.
            sha.starts_with("3999ab7a6cd97886a4676215bec19d38aaeb6d01e938c7eb6344cbe1d5fc3417"),
            "carrier sha256 drifted: {sha}"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=3999ab7a6cd97886a4676215bec19d38aaeb6d01e938c7eb6344cbe1d5fc3417"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The mark chain verbatim + the causal order: wire folds ->
    /// ans staged -> guest tx -> wire payload -> recvfrom+peer ->
    /// reply payload -> verify -> udpdump -> close -> snmp ->
    /// delta -> census. `tx` is unordered vs the wire marks (the
    /// guest resumes its print when the trap returns).
    #[test]
    fn datagram_chain_verbatim() {
        let log = read_anchor(LOG);
        for needle in [
            // Re-aim (corr-w25-udp-datagram): the ephemeral is
            // auto-bound per run; the re-emitted carrier bound
            // 45209 (45306 at review).
            "w25ud req nonce=0x25da1e05 sport=45209",
            "w25ud ans staged",
            "w25ud tx nonce=0x25da1e05 len=10 lport=45209 rc=10",
            "w25ud req=57323555445125da1e05",
            "w25ud rx len=15 peer=10.0.2.2:9525",
            "w25ud ans=57323555442d5245504c5925da1e05",
            "w25ud ans ok=1 peerok=1",
            "w25ud udpdump begin",
            "w25ud close rc=0",
            "w25ud snmp in=2 out=6",
            "w25ud udp-delta in=1 out=1",
            "w25ud done",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // Dedup: exactly one of each exchange mark.
        for needle in [
            "w25ud req nonce=",
            "w25ud ans staged",
            "w25ud rx len=",
            "w25ud ans ok=",
            "w25ud udpdump begin",
            "w25ud close rc=",
            "w25ud udp-delta",
        ] {
            assert_eq!(log.matches(needle).count(), 1, "dedup: {needle} recurs");
        }
        // Order: wire-req < staged < rx < ansok < udpdump < close
        // < delta < census (last w15net_done emission).
        let order = [
            "w25ud req nonce=",
            "w25ud ans staged",
            "w25ud rx len=15",
            "w25ud ans ok=1",
            "w25ud udpdump begin",
            "w25ud close rc=0",
            "w25ud udp-delta",
        ];
        let idx: Vec<usize> = order.iter().map(|n| line_idx(&log, n)).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "wire order violated: {order:?}");
        }
        let lines: Vec<&str> = log.lines().collect();
        let cen = lines
            .iter()
            .rposition(|l| l.contains("w25ud done: udq="))
            .expect("census");
        assert!(cen > idx[idx.len() - 1], "census precedes the chain");
    }

    /// Byte-exact payloads, re-decoded from the hex marks:
    /// request = `W25UDQ` + nonce BE32 (10B); reply =
    /// `W25UD-REPLY` + the SAME nonce echoed (15B) -- the echo
    /// binds the reply to the request's own bytes.
    #[test]
    fn payload_byte_exact() {
        let log = read_anchor(LOG);
        let reqline = log
            .lines()
            .find(|l| l.contains("w25ud req="))
            .expect("req mark");
        let req = hex_bytes(reqline, "w25ud req=");
        assert_eq!(req.len(), 10, "request payload not 10B");
        assert_eq!(&req[..6], b"W25UDQ", "request magic wrong");
        let nonce = &req[6..];
        let ansline = log
            .lines()
            .find(|l| l.contains("w25ud ans="))
            .expect("ans mark");
        let ans = hex_bytes(ansline, "w25ud ans=");
        assert_eq!(ans.len(), 15, "reply payload not 15B");
        assert_eq!(&ans[..11], b"W25UD-REPLY", "reply magic wrong");
        assert_eq!(&ans[11..], nonce, "reply nonce not bound to request");
        // The persona-side verify recomputes memcmp(rb+11, req+6).
        let init = read_anchor(INIT_C);
        assert!(init.contains("!memcmp(rb + 11, req + 6, 4)"));
        // The wire-side extract reads the nonce out of the
        // request bytes (u32 BE at m[W25UD_REQ.len()..]).
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("m[W25UD_REQ.len()]"));
        // The nonce the wire reported is the request's nonce.
        let reqmark = log
            .lines()
            .find(|l| l.contains("w25ud req nonce="))
            .expect("wire req");
        assert!(reqmark.contains("nonce=0x25da1e05"));
    }

    /// Independent of every w25ud mark: the wire's raw frame
    /// counters grew by exactly the request/reply frame sizes
    /// vs the w25-tcp-listen carrier -- txb +52 (14eth+20ip+8udp
    /// +10 payload), rxb +57 (+15 payload), txc/rxf +1.
    #[test]
    fn wire_counters_crosscheck() {
        let old = read_anchor(TCP_LOG);
        let new = read_anchor(LOG);
        let oc = last_census(&old, "w15net done:");
        let nc = last_census(&new, "w15net done:");
        for k in ["txb", "rxb", "txc", "rxf"] {
            let name = format!(" {k}=");
            let dv = field(nc, &name) as i64 - field(oc, &name) as i64;
            let want = match k {
                "txb" => 52,
                "rxb" => 57,
                _ => 1,
            };
            assert_eq!(
                dv, want,
                "wire counter {k} delta {dv} != {want} (one frame each way)"
            );
        }
        // The served-session ledgers stay byte-identical on the
        // fields both censuses carry (no regression byproducts).
        for f in [
            "tsy=", "sya=", "tes=", "tdt=", "tka=", "trp=", "tfi=", "tfa=", "tcl=", "tux=", "trs=",
            "tcb=", "tdp=", "hcn=", "hsy=", "hya=", "hes=", "hrq=", "hbd=", "hsg=", "hak=", "hfa=",
            "hcl=", "hux=", "hrs=", "hcb=", "hdp=", "bsg=", "bby=", "bos=", "brt=", "bak=", "bfn=",
            "dnq=", "dna=", "dno=", "dnb=", "dnk=",
        ] {
            let name = format!(" {f}");
            assert_eq!(
                field(nc, &name),
                field(oc, &name),
                "session field {f} drifted"
            );
        }
        // The w25tl census line is byte-identical verbatim.
        assert_eq!(
            last_census(&old, "w25tl done:"),
            last_census(&new, "w25tl done:"),
            "w25tl census not byte-identical"
        );
    }

    /// Census honesty: live counters, not constants -- the early
    /// emission reads all-zeros, the park-time emission reads
    /// the exchange; fields parse to exactly the claim.
    #[test]
    fn census_live_and_exact() {
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w25ud done:") && l.contains("udq="))
            .collect();
        assert_eq!(lines.len(), 2, "expected early + park emissions");
        for f in ["udq=", "uda=", "udv=", "udb=", "udk=", "udf="] {
            assert_eq!(field(lines[0], f), 0, "early census nonzero {f}");
        }
        let last = lines[1];
        assert_eq!(field(last, "udq="), 1);
        assert_eq!(field(last, "uda="), 1);
        assert_eq!(field(last, "udv="), 1);
        assert_eq!(field(last, "udb="), 0);
        assert_eq!(field(last, "udk="), 0);
        assert_eq!(field(last, "udf="), 0);
        // The w25ud line is the THIRD census line of the same
        // w15net_done emission.
        let i_net = line_idx(&log, "w15net done: cfg=211");
        let i_tl = line_idx(&log, "w25tl done: lcn=1");
        let i_ud = line_idx(&log, "w25ud done: udq=1");
        assert_eq!(i_tl, i_net + 1, "w25tl not second census line");
        assert_eq!(i_ud, i_tl + 1, "w25ud not third census line");
    }

    /// Checksum-verified BOTH ways is mechanism-backed: the net
    /// device offers MAC|STATUS only (no CSUM / GUEST_CSUM, so
    /// the guest computes TX and validates RX in software); the
    /// arm folds the request before parsing (ud_q gated), the
    /// builder fills + verify-folds the reply before staging.
    #[test]
    fn checksum_both_ways_mechanism() {
        let net = read_anchor(NET_RS);
        assert!(net.contains("NET_FEATURES: u64 = VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS"));
        // The offered set is exactly that line -- no CSUM /
        // GUEST_CSUM / MRG_RXBUF / GUEST_TSO anywhere in it; and
        // offload-flagged tx headers are rejected as
        // unnegotiated (the 'CSUM' strings in this file name
        // that reject rule and the header layout, not a
        // negotiated feature).
        let fl = net
            .lines()
            .find(|l| l.contains("pub const NET_FEATURES"))
            .expect("NET_FEATURES const");
        for bad in ["CSUM", "MRG_RXBUF", "GUEST", "CTRL_VQ", "MQ"] {
            assert!(!fl.contains(bad), "{bad} in the offered feature set");
        }
        assert!(net.contains("TxFeatureNotNegotiated"));
        let leg = read_anchor(LEG_RS);
        // The arm: bad checksum drops counted (csum != 0 &&
        // fold != 0 -> ud_k); zero field skipped (RFC 768).
        assert!(leg.contains(
            "csum != 0\n                            && w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0\n                        {\n                            self.ud_k += 1;"
        ));
        // ud_q increments inside the magic-shape branch only.
        assert!(leg.contains("&m[..W25UD_REQ.len()] == W25UD_REQ"));
        assert!(leg.contains("self.ud_q += 1;"));
        // The emitted datagram verify-folds BEFORE it stages.
        assert!(leg.contains("if w24_udp_cksum(&W21_GW_IP, &gip, &p[34..np]) == 0 {"));
        // The builder fills sport/dport in wire order and the
        // checksum after zeroing the field.
        assert!(leg.contains("out[t..t + 2].copy_from_slice(&W25UD_PORT.to_be_bytes());"));
        assert!(leg.contains("out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());"));
        assert!(leg.contains("out[t + 6] = 0;"));
        assert!(leg.contains("let cs = w24_udp_cksum(&W21_GW_IP, gip, &out[t..end]);"));
        // The arm nests inside the single proto-17 gate the
        // w24 pin counts.
        assert_eq!(leg.matches("&& f[23] == 17").count(), 1);
        assert!(leg.contains("dport == W25UD_PORT"));
    }

    /// The guest stack's own ledger: sport == lport == the
    /// udpdump row's hex port; the peer sockaddr the persona
    /// checks is the wire's endpoint; Udp deltas +1 each.
    #[test]
    fn guest_stack_ledger() {
        let log = read_anchor(LOG);
        let tx = log
            .lines()
            .find(|l| l.contains("w25ud tx "))
            .expect("tx mark");
        let lport = field(tx, "lport=");
        // Re-aim (corr-w25-udp-datagram): 45_306 -> 45_209, the
        // re-emitted run's auto-bound ephemeral.
        assert_eq!(lport, 45_209, "lport not 45209");
        let wreq = log
            .lines()
            .find(|l| l.contains("w25ud req nonce="))
            .expect("wire req");
        assert_eq!(field(wreq, "sport="), lport, "wire sport != lport");
        // The mid-exchange /proc/net/udp row for the open
        // socket: local 00000000:<lport hex>, st 07.
        let at = log.find("w25ud udpdump begin").unwrap();
        let tail = &log[at..];
        let end = tail.find("w25ud close rc=").unwrap_or(tail.len());
        let dump = &tail[..end];
        let hex = format!(":{lport:04X}");
        assert!(
            dump.lines()
                .any(|l| l.contains(hex.as_str()) && l.contains(" 07 ")),
            "no UDP row for {hex} st 07 in the udpdump"
        );
        // Re-aim (corr-w25-udp-datagram): B0FA -> B099
        // (45209), verbatim from the re-emitted udpdump row.
        assert!(dump.contains("00000000:B099"));
        // The persona's peer check binds 10.0.2.2:9525.
        let init = read_anchor(INIT_C);
        assert!(init.contains("pb[2] == 2 && pb[3] == 2"));
        assert!(init.contains("pport == 9525"));
        assert!(init.contains("htonl(0x0a000202)"));
        assert!(init.contains("htons(9525)"));
        // recvfrom_wait is the recvfrom twin (source sockaddr).
        assert!(init.contains("recvfrom(fd, buf, n, 0,"));
        // Udp deltas exactly +1 each.
        let d = log
            .lines()
            .find(|l| l.contains("w25ud udp-delta"))
            .expect("delta");
        assert_eq!(field(d, "in="), 1);
        assert_eq!(field(d, "out="), 1);
    }

    /// The port-unreachable leg is NOT claimed: no ICMP-
    /// unreachable / ECONNREFUSED marks exist, the dgram socket
    /// never connect()s, and the doc names the absence itself.
    #[test]
    fn icmp_unreach_leg_honestly_absent() {
        let log = read_anchor(LOG);
        for needle in [
            "w25ud icmp",
            "w25ud unreach",
            "ECONNREFUSED",
            "econnrefused",
            "w25ud rc=",
        ] {
            assert!(
                !log.contains(needle),
                "carrier carries an unclaimed {needle} mark"
            );
        }
        // The only icmp marks the carrier carries are the w21
        // ping lane's -- no w25ud-scoped ICMP leg exists.
        let stray = log
            .lines()
            .filter(|l| l.contains("icmp"))
            .find(|l| !l.contains("w21 icmp"));
        assert!(stray.is_none(), "unclaimed icmp mark: {:?}", stray);
        let init = read_anchor(INIT_C);
        // The w25ud block never connect()s the dgram socket --
        // ECONNREFUSED-via-ICMP is impossible on this leg.
        let b = line_idx(&init, "w25ud (udp-datagram)");
        let e = line_idx(&init, "w19 netinit park");
        let block = &init[b..e];
        assert!(!block.contains("connect("), "dgram connect in w25ud block");
        // The doc names the absence (residual honesty).
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("ICMP error surfacing stay unproven"));
    }

    /// Synthesized-vs-real boundary named: doc section, the
    /// wire's builder constants + the arm's answer-on-demand
    /// doctrine; guest side is the real SOCK_DGRAM path.
    #[test]
    fn boundary_named_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "Synthesized-vs-real naming",
            "SYNTHESIZED",
            "no real NIC",
            "guest's UDP stack",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25UD_PORT: u16 = 9525;",
            "const W25UD_REQ: &[u8] = b\"W25UDQ\";",
            "const W25UD_ANS: &[u8] = b\"W25UD-REPLY\";",
            "fn w25ud_pkt(",
            "SYNTHESIZED",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        let init = read_anchor(INIT_C);
        assert!(init.contains("socket(AF_INET, SOCK_DGRAM, 0)"));
    }

    /// Negative check: no leg can be stubbed -- ud_q sits
    /// inside the fold+shape branch, ud_v inside the fold==0
    /// branch, ud_a inside the actual pend stage; drops count.
    /// Every counter increments exactly once in the file.
    #[test]
    fn census_cannot_pass_stubbed() {
        let leg = read_anchor(LEG_RS);
        for c in [
            "self.ud_q += 1;",
            "self.ud_a += 1;",
            "self.ud_v += 1;",
            "self.ud_b += 1;",
            "self.ud_k += 1;",
            "self.ud_f += 1;",
        ] {
            assert_eq!(leg.matches(c).count(), 1, "{c} count != 1");
        }
        // The ledger fields exist on the wire struct.
        for c in [
            "ud_q: u64",
            "ud_a: u64",
            "ud_v: u64",
            "ud_b: u64",
            "ud_k: u64",
            "ud_f: u64",
        ] {
            assert!(leg.contains(c), "ledger field {c} missing");
        }
        // ud_a is reachable only inside the fold==0 branch and
        // only on a real pend stage (pend_drop counted else).
        // The verify-fold arm, sliced by byte offset: ud_v ->
        // pend stage -> ud_a BEFORE the else { ud_f } -- and a
        // pend overflow lands on pend_drop, never silent.
        let iv = leg
            .find("if w24_udp_cksum(&W21_GW_IP, &gip, &p[34..np]) == 0 {")
            .expect("verify-fold gate");
        let arm = &leg[iv..(iv + 2048).min(leg.len())];
        let p_v = arm.find("self.ud_v += 1;").expect("ud_v");
        let p_p = arm.find("self.pend_n += 1;").expect("pend_n");
        let p_a = arm.find("self.ud_a += 1;").expect("ud_a");
        let p_f = arm.find("self.ud_f += 1;").expect("ud_f");
        assert!(
            p_v < p_p && p_p < p_a && p_a < p_f,
            "ud_a not inside the verify-fold/stage arm"
        );
        assert!(arm.contains("self.pend_drop += 1;"));
        // ud_q inside the shape branch.
        let iq = line_idx(&leg, "self.ud_q += 1;");
        let im = line_idx(&leg, "&m[..W25UD_REQ.len()] == W25UD_REQ");
        assert!(im < iq, "ud_q not inside the shape branch");
    }

    /// `init/src/loader.rs` arm = 5_218: the corr lane's
    /// staged-union re-aim folded `limit: 4026` (demand 138 --
    /// the rebuilt union ELF measures 121 PT_LOAD (97+13+11),
    /// one page over the recorded 120), then the merge union
    /// with w25-mount-fs + w25-fileio-persist + w25-mmap-fault
    /// re-measured the fused ELF at 123 PT_LOAD (99+13+11) ->
    /// `limit: 4028` demand 140 and re-aimed the arm 5_206 ->
    /// 5_218; the expected_count arm carries the live recount.
    /// Re-aim (corr-w25-udp-datagram): the union moved it. Re-aim
    /// (union corr-w25-udp-datagram onto w25-mount-fs +
    /// w25-fileio-persist + w25-mmap-fault union): the fused
    /// union moved it again.
    #[test]
    fn loader_arm_and_stage_span() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (corr-w25-udp-datagram)",
            "demand 140",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1463): limit: 4028->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader census arm diverged from live recount"
        );
        assert_eq!(loader.lines().count(), crate::pins::INIT_LOADER_RS_LOC, "live recount != 5218");
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_218"));
    }

    /// Impl merge scope: window `b202c7d21..077ec7088`
    /// production delta is exactly the declared set -- zero
    /// kernel/src/shared bytes; impl deliverables present.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "b202c7d21",
            "077ec7088",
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
        assert!(tracker.contains("| w25-udp-datagram |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_udp_datagram\""));
        assert!(lib.contains("| w25-udp-datagram |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-udp-datagram/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-udp-datagram/**/*.txt"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "077ec7088",
            "a5689edc0582d3602766a10a21d833fe9ffdb83a",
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
            "kernel/logs/rev-w25-udp-datagram/evidence-slices.log",
            "kernel/logs/rev-w25-udp-datagram/source-audit.log",
            "kernel/logs/rev-w25-udp-datagram/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_udp_datagram\""));
        assert!(lib.contains("| w25-udp-datagram-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-udp-datagram-rev |"));
        assert!(tracker.contains("| w25-udp-datagram |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-udp-datagram/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_udp_datagram;"));
        assert!(successor_admits("| w25-udp-datagram-rev |"));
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

    /// F-W25UD-REV-1 (n): the `| w25-udp-datagram |` TRACK-U
    /// row's host-pins cell claims "11 tests"; the pin file
    /// carries exactly 10 `#[test]` functions (the lane's own
    /// sidecar records "own 9/10 green" -- the row is one high).
    /// FIXED: the row names the real count.
    #[test]
    fn defect_n_w25ud_rev1_tracku_pin_count_off_by_one() {
        let tracker = read_anchor(TRACKER);
        let pin = read_anchor(IMPL_PIN);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-udp-datagram |"))
            .expect("impl tracker row");
        // Re-anchors: the overcount claim and the real count.
        assert!(row.contains("11 tests"), "row no longer claims 11");
        assert_eq!(pin.matches("#[test]").count(), 10, "impl pin count");
        // FIXED: the row names the real count.
        assert!(
            row.contains("10 tests"),
            "TRACK-U row still miscounts the pin file"
        );
    }

    /// F-W25UD-REV-2 (n): the `W25UD_ANS` comment claims the
    /// echoed nonce is "the reply's causal bind to its request:
    /// a staged template could never carry the guest's drawn
    /// value" -- the nonce is a compile-time constant
    /// (`0x25da1e05` baked into the persona's `req[]`), so a
    /// staged template authored in the same tree could carry it;
    /// the honest bind is the extract-and-echo mechanism itself
    /// (verified green above). FIXED: the comment names the
    /// echo mechanism, not nonce unpredictability.
    #[test]
    fn defect_n_w25ud_rev2_nonce_template_overclaim() {
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        // Re-anchors: the overclaim + the static nonce.
        assert!(leg.contains("template could never carry the guest's drawn value"));
        assert!(init.contains("0x25, 0xda, 0x1e, 0x05 /* the lane nonce */"));
        // FIXED: the never-could-carry overclaim is gone.
        assert!(
            !leg.contains("could never carry the guest's drawn value"),
            "nonce overclaim still in the W25UD_ANS comment"
        );
    }

    /// F-W25UD-REV-3 (n): the persona's `w25ud tx` mark prints
    /// `nonce=0x25da1e05 len=%u` -- both compile-time literals
    /// (the format constant and `sizeof req`) presented among
    /// the measured `rc=`/`lport=` fields; a stubbed or double
    /// send would print identical literals. FIXED: `len` names
    /// the sendto result (sr) or the literals are dropped.
    #[test]
    fn defect_n_w25ud_rev3_tx_mark_literal_fields() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchors: the literal emit + the committed mark.
        assert!(init.contains("\"nonce=0x25da1e05 len=%u lport=%u \""));
        assert!(init.contains("(unsigned)sizeof req"));
        assert!(log.contains("w25ud tx nonce=0x25da1e05 len=10 lport=45306 rc=10"));
        // FIXED: the tx mark no longer prints the literals.
        assert!(
            !init.contains("nonce=0x25da1e05 len=%u"),
            "w25ud tx still prints compile-time literals"
        );
    }
}
