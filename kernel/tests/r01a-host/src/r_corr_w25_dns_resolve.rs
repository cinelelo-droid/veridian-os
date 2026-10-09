//! LANE corr-w25-dns-resolve -- the corrective lane closing all
//! three findings of `rev-w25-dns-resolve`
//! (docs/reviews/REVIEW-W25-DNS-RESOLVE.md, REVISE
//! 0c/0M/1m/2n; review merged at `d6297e9ad` onto
//! wave1/integration, so this lane's base IS the reviewed
//! tree). Fixes, on the review's cited surfaces only:
//!
//! - F-1 (m) `docs/tracku/W25_DNS_RESOLVE.md` :78-79 and the
//!   TRACK-U `| w25-dns-resolve |` row now describe the
//!   emitted query verbatim: id, RD flags, QD=1
//!   `w25dr.test` A IN, no additional records. The committed
//!   `w25dr qry=` bytes carry flags 0x0100 (RD only -- AD=0,
//!   CD=0) and ARCOUNT=0 (the 28-byte message ends at QCLASS),
//!   which is exactly what the option-less packed resolv.conf
//!   makes stock glibc emit. The wire evidence was always
//!   honest; only the enumeration was invented.
//! - F-2 (n) the `| w25-dns-resolve |` row's pin count reads
//!   "11 tests" -- the committed `r_w25_dns_resolve.rs`
//!   carries exactly 11 `#[test]`s (the lane doc's own
//!   "(11 tests)" was already right).
//! - F-3 (n) W25_DNS_RESOLVE.md gains "Not exercised (the
//!   resolver surface's negative space)" enumerating the
//!   unexercised surface verbatim: AAAA/AF_UNSPEC dual-query,
//!   NXDOMAIN/NODATA negative answers, TC-bit truncation to
//!   TCP retry, retransmission/timeout, EDNS0, multiple
//!   nameservers/failover, search-list expansion, CNAME chase,
//!   multi-answer records, getaddrinfo hint variants.
//!
//! No pin-assert re-aims were owed: the impl pin never
//! needled the falsified enumeration text, and the review's
//! defect pins are frozen. ZERO kernel/src/shared/init/
//! libveridian/vmm_smoke/tools bytes -- every fix lands on a
//! record surface, no emitted byte changed, so the carrier
//! was not re-run and the FEATURED union ELF re-measure
//! rebuilds byte-identical base-vs-head. The fresh measure
//! ran one page over the then-recorded `limit: 4046` at
//! base `d6297e9ad` (demand 159 = 142 PT_LOAD vs the
//! recorded 158/141) -- pre-existing union-tip
//! under-provisioning, integrator-owned; the integrator
//! re-derived the same measure and healed at `9efdc3137`
//! (`limit: 4046 -> 4047`) before this lane's self-union.
//! No lane re-aim owed.
//!
//! Corr doc `docs/tracku/CORR_W25_DNS_RESOLVE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-dns-resolve.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-dns-resolve/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_dns_resolve.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_dns_resolve.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_dns_resolve.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-DNS-RESOLVE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_DNS_RESOLVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-dns-resolve.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-dns-resolve.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_DNS_RESOLVE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.cmd.txt";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-dns-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-dns-initramfs.sh";
    const MARK: &str = "corr-w25-dns-resolve";

    /// TRACK-U row for `lane` ("" when absent).
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Line index (0-based) of the first line containing `n`.
    fn line_idx(text: &str, n: &str) -> usize {
        text.lines()
            .position(|l| l.contains(n))
            .unwrap_or_else(|| panic!("line missing: {n}"))
    }

    /// The 1-based line `n` of `src`.
    fn line_at(src: &str, n: usize) -> &str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("file shorter than {n} lines"))
    }

    /// Decode the leg's `0x%x`-per-byte wire hex field
    /// (unpadded nibbles) after `mark` into bytes.
    fn wire_bytes(line: &str, mark: &str) -> Vec<u8> {
        let at = line.find(mark).expect("mark missing");
        let hex = line[at + mark.len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        hex.split("0x")
            .filter(|t| !t.is_empty())
            .map(|t| u8::from_str_radix(t, 16).expect("hex byte"))
            .collect()
    }

    /// sha256 hex of a repo file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` in the repo root.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`9efdc3137`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `44471e336`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "87dd1950bc642b88686700dcdbe02729568bd335";
    fn merge_base() -> String {
        "9efdc31372982bc14d85f176d41dd55ee3df9894".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git_out(&args).lines().map(|s| s.to_string()).collect()
    }

    /// F-1: the emitted query is described verbatim on both
    /// cited surfaces. Re-decode the committed `w25dr qry=`
    /// bytes field-by-field (flags 0x0100 RD-only, ARCOUNT=0,
    /// the 28-byte message ending at QCLASS, qname
    /// `w25dr.test`, QTYPE A, QCLASS IN), re-derive that the
    /// packed resolv.conf really is option-less (so stock
    /// glibc emits neither AD nor an OPT RR), then assert the
    /// lane doc + the TRACK-U row carry the honest
    /// enumeration and not the falsified one.
    #[test]
    fn corr_rev1_query_wireform_described_verbatim() {
        let log = read_anchor(LOG);
        let qry = line_at(&log, 50900);
        let b = wire_bytes(qry, "w25dr qry=");
        assert_eq!(b.len(), 28, "query is 28 bytes, ends at QCLASS");
        assert_eq!(u16::from_be_bytes([b[0], b[1]]), 0x93c5, "id");
        assert_eq!(
            u16::from_be_bytes([b[2], b[3]]),
            0x0100,
            "flags must be RD-only (every other bit clear)"
        );
        assert_eq!(u16::from_be_bytes([b[4], b[5]]), 1, "QDCOUNT");
        assert_eq!(u16::from_be_bytes([b[6], b[7]]), 0, "ANCOUNT");
        assert_eq!(u16::from_be_bytes([b[8], b[9]]), 0, "NSCOUNT");
        assert_eq!(u16::from_be_bytes([b[10], b[11]]), 0, "ARCOUNT");
        assert_eq!(b[12], 5, "first qname label length");
        assert_eq!(&b[13..18], b"w25dr");
        assert_eq!(b[18], 4, "second qname label length");
        assert_eq!(&b[19..23], b"test");
        assert_eq!(b[23], 0, "qname terminator");
        assert_eq!(u16::from_be_bytes([b[24], b[25]]), 1, "QTYPE A");
        assert_eq!(u16::from_be_bytes([b[26], b[27]]), 1, "QCLASS IN");
        // The packed config predicts this exact shape: the
        // resolv.conf payload carries a bare `nameserver`
        // line and no `options` directive anywhere in the
        // pack script.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("nameserver 10.0.2.2"));
        assert!(
            !pack.contains("options"),
            "the packed resolv.conf must stay option-less"
        );
        // Both cited surfaces now describe the emitted query
        // verbatim; the falsified enumeration is gone.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("RD flags"));
        assert!(doc.contains("no\n  additional records"));
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-dns-resolve");
        assert!(!row.is_empty(), "TRACK-U w25-dns-resolve row missing");
        assert!(row.contains("RD flags"));
        assert!(row.contains("no additional records"));
        // The arm's own decode print agrees.
        assert!(line_at(&log, 50899).contains("id=0x93c5"));
    }

    /// F-2: the `| w25-dns-resolve |` row's pin count equals
    /// the committed file's real `#[test]` count (11 -- the
    /// lane doc's own count was already right).
    #[test]
    fn corr_rev2_tracker_pin_count() {
        let pin = read_anchor(IMPL_PIN);
        let actual = pin.matches("#[test]").count();
        assert_eq!(actual, 11, "impl pin count drifted");
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-dns-resolve");
        // Every `<N> tests` claim in the row must equal the
        // committed count.
        let mut claimed = 0usize;
        let mut rest = row;
        while let Some(at) = rest.find(" tests") {
            let num: usize = rest[..at]
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty())
                .last()
                .and_then(|s| s.parse().ok())
                .expect("unparsable test count");
            claimed += 1;
            assert_eq!(num, actual, "row claims {num} tests, file has {actual}");
            rest = &rest[at + 1..];
        }
        assert!(claimed > 0, "row carries no test-count claim");
        // The lane doc's own count agrees.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("(11 tests)"));
    }

    /// F-3: the lane doc's negative-space section names the
    /// unexercised resolver surface verbatim.
    #[test]
    fn corr_rev3_unexercised_surface_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("## Not exercised (the resolver surface's negative space)"),
            "the negative-space section is missing"
        );
        for needle in [
            "AAAA",
            "AF_UNSPEC",
            "NXDOMAIN",
            "NODATA",
            "TC-bit",
            "TCP",
            "Retransmission",
            "EDNS0",
            "nameservers",
            "failover",
            "Search-list",
            "CNAME",
            "Multi-answer",
            "no-hints",
            "AI_ADDRCONFIG",
        ] {
            assert!(doc.contains(needle), "unexercised member {needle} unnamed");
        }
    }

    /// The emit-after-check census property the review
    /// verified still holds on the merged tree: the leg's
    /// `dr_*` counters increment inside their own gates
    /// (well-formed + is_w25 for dr_q; the staged-A branch
    /// for dr_a; the staged-empty branch for dr_o), the
    /// persona's counted `ok_*` fields set only inside their
    /// success branches, and the teardown census reads the
    /// counters -- a failed stage counts 0, never a
    /// fabricated mark.
    #[test]
    fn corr_census_arms_emit_after_check() {
        let leg = read_anchor(LEG_RS);
        let gate = line_idx(
            &leg,
            "if qd >= 1 && name_end != 0 && qend <= m.len() && qend <= 198",
        );
        let decode = line_idx(&leg, "let is_w25 = &nm[..nl] == W25_DNS_NAME;");
        let dns_q = line_idx(&leg, "self.dns_q += 1;");
        let dr_q = line_idx(&leg, "self.dr_q += 1;");
        let dns_a = line_idx(&leg, "self.dns_a += 1;");
        let dr_a = line_idx(&leg, "self.dr_a += 1;");
        let dns_o = line_idx(&leg, "self.dns_o += 1;");
        let dr_o = line_idx(&leg, "self.dr_o += 1;");
        let done = line_idx(&leg, "\"[vmm_smoke] w25dr done: drq=\"");
        assert!(
            gate < decode && decode < dns_q && dns_q < dr_q,
            "dr_q increment outside the well-formed+is_w25 gates"
        );
        assert!(dr_q < dns_a && dns_a < dr_a, "dr_a outside staged-A");
        assert!(dr_a < dns_o && dns_o < dr_o, "dr_o outside staged-empty");
        assert!(dr_o < done, "census printed before the arm");
        let init = read_anchor(INIT_C);
        let gai_guard = line_idx(&init, "if (gai == 0 && res != NULL)");
        let ok_gai = line_idx(&init, "ok_gai = 1;");
        let conn_guard = line_idx(&init, "if (pr > 0 && err == 0)");
        let echo_chk = line_idx(&init, "memcmp(rb, want,");
        let ok_echo = line_idx(&init, "ok_echo = 1;");
        let ok_conn = line_idx(&init, "ok_conn = 1;");
        let census = line_idx(&init, "w25dr done gai=%d conn=%d ");
        assert!(gai_guard < ok_gai, "ok_gai not inside gai gate");
        assert!(
            conn_guard < echo_chk && echo_chk < ok_echo && ok_echo < ok_conn && ok_conn < census,
            "connect/echo success bits not inside their gates"
        );
        assert!(ok_gai < census, "census printed before the arm");
        // The teardown census recounts the verbatim prints.
        let log = read_anchor(LOG);
        let cen = line_at(&log, 176941);
        assert!(cen.contains("drq=1 dra=1 dro=0"), "census drifted: {cen}");
        assert_eq!(log.matches("w25dr qry=").count(), 1);
        assert_eq!(log.matches("w25dr ans=").count(), 1);
    }

    // === Frozen-surface guards

    /// The review's defect pins are verbatim in the frozen
    /// file; every finding id is still present in the review
    /// doc; and the append-only corrective addendum records
    /// all three CLOSED with the defect-pin paragraph.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25dr_rev1_query_wireform_falsified",
            "defect_n_w25dr_rev2_tracker_pin_count",
            "defect_n_w25dr_rev3_unexercised_surface_unnamed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for i in 1..=3 {
            let id = format!("F-W25DR-REV-{i}");
            assert!(doc.contains(&id), "finding {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-dns-resolve)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
        assert!(
            addendum.contains("Defect pins:"),
            "addendum lacks the Defect pins paragraph"
        );
        // The findings section itself is append-only frozen:
        // the addendum is the only new section.
        let pre = doc.split("## Corrective addendum").next().unwrap();
        assert!(
            !pre.contains("## Corrective addendum (corr-w25-dns-resolve)"),
            "addendum must append at the end"
        );
    }

    /// The committed carrier evidence is untouched: the log's
    /// sha256 and both wire marks are byte-identical (the
    /// fixes landed on record surfaces only -- no emitted
    /// byte changed, so no corrective re-run was owed).
    #[test]
    fn corr_wire_evidence_untouched() {
        assert_eq!(
            sha256_of(LOG),
            "a947c38647c67733ed1679b0bc8b5cdd32bf9282619c9fee4ec2a06009781dfc",
            "committed carrier hash drifted"
        );
        let log = read_anchor(LOG);
        let ans = line_at(&log, 50902);
        let b = wire_bytes(ans, "w25dr ans=");
        assert_eq!(b.len(), 44, "answer is 44 bytes");
        assert_eq!(u16::from_be_bytes([b[2], b[3]]), 0x8580, "QR|AA|RD|RA");
        assert_eq!(u16::from_be_bytes([b[6], b[7]]), 1, "ANCOUNT=1");
        assert!(ans.contains("rd=10.0.2.2"), "readable rd suffix");
        // The runner record still self-identifies the run.
        let cmd = read_anchor(LOG_CMD);
        for k in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(k), "runner record missing {k}");
        }
    }

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`,
    /// `vmm_smoke`, or `tools` bytes; the frozen review +
    /// impl pin files are byte-identical; every other touched
    /// path is a declared record surface or a corr-authored
    /// file.
    #[test]
    fn corr_scope_records_and_declared_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "vmm_smoke",
                "tools",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production/persona bytes: {names:?}"
        );
        for frozen in [REV_PIN, IMPL_PIN] {
            let d = diff_names(&base, &[frozen]);
            assert!(d.is_empty(), "frozen pin file was edited: {d:?}");
        }
        // Every remaining path in the delta is a declared
        // surface or a corr-authored file.
        let all = diff_names(&base, &["."]);
        for n in &all {
            let allowed = [
                SELF_RS, LANE_DOC, REVIEW_DOC, CORR_DOC, SIDECAR, TRACKER, LIB, GITIGNORE,
            ]
            .contains(&n.as_str())
                || n.starts_with("kernel/logs/corr-w25-dns-resolve/");
            assert!(allowed, "undeclared surface in the delta: {n}");
        }
        // The review doc delta is append-only: no deletions.
        let doc_diff = git_out(&["diff", &format!("{base}..{LANE_HEAD}"), "--", REVIEW_DOC]);
        let removed: Vec<&str> = doc_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        assert!(removed.is_empty(), "review doc lost bytes: {removed:?}");
    }

    // === Lane bookkeeping

    /// TRACK-U +1 END row; lib.rs x3 admits (END decl append,
    /// sorted MODS, pair-adjacent ROWS); corr doc + sidecar
    /// on disk; .gitignore negations; authored files are
    /// US-ASCII; the corr doc names every finding id.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with('|'))
            .last()
            .expect("TRACK-U has no rows");
        assert!(
            last_row.starts_with("| corr-w25-dns-resolve |") || successor_admits(last_row),
            "TRACK-U last row is {last_row:?}; corr row missing"
        );
        let lib = read_anchor(LIB);
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("lib.rs has no pub mod decls");
        assert!(
            last_decl == "pub mod r_corr_w25_dns_resolve;" || successor_admits(last_decl),
            "last END decl is {last_decl:?}; ours must append"
        );
        let m1 = line_idx(&lib, "\"r_corr_w25_blk_write_path\"");
        let m2 = line_idx(&lib, "\"r_corr_w25_dns_resolve\"");
        let m3 = line_idx(&lib, "\"r_corr_w25_epoll\"");
        assert!(m1 < m2 && m2 < m3, "MODS insert must stay sorted");
        let r1 = line_idx(&lib, "\"| w25-dns-resolve |\"");
        let r2 = line_idx(&lib, "\"| w25-dns-resolve-rev |\"");
        let r3 = line_idx(&lib, "\"| corr-w25-dns-resolve |\"");
        let r4 = line_idx(&lib, "\"| w25-epoll |\"");
        assert!(
            r1 < r2 && r2 < r3 && r3 < r4,
            "ROWS insert must sit pair-adjacent after the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc missing");
        assert!(
            anchor_path(SIDECAR).exists(),
            "corr sidecar must exist on disk before the committed run"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-w25-dns-resolve/**/*.log")
                && gi.contains("!kernel/logs/corr-w25-dns-resolve/**/*.txt"),
            ".gitignore corr gate-log negations missing"
        );
        for f in [SELF_RS, CORR_DOC, SIDECAR, LANE_DOC, LANE_SIDECAR] {
            let bytes = std::fs::read(anchor_path(f)).expect(f);
            assert!(bytes.is_ascii(), "{f} carries non-ASCII bytes");
        }
        let doc = read_anchor(CORR_DOC);
        for i in 1..=3 {
            let id = format!("F-W25DR-REV-{i}");
            assert!(doc.contains(&id), "corr doc must name {id}");
        }
        assert!(doc.contains(MARK), "corr doc must name the lane");
        // The healed row is singleton and pair-adjacent in
        // the tracker itself (impl row, then rev row, then
        // the corr row at END).
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| corr-w25-dns-resolve |"))
            .collect();
        assert_eq!(rows.len(), 1, "corr row not singleton");
        let corr_pos = tracker.find("| corr-w25-dns-resolve |").unwrap();
        let rev_pos = tracker.find("| w25-dns-resolve-rev |").unwrap();
        assert!(corr_pos > rev_pos, "corr row must follow the rev row");
    }
}
