//! CORRECTIVE leg -- lane `corr-w24-dns-udp` closing the three
//! findings of the hostile review `rev-w24-dns-udp` (verdict
//! SOUND -- 0c/0M/0m/3n, report
//! `docs/reviews/REVIEW-W24-DNS-UDP.md`). The
//! `defect_n_w24dns_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs assert the
//! corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). The three
//! findings are n-class record defects:
//!
//!  F-W24DNS-REV-1 (n) -- the TRACK-U `| w24-dns-udp |` row
//!      claimed the persona sends "the composed 33-byte
//!      query"; the query is 29 bytes on every surface (the
//!      committed C array, the `len=29 rc=29` tx mark, the
//!      58-hex `qry=` dump). The row now names the true
//!      29-byte length.
//!  F-W24DNS-REV-2 (n) -- the end_tx_frame DNS arm keys the
//!      A-answer gate on `qtype == 1` alone and never parses
//!      QCLASS, so a QTYPE=A QCLASS!=IN question would receive
//!      the CLASS-IN answer -- a bound unnamed anywhere. The
//!      lane doc's Bounds section now names it (the
//!      fix-agnostic closure the finding allows; the arm code
//!      is unchanged).
//!  F-W24DNS-REV-3 (n) -- the lib.rs END-decl comment pair for
//!      `pub mod r_w24_dns_udp;` was truncated (the `Decl at
//!      END` lead missing, the `this lane's END decl */`
//!      closer missing). The decl block carries the full
//!      convention pair again.
//!
//! No corrective carrier re-run is owed: the fixes change
//! ledger/doc/comment bytes only -- no emitted line changes,
//! so the committed carrier
//! `kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log`
//! stays the runtime evidence under the frozen pins, and each
//! fix's obligation is re-derived host-side below. Zero
//! kernel/src/shared/init/libveridian/tools/vmm_smoke bytes.
//!
//! Corr doc `docs/tracku/CORR_W24_DNS_UDP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-dns-udp.cmd.txt`;
//! gate logs `kernel/logs/corr-w24-dns-udp/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_dns_udp.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-DNS-UDP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_DNS_UDP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-dns-udp.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_DNS_UDP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-dns-udp.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-dns-udp";

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// The TRACK-U `| w24-dns-udp |` row (the impl lane's row --
    /// `| w24-dns-udp-rev |` does not match this needle).
    fn impl_row<'a>(tracker: &'a str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.contains("| w24-dns-udp |"))
            .unwrap_or("")
    }

    // === F-W24DNS-REV-1: the TRACK-U row names the true
    //     29-byte query ===

    /// Re-derived: the query is 29 bytes on every surface --
    /// the committed C array's initializer count, the `len=29
    /// rc=29` tx mark, the 58-hex `qry=` dump -- and the
    /// TRACK-U `| w24-dns-udp |` row now names 29 bytes and
    /// carries no "33-byte" claim.
    #[test]
    fn corr_rev1_tracku_query_len_fixed() {
        // The committed persona array: 12-byte header + 0x06
        // "w24dns" + 0x04 "test" + 0x00 + QTYPE + QCLASS = 29.
        let src = read_anchor(NETINIT);
        for needle in [
            "static const unsigned char qry[]",
            "0x24, 0x07,                 /* ID */",
            "0x06, 'w', '2', '4', 'd', 'n', 's',",
            "0x04, 't', 'e', 's', 't',",
            "0x00, 0x01,                 /* QTYPE A */",
            "0x00, 0x01,                 /* QCLASS IN */",
            "sendto(ds, qry, sizeof qry, 0,",
        ] {
            assert!(src.contains(needle), "persona source missing {needle}");
        }
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w24 dns tx name=w24dns.test id=0x2407 len=29 rc=29 errno=0"),
            "tx mark drifted off len=29"
        );
        let qline = log
            .lines()
            .find(|l| l.contains("w24 dns qry="))
            .expect("qry= line present");
        let hex = qline
            .split("qry=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        assert_eq!(hex.len() / 2, 29, "qry= dump is not 29 bytes");
        // FIXED surface: the impl ledger row names 29 bytes.
        let tracker = read_anchor(TRACKER);
        let row = impl_row(&tracker);
        assert!(!row.is_empty(), "impl row missing");
        assert!(
            row.contains("29-byte"),
            "impl row never named the true 29-byte query"
        );
        assert!(
            !row.contains("33-byte"),
            "impl row still claims a 33-byte query"
        );
    }

    // === F-W24DNS-REV-2: the class bound is named ===

    /// Re-derived: the bound is real and unchanged -- the arm's
    /// A-answer gate still keys on `qtype == 1` alone and never
    /// decodes the question's QCLASS field -- and the lane
    /// doc's Bounds section now names it (the fix-agnostic
    /// closure the finding allows; the arm itself carries zero
    /// edited bytes).
    #[test]
    fn corr_rev2_qclass_bound_named() {
        let leg = read_anchor(LEG_RS);
        // The bound stands: the gate reads qtype only; the
        // question's class field (name_end+2..name_end+4) is
        // never parsed.
        assert!(
            leg.contains("let answer = qtype == 1;"),
            "arm gate changed -- this lane took the doc-naming fix"
        );
        assert!(
            !leg.contains("qclass"),
            "the arm parses qclass -- the doc naming must be re-scoped"
        );
        // FIXED surface: the Bounds section names the class
        // bound and the non-IN consequence.
        let doc = read_anchor(LANE_DOC);
        let bounds = doc.find("Bounds").map(|i| &doc[i..]).unwrap_or("");
        assert!(
            bounds.contains("QCLASS"),
            "lane doc Bounds never named the class bound"
        );
        assert!(
            bounds.contains("QTYPE=A QCLASS!=IN"),
            "lane doc never named the non-IN-class consequence"
        );
        // The standing bound stays named alongside it.
        assert!(bounds.contains("W24_DNS_PORT") && bounds.contains(":9"));
    }

    // === F-W24DNS-REV-3: the END-decl comment pair is
    //     restored verbatim ===

    /// Re-derived: the convention every sibling END decl
    /// carries -- `Decl at END -- ... successor_admits hatch.`
    /// + `/* Re-aim (<lane>): ... this lane's END decl */` --
    /// is re-read off the neighboring decl blocks, and the
    /// w24-dns-udp decl window carries the full pair.
    #[test]
    fn corr_rev3_end_decl_pair_restored() {
        let lib = read_anchor(LIB);
        // The convention, re-derived off the two decls the
        // w24-dns-udp decl sits between: each decl's comment
        // window (marker -> decl) carries both halves.
        for (marker, decl) in [
            ("// LANE w24-dns-udp", "pub mod r_w24_dns_udp;"),
            ("// `r_rev_w24_dns_udp`", "pub mod r_rev_w24_dns_udp;"),
            ("// LANE corr-w24-dns-udp", "pub mod r_corr_w24_dns_udp;"),
        ] {
            let block = lib
                .find(marker)
                .unwrap_or_else(|| panic!("{marker} absent"));
            let dpos = lib.find(decl).unwrap_or_else(|| panic!("{decl} absent"));
            assert!(block < dpos, "{marker} comment ordering drifted");
            let window = &lib[block..dpos];
            assert!(
                window.contains("Decl at END"),
                "{decl} block missing the `Decl at END` lead"
            );
            assert!(
                window.contains("this lane's END decl"),
                "{decl} block missing the `this lane's END decl */` closer"
            );
        }
        // The impl decl block specifically carries the verbatim
        // template lines every sibling keeps.
        let block = lib.find("// LANE w24-dns-udp").expect("lane decl comment");
        let decl = lib.find("pub mod r_w24_dns_udp;").expect("impl decl");
        let window = &lib[block..decl];
        for needle in [
            "Decl at END -- every prior END-reaching reader carries the",
            "successor_admits hatch. /* Re-aim (w24-dns-udp):",
            "this lane's END decl */",
        ] {
            assert!(
                window.contains(needle),
                "w24-dns-udp decl block missing {needle}"
            );
        }
    }

    // === defect pins + addendum ===

    /// The three `defect_n_w24dns_rev*` pins are present
    /// verbatim in the frozen review file, the three finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_n_w24dns_rev1_tracku_query_len",
            "defect_n_w24dns_rev2_qclass_bound",
            "defect_n_w24dns_rev3_end_decl_pair",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W24DNS-REV-1", "F-W24DNS-REV-2", "F-W24DNS-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        // The review doc carries a marked fix-plan section plus
        // this lane's appended closure section -- the addendum
        // text is the LAST marked section.
        let addendum = doc
            .rsplit("## Corrective addendum (corr-w24-dns-udp)")
            .next()
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === scope ===

    /// Record correction only: the lane's delta vs the
    /// integration base carries zero `kernel/src`/`shared`/
    /// `init`/`libveridian`/`tools`/`vmm_smoke/src` bytes, and
    /// the frozen review pin file carries zero bytes in the
    /// delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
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
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, the corrected lane doc/sidecar, and this lane's
    /// sidecar.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-dns-udp |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-dns-udp |"));
        assert!(
            impl_row(&ledger).is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_dns_udp;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_dns_udp;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_dns_udp\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-dns-udp |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24DNS-REV-1", "F-W24DNS-REV-2", "F-W24DNS-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The gate logs land under kernel/logs/corr-w24-dns-udp/
        // -- the .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w24-dns-udp/**/*.log",
            "!kernel/logs/corr-w24-dns-udp/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
