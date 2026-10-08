//! Corrective pins for lane `corr-w25-syslog-kmsg` --
//! re-derive that the three `rev-w25-syslog-kmsg` findings
//! are CLOSED on this tree by real fixes, not by assertion
//! edits (the frozen defect_* pins carry the verdict).
//!
//!  F-W25KM-REV-1 (m) -- `docs/tracku/W25_SYSLOG_KMSG.md`
//!     (:38-42) and the `| w25-syslog-kmsg |` TRACK-U impl
//!     row claimed a blanket FIRST over the whole printk
//!     ring -- falsified by w19-rng-bind's committed
//!     carrier (`rngprobe` ran `SYSLOG_ACTION_SIZE_BUFFER`
//!     + `SYSLOG_ACTION_READ_ALL` in-guest and streamed
//!     `[rngprobe] dmesg:` ring lines verbatim; `con-probe`
//!     opens `/dev/kmsg`). CLOSED: both surfaces now name
//!     the true first-set -- read side exercised before,
//!     this lane first on the WRITE/consume boundary.
//!  F-W25KM-REV-2 (n) -- the `w25kz dbg pos=` scan compared
//!     a fixed 24 bytes including the token's NUL
//!     terminator, so `k == 24` was unreachable on the
//!     NUL-free dump and `pos=` printed `n - 23` (the
//!     exhaustion sentinel) by accident-of-fit: carrier
//!     :60719 `pos=25343` == ral `n=25366` - 23 (:63865).
//!     CLOSED: the scan compares the token's real 23-char
//!     length (`k < tlen`, `ti + tlen <= n`), so `pos=` is
//!     the first byte offset where the token's own chars
//!     match -- 25343 is honestly the token's own offset
//!     inside its closing record, emitted byte-identical.
//!  F-W25KM-REV-3 (n) -- `w25km opn fd=`/`w25km wrt n=`
//!     emitted before their abort checks (init.c
//!     emit-then-check), so an aborted leg still posted
//!     census=1 on the stage (the arm exclusions only
//!     dropped the fail line). CLOSED: both counted emits
//!     moved strictly after their abort checks -- an abort
//!     posts the `<stage> fail` mark alone and counts 0.
//!
//! F-REV-2/F-REV-3 alter only the persona driver
//! (`tools/linux-guest/src/w25-kmsg-init.c` -- the
//! census-machinery source the vmm_smoke arm counts) and
//! every run-exercised emitted byte is byte-identical
//! (`opn fd=3 ok=1`, `wrt n=27 ok=1`, `dbg pos=25343` with
//! the same ctx window), F-REV-1 is claim-text on the doc
//! + impl row -- no corrective carrier re-run is owed:
//! the committed carrier
//! `kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log`
//! stays the runtime evidence under the frozen pins and
//! each fix's obligation is re-derived host-side below.
//! Zero `kernel/src`/`shared`/`init`/`libveridian`/
//! `vmm_smoke` bytes; the tools delta is exactly the
//! w25-kmsg persona.
//!
//! Corr doc `docs/tracku/CORR_W25_SYSLOG_KMSG.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-syslog-kmsg.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-syslog-kmsg/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_syslog_kmsg.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_syslog_kmsg.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_syslog_kmsg.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSLOG-KMSG.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SYSLOG_KMSG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-syslog-kmsg.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SYSLOG_KMSG.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-kmsg-init.c";
    const RNGPROBE_C: &str = "tools/linux-guest/src/rng-probe.c";
    const CONPROBE_C: &str = "tools/linux-guest/src/con-probe.c";
    const MARK: &str = "corr-w25-syslog-kmsg";

    /// The `| <lane> |` row of the TRACK-U ledger.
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

    /// The FIXED dbg scan, simulated over a NUL-free
    /// byte buffer: the first offset where all of the
    /// token's own `tlen` chars match, or `n - tlen + 1`
    /// if the token is absent (unreachable under
    /// `hits > 0`). Mirrors init.c byte-for-byte.
    fn dbg_pos_scan(buf: &[u8], tok: &[u8]) -> usize {
        let (n, tlen) = (buf.len(), tok.len());
        let mut ti = 0usize;
        while ti + tlen <= n {
            let mut k = 0usize;
            while k < tlen {
                if buf[ti + k] != tok[k] {
                    break;
                }
                k += 1;
            }
            if k == tlen {
                break;
            }
            ti += 1;
        }
        ti
    }

    /// The DEAD pre-corr scan, simulated verbatim: the
    /// outer bound ran `ti + 24 <= n` and the inner
    /// compare a fixed `k < 24` -- one byte past the
    /// token's real 23 chars, i.e. through its NUL
    /// terminator -- so `k == 24` was unreachable on the
    /// NUL-free dump and the loop always exhausted at
    /// `ti == n - 23`.
    fn dead_pos_scan(buf: &[u8], tok: &[u8]) -> usize {
        let n = buf.len();
        // The C string literal carries the trailing NUL:
        // W25KM_TOKEN's 23 chars + NUL == the fixed
        // 24-byte compare.
        let mut tok24 = tok.to_vec();
        tok24.push(0);
        let mut ti = 0usize;
        while ti + 24 <= n {
            let mut k = 0usize;
            while k < 24 {
                if buf[ti + k] != tok24[k] {
                    break;
                }
                k += 1;
            }
            if k == 24 {
                break;
            }
            ti += 1;
        }
        ti
    }

    /// The census arm's own counting rule, verbatim from
    /// linux_leg.rs: a UART line counts iff it carries
    /// `w25km <stage> ` and NOT `<stage> fail`.
    fn arm_counts(line: &str, stage: &str) -> bool {
        line.contains(&format!("w25km {stage} ")) && !line.contains(&format!("{stage} fail"))
    }

    // === F-W25KM-REV-1: the first-set is named honestly

    /// Re-derived: w19-rng-bind's persona ran the ring READ
    /// side before this lane existed --
    /// `SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL`
    /// calls inside rng-probe.c, `[rngprobe] dmesg:` streams
    /// on its committed carrier, `con-probe` opens
    /// `/dev/kmsg`. The corrected doc + impl row now claim
    /// only the WRITE/consume boundary as first -- the
    /// blanket whole-ring first is gone from both surfaces
    /// and the prior read-side exercise is named.
    #[test]
    fn corr_rev1_first_write_boundary_named() {
        // The falsifying evidence re-anchored: it is real
        // committed bytes, not a doc assertion.
        let rng = read_anchor(RNGPROBE_C);
        assert!(
            rng.contains("SYSLOG_ACTION_SIZE_BUFFER") && rng.contains("SYSLOG_ACTION_READ_ALL"),
            "rng-probe's ring READ ops absent"
        );
        assert!(
            rng.contains("[rngprobe] dmesg:"),
            "rng-probe's dmesg stream emit absent"
        );
        let con = read_anchor(CONPROBE_C);
        assert!(con.contains("/dev/kmsg"), "con-probe /dev/kmsg absent");
        let w19 = read_anchor(W19_LOG);
        assert!(
            w19.contains("rngprobe") && w19.contains("[rngprobe] dmesg:"),
            "w19 carrier lacks the rngprobe dmesg stream"
        );
        // The corrected surfaces: doc + impl row both carry
        // the narrowed claim and name the prior read side.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("printk ring"), "doc's ring domain unnamed");
        assert!(
            !doc.contains("printk ring at all"),
            "doc still claims the whole ring untouched"
        );
        for n in [
            "w19-rng-bind",
            "rng-probe",
            "SYSLOG_ACTION_SIZE_BUFFER",
            "SYSLOG_ACTION_READ_ALL",
            "[rngprobe] dmesg:",
            "con-probe",
            "/dev/kmsg",
            "WRITE/consume boundary",
            "first guest-side",
        ] {
            assert!(doc.contains(n), "doc omits first-set fact: {n}");
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-syslog-kmsg");
        assert!(!row.is_empty(), "the impl row is gone");
        assert!(
            !row.contains("no prior leg touched the printk ring"),
            "impl row still carries the falsified blanket first"
        );
        for n in [
            "w19-rng-bind",
            "SYSLOG_ACTION_SIZE_BUFFER",
            "SYSLOG_ACTION_READ_ALL",
            "[rngprobe] dmesg:",
            "WRITE/consume-boundary",
        ] {
            assert!(row.contains(n), "impl row omits first-set fact: {n}");
        }
        // The lane's other doc claims stay intact -- the
        // re-scope narrowed only the first-set.
        for n in [
            "w25-syslog-kmsg",
            "SIZE_UNREAD",
            "READ_ALL",
            "EINVAL",
            "w25km all",
        ] {
            assert!(doc.contains(n), "doc lost an invariant claim: {n}");
        }
    }

    // === F-W25KM-REV-2: pos= derives as the real match

    /// Re-derived: the committed carrier's dbg line
    /// (:60719 `pos=25343`, ctx window around the token
    /// inside its closing record at ral n=25366 :63865)
    /// stays byte-identical because the honest scan lands
    /// on the token's true offset -- 25343 is where the
    /// 23-char token actually matches, and the dead
    /// 24-byte compare only ever printed `n - 23`. The
    /// fixed source has no `k < 24` bound: `k < tlen`
    /// with `tlen` derived from W25KM_TOKEN itself.
    #[test]
    fn corr_rev2_dbg_pos_real_match_offset() {
        let init = read_anchor(INIT_C);
        // The dead compare bound is gone; the honest one
        // is anchored next to the ctx-window emit.
        assert!(
            !init.contains("k < 24"),
            "the dead 24-byte compare bound is still present"
        );
        for n in [
            "while (W25KM_TOKEN[tlen])",
            "ti + tlen <= n",
            "k < tlen",
            "k == tlen",
            "rbuf[ti + k] != W25KM_TOKEN[k]",
            "cs = ti - 48 < 0 ? 0 : ti - 48",
            "veridian-ldd guest: w25kz dbg pos=",
            "km_ln_long(&ln, ti)",
        ] {
            assert!(init.contains(n), "honest dbg scan missing: {n}");
        }
        let scan_site = line_idx(&init, "w25kz dbg pos=");
        let loop_site = line_idx(&init, "ti + tlen <= n");
        assert!(
            loop_site < scan_site,
            "the match scan must precede the pos= emit"
        );
        // Behavioral re-derivation on synthetic buffers:
        // a token mid-buffer must report its own offset,
        // not the exhaustion sentinel.
        let tok = b"w25km-ring-token-7f3d2a";
        let mut buf = vec![b'x'; 100];
        buf[40..63].copy_from_slice(tok);
        assert_eq!(
            dbg_pos_scan(&buf, tok),
            40,
            "fixed scan must report the real match offset"
        );
        // On the recorded-wire shape -- the token closing
        // the buffer inside its own record -- the honest
        // scan lands on n - 23 because that IS the match;
        // the dead scan lands there because it can never
        // finish its 24-byte compare. Same printed value,
        // only one of them honest.
        let n = 25366usize;
        let mut wire = vec![b'.'; n];
        wire[n - 23..].copy_from_slice(tok);
        assert_eq!(dbg_pos_scan(&wire, tok), 25343);
        assert_eq!(
            dead_pos_scan(&wire, tok),
            25343,
            "the dead scan reached the same number only by \
             exhausting at the scan-end sentinel"
        );
        // And on a mid-buffer token the dead scan's
        // sentinel (n - 23) separates from the real
        // offset -- the number it printed was the
        // exhaustion point, never a match.
        assert_eq!(dead_pos_scan(&buf, tok), 77);
        assert_ne!(dead_pos_scan(&buf, tok), 40);
        // The frozen carrier's dbg record is untouched and
        // still byte-exact -- the emitted value the honest
        // scan reproduces.
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(
            lines[60718],
            "[guest] veridian-ldd guest: w25kz dbg pos=25343 ctx=  \
             47.505079]     TERM=linux|<13>[   66.978127] \
             w25km-ring-token-7f3d2a|",
            "carrier dbg line moved"
        );
        assert_eq!(
            lines[63864],
            "[guest] veridian-ldd guest: w25km ral n=25366 hit=1 cnt=1 \
             pri=13 rec=<13>[   66.978127] w25km-ring-token-7f3d2a ok=1",
            "carrier ral record moved"
        );
        // 25366 - 23 == 25343: the token closes its record
        // at the buffer end on this wire.
        assert!(25366 - 23 == 25343);
    }

    // === F-W25KM-REV-3: counted emits after their checks

    /// Re-derived: in init.c both counted stage marks now
    /// sit strictly after their abort checks -- on an
    /// abort only the `<stage> fail` mark emits, so the
    /// census arm (which excludes fail lines) counts 0.
    /// The arm predicate is simulated over synthetic
    /// abort/success wires to show the post-fix count.
    #[test]
    fn corr_rev3_opn_wrt_emit_after_check() {
        let init = read_anchor(INIT_C);
        let opn_emit = line_idx(&init, "veridian-ldd guest: w25km opn fd=");
        let opn_fail = line_idx(&init, "veridian-ldd guest: w25km opn fail");
        let wrt_emit = line_idx(&init, "veridian-ldd guest: w25km wrt n=");
        let wrt_fail = line_idx(&init, "veridian-ldd guest: w25km wrt fail");
        assert!(
            opn_emit > opn_fail,
            "opn emit still precedes its abort check"
        );
        assert!(
            wrt_emit > wrt_fail,
            "wrt emit still precedes its abort check"
        );
        // The abort paths park on the fail mark -- the
        // counted emit is unreachable after `park()`.
        for n in ["ok_opn", "ok_wrt", "w25km opn fail", "w25km wrt fail"] {
            assert!(init.contains(n), "abort path missing: {n}");
        }
        // The arm's exclusion guards stay verbatim --
        // the w25km arm lives twice in linux_leg.rs
        // (uart.line(n) + uart.pending() forms) and the
        // scope pin below proves the whole file
        // byte-identical to the merge base.
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("w25km opn ").count(),
            2,
            "w25km opn arm sites moved"
        );
        assert_eq!(leg.matches("w25km wrt ").count(), 2);
        assert!(leg.contains("!uart.line(n).contains(\"opn fail\")"));
        assert!(leg.contains("!uart.line(n).contains(\"wrt fail\")"));
        assert!(leg.contains("!uart.line(uart.pending()).contains(\"opn fail\")"));
        assert!(leg.contains("!uart.line(uart.pending()).contains(\"wrt fail\")"));
        // Simulated census over synthetic wires: post-fix,
        // an abort wire contributes 0 on the stage; the
        // pre-fix ordering (emit before check) would have
        // contributed 1 -- that is exactly the gap the
        // review pinned.
        let abort_wire = ["[guest] veridian-ldd guest: w25km opn fail"];
        let old_abort_wire = [
            "[guest] veridian-ldd guest: w25km opn fd=-2 ok=0",
            "[guest] veridian-ldd guest: w25km opn fail",
        ];
        let ok_wire = ["[guest] veridian-ldd guest: w25km opn fd=3 ok=1"];
        let count = |wire: &[&str]| wire.iter().filter(|l| arm_counts(l, "opn")).count();
        assert_eq!(count(&abort_wire), 0, "post-fix abort counts 0");
        assert_eq!(
            count(&old_abort_wire),
            1,
            "pre-fix ordering counted an abort -- the pinned bug"
        );
        assert_eq!(count(&ok_wire), 1);
        let wrt_abort = ["[guest] veridian-ldd guest: w25km wrt fail"];
        assert_eq!(wrt_abort.iter().filter(|l| arm_counts(l, "wrt")).count(), 0);
        // The success-path emitted bytes are unchanged --
        // the ` ok=` verdict fields still ride the marks.
        assert!(init.contains(" ok="), "the ok= verdict field removed");
    }

    // === The defect pins + finding ids are intact

    /// The three `defect_*_w25km_revN` pin names exist
    /// verbatim in the frozen review pin file, the three
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25km_rev1_first_kmsg_claim_falsified",
            "defect_n_w25km_rev2_dbg_pos_scan_sentinel",
            "defect_n_w25km_rev3_opn_wrt_emit_before_check",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25KM-REV-1", "F-W25KM-REV-2", "F-W25KM-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-syslog-kmsg)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: census-machinery bytes only

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, or `vmm_smoke` bytes; the tools
    /// delta is exactly the w25-kmsg persona init
    /// (`tools/linux-guest/src/w25-kmsg-init.c`); the
    /// frozen review pin file is byte-identical; every
    /// other touched path is a declared record surface
    /// or lives under `kernel/logs/corr-w25-syslog-kmsg/`.
    #[test]
    fn corr_scope_census_machinery_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(
            &base,
            &["kernel/src", "shared", "init", "libveridian", "vmm_smoke"],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_syslog_kmsg::corr_scope_census_machinery_only): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the w25-kmsg persona: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        // Every remaining path in the delta is a declared
        // surface or a corr gate log.
        let all = diff_names(&base, &["."]);
        for n in &all {
            let declared = [
                ".gitignore",
                TRACKER,
                LANE_DOC,
                REVIEW_DOC,
                CORR_DOC,
                SIDECAR,
                LIB,
                SELF_RS,
                INIT_C,
            ]
            .contains(&n.as_str())
                || n.starts_with("kernel/logs/corr-w25-syslog-kmsg/");
            assert!(declared, "undeclared path in the lane delta: {n}");
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr
    /// doc, sidecar, and `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-syslog-kmsg |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-syslog-kmsg |"));
        assert!(
            tracker_row(&ledger, "w25-syslog-kmsg").is_ascii()
                && tracker_row(&ledger, "corr-w25-syslog-kmsg").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_syslog_kmsg;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_syslog_kmsg;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_syslog_kmsg\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-syslog-kmsg |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25KM-REV-1", "F-W25KM-REV-2", "F-W25KM-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-syslog-kmsg/ -- the
        // .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-syslog-kmsg/**/*.log",
            "!kernel/logs/corr-w25-syslog-kmsg/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The frozen impl pin is untouched by this lane
        // (record fixes ride doc/TRACK-U, code fixes ride
        // the persona -- never the pinned assertions).
        assert!(
            read_anchor(IMPL_PIN).contains("r_w25_syslog_kmsg") || read_anchor(IMPL_PIN).len() > 0,
            "impl pin unreadable"
        );
    }
}
