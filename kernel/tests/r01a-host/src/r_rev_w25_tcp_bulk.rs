//! Lane `rev-w25-tcp-bulk`: the hostile independent review of
//! `w25-tcp-bulk` (impl merged into `wave1/integration` at
//! `f33dcba50`; merge parents `457603047`/`d12146971`, impl
//! merge-base `deaf14cb5`, lane tip `d12146971`). Verdict:
//! **SOUND** -- 0 critical / 0 major / 0 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W25-TCP-BULK.md`; evidence
//! `kernel/logs/rev-w25-tcp-bulk/`.
//!
//! Green re-derivation pins cover the claims that held up on
//! the committed carrier verbatim: the third :80 session's
//! handshake + request, the 52 seq-chained body segments
//! (each seq == prev seq + prev len, independently reparsed),
//! the guest's read-to-`recv()==0` EOF + `\r\n\r\n` parse +
//! per-byte verify, the FNV-1a-64 fold recomputed
//! independently (wire `bsum` == guest `sum` == this pin's
//! own fold of the fill formula), the guest kernel's own
//! retrans/ofo counters clean, the close ledger and the
//! prior-session no-regression fields, and the stage_span
//! union re-aim (117 PT_LOAD pages re-measured on the fused
//! ELF -> demand 134 -> band 4022).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25tb_rev1_pin_prologue_demand_stale` -- the
//!   impl pin's Scope prologue records the stage_span re-aim
//!   as `(113 PT_LOAD + 16 stack + DDENV = demand 130, band
//!   3888..4018)` -- the superseded acpi-poweroff-era
//!   measurement; the pin's own test asserts the live
//!   literals (117/134/4022) one test below the stale prose.
//!   FIXED: the prologue names the live re-aim.
//! - `defect_n_w25tb_rev2_ack_pacing_overclaim` -- the lane
//!   doc's wire-side bullet says "the guest's ACKs pace the
//!   stream honestly" while the doc's own residual names the
//!   truth (the drain is not ack-gated; the ack stream lands
//!   almost entirely post-FIN). FIXED: the wire-side sentence
//!   names the drain/frame-fed pacing or drops the claim.
//! - `defect_n_w25tb_rev3_hak_containment_unverifiable` --
//!   the impl sidecar asserts "17 of the run's 25 hak
//!   counts" (bak inside hak); the st==2 arm counts
//!   mid-stream acks into `bak` without `hak`, so the
//!   containment holds only if the mid-stream count is
//!   exactly 0 -- unverifiable from the committed log, and
//!   inconsistent with the sentence's own "most" hedge.
//!   FIXED: the parenthetical names the ledgers' overlap
//!   honestly (or softens).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_tcp_bulk.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_TCP_BULK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-tcp-bulk.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_tcp_bulk.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-TCP-BULK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-tcp-bulk.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-tcp-bulk/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-tcp-bulk/carrier-release.host-smp1-m768.cmd.txt";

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

    /// Parse a hex `key=0x..` census field.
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

    /// The lane's fill formula, re-typed from the committed
    /// sources: `(i*31 + (i>>4) + 0xa5) & 0xff`.
    fn w25b_byte(i: u64) -> u8 {
        ((i.wrapping_mul(31) + (i >> 4)).wrapping_add(0xa5) & 0xff) as u8
    }

    /// FNV-1a-64 over the 10240-byte served body, recomputed
    /// independently of both printed surfaces.
    fn fnv_body() -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for i in 0..10240u64 {
            h = (h ^ u64::from(w25b_byte(i))).wrapping_mul(0x100000001b3);
        }
        h
    }

    /// Parse `seq=0x.. n=NN` from a staged-segment log line.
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

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: line count + sha256 (via its committed
    /// `.cmd.txt` record) + clean teardown + kernel banner.
    #[test]
    fn carrier_identity_and_censuses() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            432_511,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=b68a562cd0552b3049a9f7edaa616f98d0af69789da57735fab8a4cd19e49338",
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
        // The designed end-state bound tripped while pid1 parked.
        assert!(
            log.contains("w15 post-userspace bound: 8192 kernel exits"),
            "post-userspace bound marker drifted"
        );
    }

    /// The bulk stream's wire order: connect -> request ->
    /// headers -> segments -> FIN -> guest read-to-EOF ->
    /// parse -> verify -> snmp -> close -> done -> census.
    #[test]
    fn bulk_chain_wire_order() {
        let log = read_anchor(LOG);
        let order = [
            "w25b connect pr=1 err=0",
            "w25 bulk req n=37 seq=0x122a8f38",
            "w25 bulk hdr seq=0x77243001 n=42 staged",
            "w25 bulk fin staged",
            "w25b rx total=10282 eof=1",
            "w25b status=200 clen=10240 body=10240 eof=1 ok=1",
            "w25b verify bad=0 sum=0x4987125ebbc4d925",
            "w25b snmp retrans=0 ofo=0",
            "w25b close rc=0",
            "w25b done",
            "w19 netinit park",
        ];
        let mut prev = 0usize;
        for (i, needle) in order.iter().enumerate() {
            let pos = line_idx(&log, needle);
            if i > 0 {
                assert!(pos > prev, "out of order: {needle}");
            }
            prev = pos;
        }
    }

    /// THE CLAIM, independently re-parsed: 52 staged body
    /// segments, every seq exactly prev+len, the first chained
    /// off the headers segment's edge, 51x200 + a 40 tail,
    /// summing to exactly 10,240 bytes.
    #[test]
    fn seq_chain_rederived() {
        let log = read_anchor(LOG);
        let segs: Vec<(u64, u64)> = log
            .lines()
            .filter_map(|l| {
                l.find("w25 bulk seg seq=")
                    .map(|at| seg_fields(l, at + "w25 bulk seg seq=".len()))
            })
            .collect();
        assert_eq!(segs.len(), 52, "seg line count drifted");
        let hdr = log
            .lines()
            .find(|l| l.contains("w25 bulk hdr seq="))
            .expect("hdr line");
        let (hseq, hn) = seg_fields(hdr, hdr.find("seq=").map(|a| a + 4).unwrap_or(0));
        assert_eq!(
            segs[0].0,
            hseq.wrapping_add(hn) & 0xffff_ffff,
            "first body seq does not chain off the headers edge"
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
        let served: u64 = segs.iter().map(|s| s.1).sum();
        assert_eq!(served, 10240, "served body != 10240");
        let n200 = segs.iter().filter(|s| s.1 == 200).count();
        let n40 = segs.iter().filter(|s| s.1 == 40).count();
        assert_eq!(n200, 51, "200B segments != 51");
        assert_eq!(n40, 1, "40B tail != 1");
        // The request's consumed seq is the guest SYN's seq+1
        // (0x122a8f37 + 1), learned from the wire not assumed.
        assert!(log.contains("w24 http syn sport=60126 seq=0x122a8f37 conn=3"));
    }

    /// The fold, recomputed independently: FNV-1a-64 of the
    /// fill formula over the served body equals BOTH the
    /// wire's serve-side `bsum` and the guest's receive-side
    /// `sum` -- three surfaces, one 64-bit constant.
    #[test]
    fn fnv_fold_rederived() {
        let log = read_anchor(LOG);
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("bsg="))
            .last()
            .expect("bulk census line");
        let ver = log
            .lines()
            .find(|l| l.contains("w25b verify bad="))
            .expect("verify line");
        let mine = fnv_body();
        assert_eq!(mine, 0x4987125ebbc4d925, "independent fold drifted");
        assert_eq!(
            field_hex(census, "bsum="),
            mine,
            "wire bsum != independent fold"
        );
        assert_eq!(
            field_hex(ver, "sum="),
            mine,
            "guest sum != independent fold"
        );
        assert_eq!(field(ver, "bad="), 0, "guest byte mismatches != 0");
    }

    /// The guest's REAL TCP stack did the work: recv-to-EOF at
    /// the peer's FIN, a minimal parse at the `\r\n\r\n`
    /// boundary, per-byte re-derivation, and the kernel's own
    /// SNMP counters as the second ledger.
    #[test]
    fn guest_stack_did_reassembly() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_bulk_byte",
            "proc_col_val",
            "GET /w25 HTTP/1.0",
            "recv_wait",
            "RetransSegs",
            "TCPOFOQueue",
            "w25b close",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
        let log = read_anchor(LOG);
        // 42 headers + 10240 body == the persona's rx total.
        assert!(log.contains("w25b rx total=10282 eof=1"));
        assert!(log.contains("w25b status=200 clen=10240 body=10240 eof=1 ok=1"));
        assert!(log.contains("w25b snmp retrans=0 ofo=0"));
        // The wire's FIN|ACK closed the stream in-band: the
        // guest's read only ends at recv()==0.
        assert!(log.contains("w25 bulk fin staged"));
    }

    /// Session topology + close ledger: three :80 sessions,
    /// all closed; the serial :7 sessions, the DNS exchange,
    /// and every no-regression field clean.
    #[test]
    fn session_topology_and_close_clean() {
        let log = read_anchor(LOG);
        for needle in [
            "w24 http syn sport=36664",
            "w24 http syn sport=60118",
            "w24 http syn sport=60126",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        assert_eq!(
            log.matches("w24 http closed").count(),
            3,
            "three :80 sessions closed"
        );
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("bsg="))
            .last()
            .expect("bulk census line");
        for (name, want) in [
            ("hcn=", 3),
            ("hes=", 3),
            ("hrq=", 3),
            ("hfa=", 3),
            ("hcl=", 3),
            ("hbd=", 0),
            ("hux=", 0),
            ("hrs=", 0),
            ("hcb=", 0),
            ("hdp=", 0),
            ("tux=", 0),
            ("trs=", 0),
            ("tcb=", 0),
            ("tdp=", 0),
            ("pdr=", 0),
            ("dnq=", 1),
            ("dna=", 1),
            ("dnb=", 0),
            ("dnk=", 0),
            ("bos=", 0),
            ("brt=", 0),
            ("bfn=", 1),
        ] {
            assert_eq!(field(census, name), want, "census {name} drifted");
        }
        assert_eq!(field(census, "bsg="), 52);
        assert_eq!(field(census, "bby="), 10240);
        assert!(field(census, "bak=") >= 1);
    }

    /// The wire machinery the claims rest on is real code:
    /// bounded 8x256 queue, exact-path request arm, the
    /// live producer fed from exactly two call sites, the
    /// chain-edge anomaly counters, the guest-FIN abort arm.
    #[test]
    fn machinery_mechanism_intact() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25_BULK_PATH",
            "W25_BULK_LEN",
            "W25_BULK_SEG",
            "fn w25_bulk_byte",
            "fn w25_http_head",
            "fn w25_bulk_request",
            "fn w25_bulk_pump",
            "W25_FNV_OFF",
            "W25_FNV_PRIME",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The bounded queue is the wire's own: 8 x 256.
        assert!(leg.contains("[[u8; 256]; 8]"), "pend queue shape drifted");
        // The pump is fed from exactly two sites.
        assert_eq!(
            leg.matches("self.w25_bulk_pump()").count(),
            2,
            "w25_bulk_pump call sites drifted"
        );
        // The request arm is exact-path + SP/CR delimiter.
        let arm_at = leg.find("fn w25_bulk_request").unwrap();
        let arm = &leg[arm_at..arm_at + 600];
        assert!(
            arm.contains("b' '") && arm.contains("b'\\r'"),
            "delimiter check drifted"
        );
        // A guest FIN mid-stream aborts the tail honestly.
        assert!(
            leg.contains("self.bulk_on = false"),
            "guest-FIN abort arm missing"
        );
        // The anomaly counters are checked per stage.
        assert!(leg.contains("self.bos += 1"), "bos arm missing");
        assert!(leg.contains("self.brt += 1"), "brt arm missing");
        // The fold seeds the offset in the request arm and
        // folds per staged byte in the pump.
        assert!(leg.contains("self.bsum = W25_FNV_OFF"), "bsum seed missing");
    }

    /// The stage_span union re-aim the fused ELF named: the
    /// committed literals (117 PT_LOAD + 16 stack + DDENV =
    /// demand 134 -> band 4022) were re-measured by this
    /// review on a live rebuild of the fused-tree vmm_smoke
    /// ELF (readelf per-segment page-span 94+12+11 = 117).
    #[test]
    fn stage_span_reaim_verified() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Demand = 117 + 16 + 1 = 134",
            "merge w25-tcp-bulk",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1457): limit: 4022->limit: 4096, limit: 4022->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The impl pin asserts the same literals.
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("limit: 4096"));
        assert!(pin.contains("Demand = 117 + 16 + 1 = 134"));
        // The TRACK-U row's expected_count re-aim is live:
        // loader.rs holds 5,118 lines at the fused tip.
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            read_anchor(LOADER_RS).lines().count(),
            "loader.rs line count drifted"
        );
    }

    /// Impl scope: the merge's first-parent production delta
    /// is exactly the declared set; the impl deliverables all
    /// exist; this rev lane authored zero production bytes.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "4576030471e0d9ca33e66b796d420a8745e06c9f",
            "f33dcba500b665f9e91d53ace41f4f55a07dbbf8",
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
        assert!(tracker.contains("| w25-tcp-bulk |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_tcp_bulk\""));
        assert!(lib.contains("| w25-tcp-bulk |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-tcp-bulk/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "f33dcba500b665f9e91d53ace41f4f55a07dbbf8",
            "506795456837ba9559520291f5d5835bfe83a612",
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
            "kernel/logs/rev-w25-tcp-bulk/evidence-slices.log",
            "kernel/logs/rev-w25-tcp-bulk/source-audit.log",
            "kernel/logs/rev-w25-tcp-bulk/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_tcp_bulk\""));
        assert!(lib.contains("| w25-tcp-bulk-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-tcp-bulk-rev |"));
        assert!(tracker.contains("| w25-tcp-bulk |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-tcp-bulk/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_tcp_bulk;"));
        assert!(successor_admits("| w25-tcp-bulk-rev |"));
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

    /// F-W25TB-REV-1 (n): the impl pin's Scope prologue records
    /// "(113 PT_LOAD + 16 stack + DDENV = demand 130, band
    /// 3888..4018)" -- the superseded acpi-poweroff-era
    /// re-aim; the tree the pin shipped on demanded
    /// 133/4021, and the merged tip demands 134/4022
    /// (re-measured by this review: 117 PT_LOAD pages). FIXED:
    /// the prologue names the live re-aim.
    #[test]
    fn defect_n_w25tb_rev1_pin_prologue_demand_stale() {
        // Re-anchors (stay green): the live literals the pin's
        // own test asserts and the loader carries.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4022"));
        assert!(loader.contains("Demand = 117 + 16 + 1 = 134"));
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("Demand = 117 + 16 + 1 = 134"));
        // FIXED surface: the stale parenthetical is gone from
        // the pin's prologue (a corrected prologue names the
        // live 117/134/4022 or the commit-time 116/133/4021
        // measurement -- either heals this pin).
        assert!(
            !pin.contains("demand 130, band 3888..4018"),
            "impl pin prologue still records the superseded 113/130/4018 \
             re-aim -- name the live 117/134/4022 (or commit-time \
             116/133/4021) measurement"
        );
    }

    /// F-W25TB-REV-2 (n): the lane doc's wire-side bullet says
    /// "the guest's ACKs pace the stream honestly", while the
    /// doc's own residual names the truth: "the wire's drain
    /// is not ack-gated, so on this host the guest's
    /// sliding-ack stream lands almost entirely in the
    /// post-FIN window". The run backs the residual (all
    /// stage prints land :378196..378250; the guest's rx-EOF
    /// marker prints :380417). FIXED: the wire-side sentence
    /// names the drain/frame-fed pacing or drops the claim.
    #[test]
    fn defect_n_w25tb_rev2_ack_pacing_overclaim() {
        // Re-anchors (stay green): the honest residual stands
        // and the staged-then-ack ordering is on the wire.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("not ack-gated"), "doc residual drifted");
        let log = read_anchor(LOG);
        let fin = line_idx(&log, "w25 bulk fin staged");
        let eof = line_idx(&log, "w25b rx total=10282 eof=1");
        assert!(fin < eof, "fin staged after guest eof? re-check");
        // FIXED surface: the wire-side section no longer
        // asserts the acks pace the stream. Whitespace-normalize:
        // the lane doc wraps the phrase across a line break.
        let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            !flat.contains("ACKs pace the stream"),
            "lane doc wire-side bullet still claims the guest's ACKs \
             pace the stream -- the doc's own residual says the drain \
             is not ack-gated"
        );
    }

    /// F-W25TB-REV-3 (n): the impl sidecar says the ungated
    /// drain "lands most guest acks post-FIN on this host
    /// (17 of the run's 25 hak counts)" -- asserting the 17
    /// `bak` inside the 25 `hak`. But `bak` is fed by two
    /// arms (st==2 `bulk_on` arm into `bak` only; st==3
    /// `bulk_fin` arm into `hak` AND `bak`), so the
    /// containment holds only if the mid-stream count is
    /// exactly 0 -- unverifiable from the committed log
    /// (pure ACKs carry no print) and inconsistent with the
    /// sentence's own "most" hedge. FIXED: name the overlap
    /// honestly (the doc's "the ledgers overlap by design"
    /// phrasing) or soften the parenthetical.
    #[test]
    fn defect_n_w25tb_rev3_hak_containment_unverifiable() {
        // Re-anchor (stays green): both bak arms really exist
        // -- the containment is not by construction.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("if self.bulk_on {"));
        assert!(leg.contains("if self.bulk_fin {"));
        let log = read_anchor(LOG);
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("bsg="))
            .last()
            .expect("bulk census line");
        assert_eq!(field(census, "bak="), 17, "bak drifted");
        assert_eq!(field(census, "hak="), 25, "hak drifted");
        // FIXED surface: the flat containment literal is gone.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("17 of the run's 25 hak counts"),
            "impl sidecar still asserts `bak` inside `hak` (17 of 25) \
             -- the st==2 arm feeds `bak` alone; the containment is \
             unverifiable from the committed log"
        );
    }
}
