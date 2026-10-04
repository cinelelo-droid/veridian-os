//! CORRECTIVE leg -- lane `corr-w25-udp-datagram` closing the
//! three note-grade findings of the hostile review
//! `rev-w25-udp-datagram` (verdict SOUND -- 0c/0M/0m/3n, report
//! `docs/reviews/REVIEW-W25-UDP-DATAGRAM.md`, merged at
//! `22d761b78`). The `defect_n_w25ud_rev{1..3}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs` assert
//! the corrected states; the closures land with zero edits to
//! the review pin file's `defect_*` assertions and zero edits
//! to the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-udp-datagram)` section closes the
//! report).
//!
//! Findings + closures:
//!  F-W25UD-REV-1 (n) -- the `| w25-udp-datagram |` TRACK-U
//!      row's host-pins cell claimed "11 tests" while
//!      `r_w25_udp_datagram.rs` carries exactly 10 #[test]
//!      functions (the lane's own sidecar recorded "own 9/10
//!      green"). CLOSED: the cell names the real count (10)
//!      and the Re-aim cell carries the correction provenance
//!      naming the merged claim verbatim.
//!  F-W25UD-REV-2 (n) -- the `W25UD_ANS` doc comment claimed
//!      the echoed nonce is "the reply's causal bind to its
//!      request: a staged template could never carry the
//!      guest's drawn value" -- but the nonce is a compile-time
//!      constant baked into the persona's `req[]`, so a
//!      same-tree staged template could carry it. CLOSED: the
//!      comment now names the real mechanism (the dispatch arm
//!      extracts the nonce from the request's own bytes and the
//!      guest memcmp's the echo against `req + 6`) and
//!      discloses the constant.
//!  F-W25UD-REV-3 (n) -- the persona's `w25ud tx` mark printed
//!      `nonce=0x25da1e05 len=%u` as compile-time literals
//!      (format constant + `sizeof req`) among the measured
//!      `rc=`/`lport=` fields. CLOSED: `nonce` is extracted
//!      from the request's own bytes at runtime and `len` is
//!      the sendto() result itself -- every field on the mark
//!      is measured. The emitted text is byte-identical on
//!      this run (`nonce=0x25da1e05 len=10`), and the carrier
//!      was re-emitted on the merged tip so the runtime
//!      evidence is the corrected binary's own output.
//!
//! defect_n_w25ud_rev1 flips green by real change. rev2 and
//! rev3 stay red-by-shape: each carries re-anchors that needle
//! the defect evidence itself (`"template could never carry
//! the guest's drawn value"` / `"nonce=0x25da1e05 len=%u
//! lport=%u "` + `(unsigned)sizeof req`), substrings their own
//! FIXED asserts forbid on the same surface -- the conditions
//! are mutually exclusive, so the pins fail their re-anchors
//! at head where they failed the FIXED assert at base. The
//! semantic obligations are met by real change and re-derived
//! here; re-aiming the re-anchors is an integrator-owned heal
//! on the frozen review file (the corr lane never edits the
//! defect_* assertions).
//!
//! Corr doc `docs/tracku/CORR_W25_UDP_DATAGRAM.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-udp-datagram.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-udp-datagram/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_udp_datagram.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_udp_datagram.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-UDP-DATAGRAM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_UDP_DATAGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-udp-datagram.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_UDP_DATAGRAM.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.cmd.txt";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-udp-datagram.cmd.txt";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/net-init.c";
    const MARK: &str = "corr-w25-udp-datagram";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// sha256 of a repo file via the system tool.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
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

    /// Parse `key=0x<hex>` from a marker line.
    fn field_hex32(line: &str, name: &str) -> u32 {
        let at = line.find(name).expect("hex field missing");
        let s = &line[at + name.len()..];
        let tok = s
            .strip_prefix("0x")
            .expect("hex field missing 0x")
            .split(|c: char| !c.is_ascii_hexdigit())
            .next()
            .unwrap_or("0");
        u32::from_str_radix(tok, 16).expect("hex32")
    }

    // === F-W25UD-REV-1: the tracker row names the real count

    /// Re-derived: the `| w25-udp-datagram |` impl row's
    /// host-pins cell names exactly the count of #[test]
    /// functions the pin file carries (10), and the row still
    /// carries the merged claim inside the correction
    /// provenance -- the defect pin's re-anchor
    /// (`row.contains("11 tests")`) keeps an honest anchor
    /// while its FIXED assert (`row.contains("10 tests")`)
    /// holds on the corrected count.
    #[test]
    fn corr_rev1_tracku_count_corrected() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-udp-datagram");
        assert!(!row.is_empty(), "the impl row is gone");
        let pin = read_anchor(IMPL_PIN);
        let real = pin.matches("#[test]").count();
        assert_eq!(real, 10, "impl pin count moved");
        assert!(
            row.contains("10 tests"),
            "the row does not name the real count"
        );
        // The claim cell must not present 11 as the count --
        // the `; <n> tests |` cell terminator binds the real
        // number; the merged figure survives only inside the
        // correction provenance.
        assert!(
            row.contains("; 10 tests |"),
            "the host-pins cell does not terminate on the real count"
        );
        let at = row.find("11 tests").expect("provenance quote gone");
        let win = &row[at.saturating_sub(120)..at + 40.min(row.len() - at)];
        assert!(
            win.contains("corr-w25-udp-datagram")
                || win.contains("merged row")
                || win.contains("claimed"),
            "the `11 tests` mention is not labeled as the corrected claim"
        );
    }

    // === F-W25UD-REV-2: the W25UD_ANS comment names the
    //        extract-and-echo mechanism

    /// Re-derived: the `W25UD_ANS` doc comment names the real
    /// bind -- the dispatch arm extracts the nonce from the
    /// request's own bytes and copies it into the reply, the
    /// guest memcmp's the echo against its own `req + 6` -- and
    /// discloses that the nonce is a compile-time constant
    /// (never an unpredictability claim). The arm's extraction
    /// site and the guest's verify are re-read from source,
    /// not just the comment's say-so.
    #[test]
    fn corr_rev2_ans_comment_names_echo() {
        let leg = read_anchor(LEG_RS);
        // The overclaim wording is gone.
        assert!(
            !leg.contains("could never carry the guest's drawn value"),
            "nonce overclaim still in the W25UD_ANS comment"
        );
        // The comment names the mechanism: extraction site +
        // guest verify + the constant disclosed.
        let at = leg.find("const W25UD_ANS").expect("W25UD_ANS gone");
        let comment = &leg[at.saturating_sub(1500)..at];
        for needle in ["m[W25UD_REQ.len()..]", "req + 6", "compile-time"] {
            assert!(
                comment.contains(needle),
                "W25UD_ANS comment does not name the mechanism: {needle} absent"
            );
        }
        // The arm really extracts the nonce from the request
        // bytes and the guest really memcmp's the echo.
        assert!(
            leg.contains("m[W25UD_REQ.len() + 3]"),
            "the arm's nonce extraction site is gone"
        );
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("memcmp(rb + 11, req + 6, 4)"),
            "the guest's echo verify is gone"
        );
        assert!(
            init.contains("0x25, 0xda, 0x1e, 0x05 /* the lane nonce */"),
            "the persona's compile-time nonce is gone"
        );
    }

    // === F-W25UD-REV-3: the tx mark's fields are measured

    /// Re-derived: the `w25ud tx` mark's `nonce` is extracted
    /// from the request's own bytes (req[6..10] BE32 -- a
    /// buffer rewrite or a different request would change the
    /// printed value) and `len` is the sendto() result `sr`
    /// (a short or failed send prints itself); `lport`/`rc`/
    /// `errno` were measured already. The format literal no
    /// longer carries the hex value and `sizeof req` is not
    /// presented as the send length. The re-emitted carrier's
    /// mark is re-decoded field-by-field: nonce equals the
    /// request payload's own nonce bytes and len equals the
    /// sendto return.
    #[test]
    fn corr_rev3_tx_mark_measured() {
        let init = read_anchor(INIT_C);
        // The compile-time literals are gone from the emit.
        assert!(
            !init.contains("nonce=0x25da1e05 len=%u"),
            "w25ud tx still prints compile-time literals"
        );
        assert!(
            !init.contains("(unsigned)sizeof req"),
            "the send-length field still names sizeof"
        );
        // The nonce is derived from the request buffer.
        assert!(
            init.contains("(unsigned)req[6] << 24") && init.contains("(unsigned)req[9]"),
            "the nonce is not extracted from req[]"
        );
        // The emit: format `nonce=0x%08x len=%zd` fed by the
        // derived nonce and the sendto result.
        let at = init.find("w25ud tx ").expect("tx mark gone");
        let emit = &init[at..init.len().min(at + 700)];
        for needle in ["nonce=0x%08x", "len=%zd", "rn, sr", "rc=%zd"] {
            assert!(
                emit.contains(needle),
                "tx emit missing derived piece {needle}"
            );
        }
        // The re-emitted carrier's mark: verbatim shape, and
        // every field decodes to the request's own bytes /
        // the real send.
        let log = read_anchor(LOG);
        let tx = log
            .lines()
            .find(|l| l.contains("w25ud tx "))
            .expect("tx mark absent from the carrier");
        let nonce = field_hex32(tx, "nonce=");
        let len = field(tx, "len=");
        let rc = field(tx, "rc=");
        let reqline = log
            .lines()
            .find(|l| l.contains("w25ud req="))
            .expect("request payload mark absent");
        // req=57323555445125da1e05 -- bytes 6..10 are the nonce.
        let hx = reqline
            .split("w25ud req=")
            .nth(1)
            .expect("req hex")
            .split(|c: char| !c.is_ascii_hexdigit())
            .next()
            .unwrap_or("");
        assert_eq!(hx.len(), 20, "request payload not 10B");
        let wire_nonce = u32::from_str_radix(&hx[12..20], 16).expect("nonce bytes");
        assert_eq!(
            nonce, wire_nonce,
            "the mark's nonce does not equal the request's bytes"
        );
        assert_eq!(len, rc, "len does not name the sendto result");
        assert_eq!(nonce, 0x25da1e05, "nonce drifted");
        assert_eq!(len, 10, "len drifted");
    }

    // === The carrier was re-emitted on the merged tip

    /// Re-emit bookkeeping: the committed carrier is the
    /// corrected persona's own run -- the runner-written
    /// cmd.txt's iter1 fields bind it (sha256 + terminal
    /// marker + zero misses + clean exit), and the census it
    /// pins is the exact exchange. Pins and surfaces that
    /// hashed the reviewed carrier verbatim were re-aimed to
    /// this emission, never weakened.
    #[test]
    fn carrier_reemitted_consistent() {
        let cmd = read_anchor(LOG_CMD);
        let sha = sha256_of(LOG);
        let iter = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .expect("cmd.txt missing iter1_log_sha256");
        let claimed = iter.split('=').nth(1).unwrap_or("");
        assert_eq!(
            claimed, sha,
            "iter1_log_sha256 does not match the committed log"
        );
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        let log = read_anchor(LOG);
        // The exchange chain is verbatim on the new emission.
        for needle in [
            "w25ud req nonce=0x25da1e05 sport=",
            "w25ud ans staged",
            "w25ud tx nonce=0x25da1e05 len=10 lport=",
            "w25ud req=57323555445125da1e05",
            "w25ud rx len=15 peer=10.0.2.2:9525",
            "w25ud ans=57323555442d5245504c5925da1e05",
            "w25ud ans ok=1 peerok=1",
            "w25ud udp-delta in=1 out=1",
            "w25ud done: udq=1 uda=1 udv=1 udb=0 udk=0 udf=0",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // The impl sidecar names the same emission.
        let implsc = read_anchor(IMPL_SIDECAR);
        assert!(
            implsc.contains(&sha[..16]),
            "the impl sidecar does not name the re-emitted sha"
        );
    }

    // === The defect pins + finding ids are intact

    /// The three `defect_n_w25ud_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the three finding ids exist in the review
    /// doc, and the append-only corrective addendum marks
    /// every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25ud_rev1_tracku_pin_count_off_by_one",
            "defect_n_w25ud_rev2_nonce_template_overclaim",
            "defect_n_w25ud_rev3_tx_mark_literal_fields",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "row.contains(\"10 tests\")",
            "!leg.contains(\"could never carry the guest's drawn value\")",
            "!init.contains(\"nonce=0x25da1e05 len=%u\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25UD-REV-1", "F-W25UD-REV-2", "F-W25UD-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-udp-datagram)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, or `libveridian` bytes; the
    /// `init` delta is at most the loader census arm re-aim;
    /// the vmm_smoke delta is exactly `vmm_smoke/src/
    /// linux_leg.rs`; the tools delta is exactly the net-init
    /// persona. Review-side edits are confined to non-defect
    /// carrier re-aims.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for scope in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored production bytes in {scope}: {names:?}"
            );
        }
        let init = diff_names(&base, &["init"]);
        assert!(
            init.iter().all(|n| n == "init/src/loader.rs"),
            "init delta outside the loader census arm: {init:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly linux_leg.rs: {smoke:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        for n in &tools {
            assert_eq!(n, INIT_C, "undeclared tools byte in the lane delta: {n}");
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
    /// and `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-udp-datagram |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-udp-datagram |"));
        assert!(
            tracker_row(&ledger, "w25-udp-datagram").is_ascii()
                && tracker_row(&ledger, "corr-w25-udp-datagram").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_udp_datagram;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_udp_datagram;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_udp_datagram\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-udp-datagram |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25UD-REV-1", "F-W25UD-REV-2", "F-W25UD-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, INIT_C] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-udp-datagram/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-udp-datagram/**/*.log",
            "!kernel/logs/corr-w25-udp-datagram/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
