//! CORRECTIVE leg -- lane `corr-w25-tcp-listen` closing the
//! five findings of the hostile review `rev-w25-tcp-listen`
//! (verdict SOUND -- 0c/0M/1m/4n, report
//! `docs/reviews/REVIEW-W25-TCP-LISTEN.md`). The
//! `defect_*_w25tl_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). The
//! findings:
//!
//!  F-W25TL-REV-1 (m) -- the committed `w25tl synack seq=
//!      0xa3c36b2d ack=0x77251001 dport=8025` marker printed
//!      `lst_lport` (the SYN|ACK's SOURCE port 8025) labeled
//!      `dport`; the observed segment's real destination port
//!      is the wire's ephemeral 8425, and the sibling `w25tl
//!      syn ... dport=8025` line is correct -- one `dport=`
//!      label named opposite-direction fields across the
//!      pair. CLOSED: the synack print names the field
//!      `sport=` (the bound listener's own port); the wire's
//!      SYN keeps its correct `dport=` label.
//!  F-W25TL-REV-2 (n) -- the lane doc's "the `w25tl done:`
//!      line reads" quote dropped `ldp=0` (the 18th field,
//!      the duplicate arm's own counter) and rewrote `=` to
//!      `>=` on drx/aks/pak. CLOSED: the doc (and the TRACK-U
//!      impl row's ledger claim on the same defect class)
//!      now name all 18 census fields verbatim.
//!  F-W25TL-REV-3 (n) -- the persona's `req ok` verdict was
//!      `rcv >= 10 && memcmp(rb, "GET /w25tl", 10) == 0` --
//!      10 of the 39 staged request bytes, asymmetric with
//!      the response direction's byte-exact `rok`. CLOSED:
//!      the persona compares `rcv == 39 && memcmp(rb, <the
//!      complete request literal>, 39) == 0`.
//!  F-W25TL-REV-4 (n) -- the TRACK-U `| w25-tcp-listen |`
//!      row claimed "the 37-byte request arrives"; the
//!      request is 39 bytes on every surface. CLOSED: the
//!      row says 39-byte.
//!  F-W25TL-REV-5 (n) -- the data-riding-FIN arm's `w25tl
//!      fin seq=` print emitted the segment's START seq, not
//!      the FIN's edge `seq + plen` (latent -- this run took
//!      the bare-FIN arm). CLOSED: the data arm's operand is
//!      `seq.wrapping_add(plen as u32)`, the FIN's own
//!      sequence edge; the bare-FIN arm keeps `seq` (plen ==
//!      0 there, seq IS the edge).
//!
//! F-REV-1/F-REV-5 are print-label corrections on
//! `vmm_smoke/src/linux_leg.rs` (test domain), F-REV-3 alters
//! only the persona's verification strictness (the request
//! the wire stages is unchanged), F-REV-2/F-REV-4 are
//! claim-text -- no corrective carrier re-run is owed: the
//! committed carrier stays the runtime evidence under the
//! frozen pins and each fix's obligation is re-derived
//! host-side below. Zero `kernel/src`/`shared`/`init`/
//! `libveridian` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_TCP_LISTEN.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-tcp-listen.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-tcp-listen/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_tcp_listen.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_tcp_listen.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-TCP-LISTEN.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_TCP_LISTEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-tcp-listen.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_TCP_LISTEN.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-tcp-listen/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const MARK: &str = "corr-w25-tcp-listen";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Whitespace-flat form of a doc (claims wrap lines).
    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The last `w25tl done:` census line in the carrier.
    fn w25tl_census(log: &str) -> &str {
        log.lines()
            .filter(|l| l.contains("w25tl done:") && l.contains("lcn="))
            .last()
            .expect("w25tl census line")
    }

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

    // === F-W25TL-REV-1: the synack port field named honestly

    /// Re-derived: the wire's only TCP-segment builder still
    /// hardcodes `sport = W25TL_EPH` (8425), so no wire path
    /// can emit a `sport=8025` segment -- the observed SYN|ACK
    /// is the guest stack's own, whose SOURCE port is the
    /// bound listener 8025 and whose real destination port is
    /// the wire's ephemeral. The print block now labels the
    /// field `sport=` (operand still `lst_lport`); the wire's
    /// own SYN marker keeps its `dport=` label -- that one IS
    /// a destination-port read (the wire dials :8025). The
    /// committed carrier's mislabeled line stays as the
    /// frozen evidence.
    #[test]
    fn corr_rev1_synack_label_honest() {
        let leg = read_anchor(LEG_RS);
        // The builder's hardcoded ephemeral source -- the
        // provenance tell that makes `dport` on the observed
        // SYN|ACK equal 8425, not 8025.
        assert!(
            leg.contains("const W25TL_EPH: u16 = 8425"),
            "W25TL_EPH drifted"
        );
        assert!(
            leg.contains("out[t..t + 2].copy_from_slice(&W25TL_EPH.to_be_bytes())"),
            "w25tl_tcp_seg sport write drifted"
        );
        // The corrected print block: `sport=` names the bound
        // listener port; the operand is unchanged.
        let at = leg.find("w25tl synack seq=").expect("synack print");
        let window = &leg[at..at + 600];
        assert!(window.contains(" ack="), "synack ack field drifted");
        assert!(
            window.contains(" sport="),
            "synack marker never named the field `sport`"
        );
        assert!(
            !window.contains(" dport="),
            "synack marker still labels the source port `dport`"
        );
        assert!(
            window.contains("print_u64(u64::from(self.lst_lport))"),
            "synack operand no longer the bound lport"
        );
        // The sibling wire-SYN marker keeps its correct dport
        // label -- the wire's SYN really dials :8025.
        let syn_at = leg.find("w25tl syn seq=").expect("syn print");
        let synw = &leg[syn_at..syn_at + 400];
        assert!(
            synw.contains(" dport="),
            "wire SYN marker lost its (correct) dport field"
        );
        assert!(
            synw.contains("print_u64(u64::from(lport))"),
            "wire SYN operand drifted"
        );
        // The committed carrier keeps the old label verbatim
        // -- frozen evidence of the defect, not edited.
        let log = read_anchor(LOG);
        let committed = log
            .lines()
            .find(|l| l.contains("w25tl synack seq="))
            .expect("committed synack marker");
        assert!(
            committed.contains("seq=0xa3c36b2d") && committed.contains("ack=0x77251001"),
            "committed synack edges drifted"
        );
    }

    // === F-W25TL-REV-2: the census quote verbatim

    /// Re-derived: the committed carrier's final census really
    /// is the 18-field line `lcn=1 knk=1 syn=1 sya=1 est=1
    /// rqs=1 drx=1 rby=28 aks=1 pak=1 fin=1 fna=1 cls=1 rok=1
    /// lux=0 lrs=0 lck=0 ldp=0` (the dup arm it counts is
    /// re-anchored in the leg), and the lane doc's "the
    /// `w25tl done:` line reads" quote now names every field
    /// verbatim -- `ldp=0` included, no `>=` paraphrase. The
    /// TRACK-U impl row's ledger claim is verbatim too.
    #[test]
    fn corr_rev2_census_quote_verbatim() {
        let log = read_anchor(LOG);
        let census = w25tl_census(&log);
        // All 18 fields present on the carrier, in order.
        let want = "lcn=1 knk=1 syn=1 sya=1 est=1 rqs=1 drx=1 \
                    rby=28 aks=1 pak=1 fin=1 fna=1 cls=1 rok=1 \
                    lux=0 lrs=0 lck=0 ldp=0";
        assert_eq!(
            flat(census),
            format!("[vmm_smoke] w25tl done: {want}")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            "carrier census drifted"
        );
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("self.lst_dup += 1"), "dup arm drifted");
        // The lane doc's quote is now the verbatim 18-field
        // read -- flat form so the line wrap cannot hide a
        // dropped field.
        let doc = flat(&read_anchor(LANE_DOC));
        let q_at = doc
            .find("the `w25tl done:` line reads")
            .expect("doc census claim missing");
        let quote = &doc[q_at..doc.len().min(q_at + 400)];
        assert!(
            quote.contains(want),
            "doc census quote is not the verbatim 18-field read"
        );
        assert!(
            !quote.contains(">="),
            "doc census quote still paraphrases `=` as `>=`"
        );
        // The TRACK-U impl row's ledger claim -- same defect
        // class, corrected on the same surface it rode.
        let ledger = read_anchor(TRACKER);
        let rowf = flat(tracker_row(&ledger, "w25-tcp-listen"));
        assert!(
            rowf.contains(want),
            "TRACK-U impl row's ledger claim is not verbatim"
        );
        assert!(
            !rowf.contains(">="),
            "TRACK-U impl row still paraphrases census fields"
        );
    }

    // === F-W25TL-REV-3: the request check byte-exact

    /// Re-derived: the wire still stages the complete 39-byte
    /// `W25TL_REQ` literal (recomputed from the leg's own
    /// constant), the carrier records `n=39` on every
    /// surface, and the persona's `req ok` verdict now
    /// compares `rcv == 39 && memcmp(rb, <the full request
    /// literal>, 39) == 0` -- the same strictness the wire's
    /// `rok` verdict holds on the response direction.
    #[test]
    fn corr_rev3_req_byte_exact() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains(
                "const W25TL_REQ: &[u8] = \
                 b\"GET /w25tl HTTP/1.0\\r\\nHost: veridian\\r\\n\\r\\n\";"
            ),
            "W25TL_REQ literal drifted"
        );
        // The staged literal is 39 bytes, recomputed here.
        let req = b"GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n";
        assert_eq!(req.len(), 39, "request literal length");
        let log = read_anchor(LOG);
        for needle in ["w25tl req n=39 staged", "w25tl recv rc=39"] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // The persona's verdict block: byte-exact over the
        // complete request, not a 10-byte prefix.
        let init = read_anchor(INIT_C);
        let ok_at = init.find("w25tl req ok").expect("req-ok print");
        let back = &init[ok_at.saturating_sub(900)..ok_at];
        assert!(back.contains("memcmp"), "req-ok compare drifted");
        assert!(back.contains("rcv == 39"), "req-ok no longer bounds n");
        assert!(
            back.contains("\"GET /w25tl HTTP/1.0\\r\\n\"")
                && back.contains("\"Host: veridian\\r\\n\"")
                && back.contains("39) == 0"),
            "persona req check is not byte-exact over 39 bytes"
        );
        // The 10-byte prefix shape is gone.
        assert!(
            !init.contains("\"GET /w25tl\","),
            "the prefix-only compare literal is still present"
        );
    }

    // === F-W25TL-REV-4: the ledger row's byte count

    /// Re-derived: `W25TL_REQ` is 39 bytes (recomputed from
    /// the literal), the carrier's own surfaces read 39
    /// (`req n=39 staged`, `recv rc=39`, `req ok=1 n=39`),
    /// and the TRACK-U `| w25-tcp-listen |` row now claims
    /// the 39-byte request -- the stale 37-byte claim is gone
    /// from the whole ledger.
    #[test]
    fn corr_rev4_tracker_39_bytes() {
        let req = b"GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n";
        assert_eq!(req.len(), 39);
        let log = read_anchor(LOG);
        for needle in ["w25tl req n=39 staged", "w25tl req ok=1 n=39"] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-tcp-listen");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            row.contains("39-byte request"),
            "impl row never corrected the request byte count"
        );
        assert!(
            !ledger.contains("37-byte request"),
            "the stale byte-count claim survives on the ledger"
        );
    }

    // === F-W25TL-REV-5: the FIN marker's edge-aware operand

    /// Re-derived: in the data arm (between the `lst_drx`
    /// bump and the first `w25tl finack staged`), the `w25tl
    /// fin seq=` operand is `seq.wrapping_add(plen as u32)` --
    /// the FIN's own sequence edge after this segment's data
    /// (the same edge `lst_gnxt` folds in via `plen` + the FIN
    /// flag). The bare-FIN arm keeps `u64::from(seq)` --
    /// correct there because plen == 0 makes seq the edge.
    #[test]
    fn corr_rev5_fin_edge_aware() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("self.lst_drx += 1"), "data arm gone");
        // The gnxt fold the edge mirrors: plen + the FIN flag.
        assert!(
            leg.contains("flags & W23_FIN != 0"),
            "gnxt FIN-fold drifted"
        );
        assert_eq!(
            leg.matches("w25tl fin seq=").count(),
            2,
            "fin marker sites drifted"
        );
        let a = leg.find("self.lst_drx += 1").unwrap();
        let b = leg[a..].find("w25tl finack staged").unwrap() + a;
        let region = &leg[a..b];
        let at = region
            .find("w25tl fin seq=")
            .expect("data-arm fin print gone");
        let site = &region[at..region.len().min(at + 300)];
        assert!(
            site.contains("seq.wrapping_add(plen as u32)"),
            "data-riding `w25tl fin seq=` is not the FIN edge \
             (seq + plen)"
        );
        assert!(
            !site.contains("print_hex(u64::from(seq))"),
            "data-riding `w25tl fin seq=` still prints the \
             segment's START seq"
        );
        // The bare-FIN arm (plen == 0 -> seq IS the edge)
        // keeps the plain operand.
        let bare = leg[b..].find("w25tl fin seq=").map(|i| b + i);
        let bare_site = &leg[bare.expect("bare-fin print gone")..];
        let bare_site = &bare_site[..bare_site.len().min(300)];
        assert!(
            bare_site.contains("print_hex(u64::from(seq))"),
            "bare-FIN arm lost its (correct) seq operand"
        );
    }

    // === defect pins + addendum ===

    /// The five `defect_*_w25tl_rev*` pins are present
    /// verbatim in the frozen review file, the five finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w25tl_rev1_synack_dport_mislabel",
            "defect_n_w25tl_rev2_census_quote_drops_ldp",
            "defect_n_w25tl_rev3_req_prefix_only",
            "defect_n_w25tl_rev4_tracker_req_bytes_39",
            "defect_n_w25tl_rev5_fin_seq_mislabel",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in [
            "F-W25TL-REV-1",
            "F-W25TL-REV-2",
            "F-W25TL-REV-3",
            "F-W25TL-REV-4",
            "F-W25TL-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-tcp-listen)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian` bytes; the
    /// `vmm_smoke/src` delta is exactly the named
    /// `linux_leg.rs` print-label corrections; the `tools`
    /// delta is exactly the w25tl persona block in
    /// `net-init.c`; the frozen review pin file carries zero
    /// bytes in the delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(&base, &["kernel/src", "shared", "init", "libveridian"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly the named \
             linux_leg.rs corrections: {smoke:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        for n in &tools {
            assert_eq!(n, INIT_C, "undeclared tools byte in the lane delta: {n}");
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the
    /// review doc, and the corrected lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-tcp-listen |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-tcp-listen |"));
        assert!(
            tracker_row(&ledger, "w25-tcp-listen").is_ascii()
                && tracker_row(&ledger, "corr-w25-tcp-listen").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_tcp_listen;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_tcp_listen;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_tcp_listen\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-tcp-listen |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25TL-REV-1",
            "F-W25TL-REV-2",
            "F-W25TL-REV-3",
            "F-W25TL-REV-4",
            "F-W25TL-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, INIT_C] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-tcp-listen/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-tcp-listen/**/*.log",
            "!kernel/logs/corr-w25-tcp-listen/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
