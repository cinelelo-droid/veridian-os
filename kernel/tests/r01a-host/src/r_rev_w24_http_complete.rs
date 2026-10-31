//! Lane `rev-w24-http-complete`: the hostile independent review
//! of `w24-http-complete` (impl tip `bd3d3480b`, merged into
//! `wave1/integration` at `108a4b15d`, merge parents
//! `50bc5a094` + `bd3d3480b`). Verdict: **SOUND** --
//! 0 critical / 0 major / 0 minor / 1 note. Review doc
//! `docs/reviews/REVIEW-W24-HTTP-COMPLETE.md`; evidence
//! `kernel/logs/rev-w24-http-complete/`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the committed carrier's identity (sha256 + 334,414 lines
//! byte-exact vs the `.cmd.txt` and sidecar records); the full
//! HTTP exchange ordered and verbatim (the SYN decode +
//! SYN-ACK ISN math `0x7724_0000 + conn<<12 = 0x77241000`, the
//! completing ACK, the 37-byte GET, `req path=ok`, the three
//! staged response segments + peer FIN|ACK, the guest's
//! `recv()==0`, `w24 rxd=` hex-decoding byte-exact to
//! `W24_BODY`, `close()`, the /proc/net/tcp dump, `w24 done`,
//! the park); the dead bound (`st=5 dok=0` +
//! `w19 netinit fail ifindex` absent here, present verbatim in
//! the impl lane's frozen carrier; `dok=1`, `fires=25768 <=
//! due+wake`, `vec30=0 io=0 pic=0`); the corr F-7 fix in merged
//! truth (standalone `if self.http_st == 2`, no `else if`) with
//! zero vmm_smoke bytes in the lane's delta; the intact :7
//! regression session in the same run; both census ledgers
//! field-exact; merge ancestry + sorted MODS/ROWS + END decl +
//! .gitignore negation + US-ASCII authored bytes.
//!
//! One `defect_*` pin asserts the corrected state and stays
//! expected-red until a corr lane heals it:
//!
//! - `defect_n_w24hc_rev1_bound_denial_fired` -- the lane doc's
//!   verdict ends "(no bound tripped)" while its own carrier
//!   carries `w15 post-userspace bound: 8192 kernel exits`
//!   (:334282 -- the designed end-state bound the lane's own
//!   sidecar names verbatim) and `w18 err bound:` (:334411)
//!   before the terminal marker. Same exposure class as
//!   F-W24HF-REV-8, direction reversed: a no-bound claim
//!   against bound lines that printed. FIXED: the verdict names
//!   the fired bound verbatim instead of denying any bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_COMPLETE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-http-complete.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_http_complete.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HTTP-COMPLETE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-http-complete.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.cmd.txt";
    const FROZEN_LOG: &str = "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log";
    const MERGE_TIP: &str = "108a4b15d20ac6cf5ac41e6c554efea8f9e76199";
    const MERGE_PARENT1: &str = "50bc5a094e2d10315e5926eae0da9e4500fb07ac";
    const LANE_TIP: &str = "bd3d3480bd75923db6cbcb89d46d468fe615c717";
    const CARRIER_SHA: &str = "f5b50ba6687e0dc30dc21ba7e1b00b6a74efb40d65c22cb500cbefad52e23438";

    /// Parse `key=value` from a census line (first comma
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

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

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

    /// `git log --first-parent --no-merges --name-only --format= <from>..HEAD`
    /// -> files touched by lane-authored non-merge commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count byte-exact
    /// against the committed `.cmd.txt` and sidecar records.
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), "cmd.txt lost canonical sha");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 334_414, "canonical line count drifted");
    }

    /// THE EXCHANGE: every wire-side print in order -- SYN
    /// decode, per-session SYN-ACK under the ISN math, the
    /// completing ACK, the 37B request + path parse, the three
    /// staged segments, the peer FIN|ACK, the final ACK -- and
    /// the guest-side marks ordered on the COM1 stream.
    #[test]
    fn exchange_chain_ordered_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w24 http syn seg=0x52",
            "w24 http syn sport=33530 seq=0xa0bf6caf conn=1",
            "w24 http synack seq=0x77241000 ack=0xa0bf6cb0 staged",
            "w24 http estab seq=0xa0bf6cb0 ack=0x77241001",
            "w24 http req n=37 seq=0xa0bf6cb0",
            "w24 http req path=ok",
            "w24 http seg seq=0x77241001 n=39 staged",
            "w24 http seg seq=0x77241028 n=22 staged",
            "w24 http seg seq=0x7724103e n=22 staged",
            "w24 http finack staged",
        ] {
            assert!(log.contains(needle), "carrier lost {needle}");
        }
        // Ordered: SYN -> SYN-ACK -> estab -> req -> segs -> finack.
        let mut pos = 0usize;
        for needle in [
            "w24 http syn sport=33530",
            "w24 http synack seq=0x77241000",
            "w24 http estab",
            "w24 http req n=37",
            "w24 http seg seq=0x77241001 n=39",
            "w24 http seg seq=0x7724103e n=22",
            "w24 http finack staged",
        ] {
            let at = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("ordered walk lost {needle}"));
            pos += at + needle.len();
        }
        // The ISN math re-derived: 0x7724_0000 + (conn=1)<<12
        // = 0x7724_1000 -- the synack's seq; ack = guest seq + 1.
        assert_eq!(0x7724_0000u32 + (1u32 << 12), 0x7724_1000);
        // Guest marks ordered on the COM1 stream.
        let com1 = com1_stream(&log);
        assert!(
            subseq_of(
                &com1,
                "w24 connect pr=1 err=0\nveridian-ldd guest: w24 send rc=37\nveridian-ldd guest: w24 rx total=83 eof=1\nveridian-ldd guest: w24 status=200 clen=44 body=44 eof=1 ok=1\nveridian-ldd guest: w24 rxd=\nveridian-ldd guest: w24 close rc=0\nveridian-ldd guest: w24 tcpdump begin\n"
            ),
            "guest marks out of order or missing"
        );
        assert!(com1.contains("0F02000A:E8D0 0202000A:0007 06"));
        assert!(subseq_of(
            &com1,
            "w24 done\nveridian-ldd guest: w19 netinit park"
        ));
    }

    /// The `w24 rxd=` hex decodes byte-exact to `W24_BODY` --
    /// independently decoded, not pattern-matched.
    #[test]
    fn rxd_hex_decodes_to_w24_body() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w24 rxd="))
            .expect("rxd line lost");
        let hex = line.split("w24 rxd=").nth(1).expect("rxd hex lost").trim();
        assert!(hex.len() % 2 == 0 && !hex.is_empty());
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex decode"))
            .collect();
        let body = b"veridian w24 http fetch body -- wire-served\n";
        assert_eq!(bytes, body, "rxd bytes != W24_BODY");
        assert_eq!(bytes.len(), 44);
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains(
            "const W24_BODY: &[u8] = b\"veridian w24 http fetch body -- wire-served\\n\";"
        ));
    }

    /// BOUND DEATH: the last net census carries the live probe
    /// ledger; the impl lane's frozen signatures are absent from
    /// this carrier yet verbatim-present in the frozen stall log
    /// (the honest baseline); the tick census is honest.
    #[test]
    fn bound_death_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            !log.contains("st=5 dok=0"),
            "the frozen stall signature recurred"
        );
        assert!(
            !log.contains("w19 netinit fail ifindex"),
            "the yield-spin fail signature recurred"
        );
        let frozen = read_anchor(FROZEN_LOG);
        assert!(frozen.contains("st=5 dok=0"));
        assert!(frozen.contains("w19 netinit fail ifindex"));
        let census = last_census(&log, "w15net done:");
        assert_eq!(field(census, "dok="), 1, "DRIVER_OK not counted");
        assert_eq!(field(census, "st="), 15);
        assert_eq!(field(census, "fok="), 2);
        assert_eq!(field(census, "qen="), 2);
        let w23 = last_census(&log, "w23 done:");
        assert_eq!(field(w23, "vec30="), 0);
        assert_eq!(field(w23, "io="), 0);
        assert_eq!(field(w23, "pic="), 0);
        assert!(field(w23, "fires=") >= 1, "no real LAPIC fires");
        assert!(
            field(w23, "fires=") <= field(w23, "due=") + field(w23, "wake="),
            "fires exceeded due+wake -- fabricated delivery"
        );
        // The merged tick machinery is the real comparator.
        let consumer = read_anchor(CONSUMER_RS);
        for needle in ["guest_tsc()", "_rdtsc()", "tsc_deadline", "tsc_fires"] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// PEER WALK: the corr F-7 fix is in merged truth -- the
    /// completing-ACK arm and the data/FIN arm are standalone
    /// `if`s in that order, no `else if self.http_st == 2`.
    /// The lane authored zero vmm_smoke bytes.
    #[test]
    fn f7_fix_present_in_merged_truth() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("else if self.http_st == 2"),
            "the F-7 else-if shape regressed"
        );
        let st1 = leg
            .find("if self.http_st == 1 {")
            .expect("completing-ACK arm lost");
        let st2 = leg
            .find("if self.http_st == 2 {")
            .expect("data/FIN arm lost");
        assert!(st1 < st2, "peer-walk arms out of order");
        // The :7 peer's named residual stays as documented.
        assert!(leg.contains("else if self.tcp_st == 2"));
        // The impl's delta carried zero vmm_smoke bytes.
        let smoke = diff_names(MERGE_PARENT1, MERGE_TIP, &["vmm_smoke/src"]);
        assert!(smoke.is_empty(), "impl lane touched vmm_smoke: {smoke:?}");
    }

    /// :7 REGRESSION: the w23 chain walks end-to-end in the same
    /// carrier -- SYN through closed -- and the :7 ledger reads
    /// the clean shape.
    #[test]
    fn w23_regression_chain_intact() {
        let log = read_anchor(CARRIER_LOG);
        let mut pos = 0usize;
        for needle in [
            "w23 tcp synack seq=0x77230000",
            "w23 tcp estab",
            "w23 tcp data n=22",
            "w23 tcp fin ",
            "w23 tcp finack staged",
            "w23 tcp closed",
        ] {
            let at = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("ordered :7 walk lost {needle}"));
            pos += at + needle.len();
        }
        let census = last_census(&log, "w15net done:");
        assert_eq!(field(census, "tsy="), 1);
        assert_eq!(field(census, "sya="), 1);
        assert_eq!(field(census, "tes="), 1);
        assert_eq!(field(census, "tdt="), 1);
        assert_eq!(field(census, "tka="), 1);
        assert_eq!(field(census, "trp="), 1);
        assert_eq!(field(census, "tfi="), 1);
        assert_eq!(field(census, "tfa="), 1);
        assert_eq!(field(census, "tcl="), 1);
        assert_eq!(field(census, "tux="), 0);
        assert_eq!(field(census, "trs="), 0);
        assert_eq!(field(census, "tcb="), 0);
        assert_eq!(field(census, "tdp="), 0);
    }

    /// GUEST SIDE: net-init's w24 block drives the fetch at
    /// source -- non-blocking connect to 10.0.2.2:80, POLLOUT
    /// wait + SO_ERROR, the 37-byte request, recv to the peer's
    /// FIN, the status/Content-Length/byte-count parse, the rxd
    /// hex, close, the tcpdump, done, park.
    #[test]
    fn guest_drives_fetch_at_source() {
        let ni = read_anchor(NETINIT);
        for needle in [
            "dst.sin_port = htons(80)",
            "s_addr = htonl(0x0a000202)",
            "fl | O_NONBLOCK",
            "errno != EINPROGRESS",
            "wait_fd(hs, POLLOUT, 30000)",
            "SO_ERROR",
            "w24 connect ",
            "w24 send ",
            "w24 rx total=",
            "w24 status=",
            "w24 rxd=",
            "w24 close ",
            "w24 tcpdump begin",
            "w24 done",
            "w19 netinit park",
        ] {
            assert!(ni.contains(needle), "net-init.c lost {needle}");
        }
        // The 37-byte request literal is the wire's expected
        // `GET /w24` -- sizeof includes the NUL.
        assert!(ni.contains("GET /w24 HTTP/1.0\\r\\nHost: veridian\\r\\n\\r\\n"));
        assert_eq!(
            b"GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n".len(),
            37,
            "request literal length drifted"
        );
    }

    /// CENSUS: the last `w15net done:` carries the doc's clean
    /// :80 ledger shape field-exact.
    #[test]
    fn http_census_ledger_clean() {
        let log = read_anchor(CARRIER_LOG);
        let census = last_census(&log, "w15net done:");
        assert_eq!(field(census, "hcn="), 1);
        assert_eq!(field(census, "hsy="), 1);
        assert_eq!(field(census, "hya="), field(census, "hsy="));
        assert_eq!(field(census, "hes="), 1);
        assert_eq!(field(census, "hrq="), 1);
        assert_eq!(field(census, "hbd="), 0);
        assert_eq!(field(census, "hsg="), 3);
        assert_eq!(field(census, "hfa="), 1);
        assert_eq!(field(census, "hcl="), 1);
        assert_eq!(field(census, "hux="), 0);
        assert_eq!(field(census, "hrs="), 0);
        assert_eq!(field(census, "hcb="), 0);
        assert_eq!(field(census, "hdp="), 0);
    }

    /// Impl scope: the merge's production surface is empty
    /// (zero kernel/src/shared/init/libveridian/tools/vmm_smoke
    /// bytes); this lane authors zero production bytes by
    /// first-parent non-merge walk.
    #[test]
    fn impl_scope_zero_production_bytes() {
        for root in ["kernel/src", "shared", "init", "libveridian", "tools"] {
            let prod = diff_names(MERGE_PARENT1, MERGE_TIP, &[root]);
            assert!(prod.is_empty(), "impl touched {root}: {prod:?}");
        }
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Docs + records hold the claimed mechanisms and
    /// identities: merge ancestry, doc + sidecar needles, the
    /// impl pin's 17-test count, the lane gate artifacts.
    #[test]
    fn docs_sidecar_records_hold() {
        assert!(
            is_ancestor(LANE_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x7724_0000",
            "w24-http-fetch",
            "w24-guest-tick",
            "w24 status=200 clen=44 body=44",
            "w24 rxd=",
            "req path=ok",
            "hcn=1",
            "hsg=3",
            "vec30=0",
            "Observed residual",
            "tcp_st == 2",
            "0x77241000",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            CARRIER_SHA,
            "w24 connect pr=1 err=0",
            "due=25768 fires=25768",
            "hcn=1",
            "hsg=3",
            "hfa=1",
            "tsy=1",
        ] {
            assert!(side.contains(needle), "sidecar lost {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 17, "impl pin test count drifted");
    }

    /// Rev-lane bookkeeping: review doc, evidence dir, sidecar,
    /// TRACK-U END row, lib.rs x3 admits, .gitignore negation,
    /// US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-http-complete/evidence-slices.log",
            "kernel/logs/rev-w24-http-complete/source-audit.log",
            "kernel/logs/rev-w24-http-complete/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            FROZEN_LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_http_complete\""));
        assert!(lib.contains("| w24-http-complete-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_http_complete;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-http-complete-rev |"));
        assert!(tracker.contains("| w24-http-complete |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-http-complete/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_http_complete;"));
        assert!(successor_admits("| w24-http-complete-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24HC-REV-1 (n): the lane doc's verdict ends the run
    /// "(no bound tripped)" while its own carrier carries `w15
    /// post-userspace bound: 8192 kernel exits` (the designed
    /// end-state bound the sidecar names verbatim) and `w18 err
    /// bound:` before the terminal marker. FIXED: the verdict
    /// names the fired bound verbatim and carries no bare
    /// no-bound denial.
    #[test]
    fn defect_n_w24hc_rev1_bound_denial_fired() {
        let log = read_anchor(CARRIER_LOG);
        // Re-derived ground: the bound lines that printed.
        assert!(log.contains("w15 post-userspace bound: 8192 kernel exits"));
        assert!(log.contains("w18 err bound:"));
        // The sidecar's own honest naming, for contrast.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("post-userspace bound"));
        // FIXED surface: the verdict names the bound that
        // fired; the "(no bound tripped)" denial is gone.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("no bound tripped"),
            "verdict still denies the fired bound"
        );
        assert!(
            doc.contains("post-userspace bound"),
            "verdict still does not name the bound that fired"
        );
    }
}
