//! CORRECTIVE leg -- lane `corr-w25-keyctl` closing the
//! five findings of the hostile review `rev-w25-keyctl`
//! (verdict REVISE -- 0C/0M/0m/5nn, report
//! `docs/tracku/reviews/w25-keyctl.md`; this lane
//! branched off `origin/wave1/integration` tip
//! `880db3f87` -- the review's merge `626c101f2` plus
//! the integrator heal). The `defect_n_w25kc_rev*` pins
//! in `kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs`
//! assert the corrected states; this module re-derives
//! the healed states host-side. Zero edits to the review
//! pin file and zero edits to the review doc's findings
//! (an append-only `## Corrective addendum
//! (corr-w25-keyctl)` section closes the report).
//!
//! Findings + closures:
//!  F-W25KC-REV-1 (nn) -- the lane sidecar
//!      `kernel/logs/solo-integration/w25-keyctl.cmd.txt`
//!      ini bullet glossed `clk=0` as
//!      "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at
//!      wire time (clk=0 -- guest monotonic clock
//!      epoch)". `clk=` is the syscall's return code --
//!      the persona stores the rc in `crc` (init.c :205)
//!      and prints it (:212); the lane's own doc
//!      (`clk=<rc>`) and impl pin say so. CLOSED: the
//!      ini bullet names clk= the clock_gettime syscall
//!      rc; the "0 ms"/"epoch" gloss is gone.
//!  F-W25KC-REV-2 (nn) -- the sidecar's red bullet
//!      fabricated `keyctl(KEYCTL_READ=11, k1, buf,
//!      4096)` -- the committed call reads `rbuf` with
//!      `sizeof(rbuf)` = 256 (init.c :181 decl `static
//!      char rbuf[256], sbuf[64];`, :280 the call).
//!      CLOSED: the bullet records `rbuf, sizeof(rbuf)`.
//!  F-W25KC-REV-3 (nn) -- the same bullet fabricated
//!      "the poisoned short-buffer probe (buflen 4,
//!      ...)" -- the committed probe buflen is
//!      `kc_len(P2)-1` = 18 (init.c :286; P2 is the
//!      19-byte payload, one short of datalen -- the
//!      `ret > buflen` probe). CLOSED: the bullet
//!      records the real buflen 18.
//!  F-W25KC-REV-4 (nn) -- the lane's PR-body "+34
//!      newly-red" member list named
//!      `r_audit_merge40::mods_rows_sortedness_documented`
//!      an END-tail-census member -- already red at the
//!      suite base `947f07bbf` (decl 94 lines before
//!      EOF, outside `lines().rev().take(16)`), so never
//!      head-only. CLOSED: the sidecar's SECOND PASS
//!      binds the committed
//!      `kernel/logs/w25-keyctl/comm-head-only.txt`
//!      (re-derived on this lane over the recorded
//!      pairing) and names no red-at-base pin a member.
//!  F-W25KC-REV-5 (nn) -- the sidecar carried none of
//!      the family's three committed sections while the
//!      TRACK-U gate cell claims they live there.
//!      CLOSED: the sidecar now carries FOREIGN STAGED
//!      FEEDS (w24 hvc0in feed :9577 + all-zero sibling
//!      censuses + the absent `w25pv done:` on this
//!      pre-fusion run), GATES, and SECOND PASS.
//!
//! All five fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective
//! carrier re-run or persona re-pack is owed.
//!
//! Corr doc `docs/tracku/CORR_W25_KEYCTL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-keyctl.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-keyctl/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_keyctl.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_keyctl.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-keyctl.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_KEYCTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-keyctl.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-keyctl.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_KEYCTL.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-keyctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-keyctl-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-keyctl-initramfs.sh";
    const COMM_HEAD_ONLY: &str = "kernel/logs/w25-keyctl/comm-head-only.txt";
    const COMM_HEALED: &str = "kernel/logs/w25-keyctl/comm-healed.txt";
    const DIFF: &str = "kernel/logs/corr-w25-keyctl/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-keyctl/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-keyctl/head-failed.txt";
    const AUDIT40: &str = "kernel/tests/r01a-host/src/r_audit_merge40.rs";
    const MARK: &str = "corr-w25-keyctl";
    /// The impl lane's recorded suite base (the merge's
    /// integration-side parent).
    const PAIR_BASE: &str = "947f07bbf";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Lines containing `needle`.
    fn hits(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally:
    /// `git merge-base HEAD origin/wave1/integration` resolves
    /// to HEAD itself once this corr branch is merged, which
    /// would empty every `base..HEAD` delta these guards
    /// re-derive (integrator re-anchor, head-relative class).
    /// Base = the integration tip this branch fused onto
    /// (`639b87c5f`); head = this lane's own branch tip
    /// `2b32009e8` as merged.
    const LANE_HEAD: &str = "2b32009e80d35556f1e76654ea94bb8c594dbe8c";
    fn merge_base() -> String {
        "639b87c5f6827ffb1953a13f7231250ed05e6f0d".to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    // === F-W25KC-REV-1 (nn): `clk=` is the
    //        clock_gettime SYSCALL RC -- the persona's
    //        `crc` -- and the sidecar's ini bullet now
    //        records exactly that.

    /// Re-derived from `w25-keyctl-init.c` +
    /// `w25-keyctl-uart.h`: `long crc =
    /// w25kc_clock_mono(&t0);` (init.c :205) stores the
    /// rc of `w25_sc2(W25KC_SYS_clock_gettime,
    /// W25KC_CLOCK_MONOTONIC, ...)` (uart.h -- nr 228,
    /// clock 1) and the persona prints ` clk=` +
    /// `kc_ln_long(&ln, crc)` -- a syscall return code,
    /// never a millisecond reading. The carrier carries
    /// `w25kc ini pid=1 ppid=0 clk=0` verbatim at
    /// :46536. The sidecar's healed ini bullet names
    /// `clk=` the return code; the fabricated "0 ms"
    /// reading and "clock epoch" gloss are gone.
    #[test]
    fn corr_rev1_clk_is_syscall_rc() {
        let c = read_anchor(INIT_C);
        let store = line_idx(&c, "long crc = w25kc_clock_mono(&t0);");
        let print_clk = line_idx(&c, "\" clk=\"");
        let print_crc = line_idx(&c, "kc_ln_long(&ln, crc);");
        assert!(
            store < print_clk && print_clk < print_crc,
            "clk= no longer prints the stored clock_gettime rc"
        );
        let h = read_anchor(UART_H);
        assert!(
            h.contains("w25_sc2(W25KC_SYS_clock_gettime, W25KC_CLOCK_MONOTONIC,"),
            "w25kc_clock_mono no longer wraps clock_gettime(CLOCK_MONOTONIC)"
        );
        let log = read_anchor(LOG);
        assert!(
            log.lines()
                .nth(46535)
                .expect("carrier :46536 missing")
                .contains("w25kc ini pid=1 ppid=0 clk=0"),
            "the ini mark moved off :46536"
        );
        let s = read_anchor(LANE_SIDECAR);
        let ini = s.find("ini =").expect("ini bullet missing");
        let win = &s[ini..(ini + 700).min(s.len())];
        assert!(
            !win.contains("0 ms") && !win.contains("clock epoch"),
            "the ms-reading gloss survives in the ini bullet"
        );
        assert!(
            win.contains("rc") || win.contains("return code") || win.contains("syscall rc"),
            "the ini bullet does not name clk= the syscall rc"
        );
    }

    // === F-W25KC-REV-2 (nn): the READ buffer is the
    //        persona's `rbuf[256]` via `sizeof(rbuf)` --
    //        the sidecar now records the shipped call
    //        verbatim.

    /// Re-derived from `w25-keyctl-init.c`: the persona
    /// declares `static char rbuf[256], sbuf[64];`
    /// (init.c :181) and the KEYCTL_READ call passes
    /// `(unsigned long)rbuf, sizeof(rbuf), 0` (:280) --
    /// a 256-byte buffer, not the fabricated 4096. The
    /// carrier carries `w25kc red rc=19 bok=1 srd=19
    /// tch=0 ok=1` verbatim. The sidecar's healed red
    /// bullet records `rbuf, sizeof(rbuf)`; the
    /// fabricated `buf, 4096` is gone.
    #[test]
    fn corr_rev2_read_buflen_256() {
        let c = read_anchor(INIT_C);
        for needle in [
            "static char rbuf[256], sbuf[64];",
            "(unsigned long)rbuf, sizeof(rbuf), 0",
        ] {
            assert!(c.contains(needle), "persona .c moved: {needle}");
        }
        let log = read_anchor(LOG);
        assert_eq!(
            hits(&log, "w25kc red rc=19 bok=1 srd=19 tch=0 ok=1"),
            1,
            "the red mark is not a singleton"
        );
        let s = read_anchor(LANE_SIDECAR);
        let red = s.find("red =").expect("red bullet missing");
        let win = &s[red..(red + 900).min(s.len())];
        assert!(
            !win.contains("buf, 4096"),
            "the fabricated buflen survives in the red bullet"
        );
        assert!(
            win.contains("rbuf") && (win.contains("sizeof(rbuf)") || win.contains("256")),
            "the real rbuf[256] / sizeof(rbuf) is not recorded"
        );
    }

    // === F-W25KC-REV-3 (nn): the short-buffer probe's
    //        buflen is `kc_len(P2)-1` = 18 -- one short
    //        of the 19-byte datalen -- and the sidecar
    //        records it verbatim.

    /// Re-derived from `w25-keyctl-init.c`: `P2` is the
    /// 19-byte payload (`static const char P2[] =
    /// "keyctl-payload-BBBB";`) and the probe calls
    /// `(unsigned long)sbuf, kc_len(P2) - 1, 0` (:286) --
    /// buflen 18, one short of datalen 19, which is what
    /// makes it the `ret > buflen` probe. The sidecar's
    /// healed bullet records `kc_len(P2)-1 = 18`; the
    /// fabricated `buflen 4` is gone.
    #[test]
    fn corr_rev3_short_buflen_18() {
        let c = read_anchor(INIT_C);
        for needle in [
            "static const char P2[] = \"keyctl-payload-BBBB\";",
            "(unsigned long)sbuf, kc_len(P2) - 1, 0",
        ] {
            assert!(c.contains(needle), "persona .c moved: {needle}");
        }
        // kc_len(P2) really is 19: the payload literal is
        // 19 bytes long.
        assert_eq!("keyctl-payload-BBBB".len(), 19, "P2 len moved");
        let s = read_anchor(LANE_SIDECAR);
        let red = s.find("red =").expect("red bullet missing");
        let win = &s[red..(red + 900).min(s.len())];
        assert!(
            !win.contains("buflen 4") && !win.contains("4, buffer primed"),
            "the fabricated buflen survives in the red bullet"
        );
        assert!(
            win.contains("18") && win.contains("kc_len(P2)"),
            "the real buflen 18 / kc_len(P2)-1 is not recorded"
        );
    }

    // === F-W25KC-REV-4 (nn): the sidecar's SECOND PASS
    //        binds the committed paired-comm records and
    //        names no red-at-base pin a member.

    /// Re-derived: the committed
    /// `kernel/logs/w25-keyctl/comm-head-only.txt` (the
    /// impl pairing base `947f07bbf` vs head `5b54774c5`,
    /// re-run on this lane) exists and names no
    /// `r_audit_merge40` member -- on this ambient it is
    /// the empty record, zero head-only names, exactly
    /// consistent with every once-"newly-red" foreign
    /// guard being red-at-both-ends under the advanced
    /// tip; `comm-healed.txt` binds its one base-only
    /// name verbatim; the audit40 pin's `take(16)`
    /// premise is re-derived red-at-base at `947f07bbf`
    /// exactly as the review proved; and the sidecar's
    /// SECOND PASS binds the committed file while never
    /// naming the red-at-base pin a member.
    #[test]
    fn corr_rev4_no_red_at_base_member() {
        let head = read_anchor(COMM_HEAD_ONLY);
        let names: Vec<&str> = head.lines().filter(|l| !l.trim().is_empty()).collect();
        assert!(
            !names.iter().any(|n| n.contains("r_audit_merge40")),
            "a red-at-base audit40 pin sits in the committed member list"
        );
        for n in &names {
            assert!(
                n.contains("::tests::"),
                "malformed member name in comm-head-only.txt: {n}"
            );
        }
        let healed = read_anchor(COMM_HEALED);
        assert_eq!(
            healed.trim(),
            "r_w25_netlink_route::tests::stage_span_reaimed",
            "comm-healed.txt drifted from the committed record"
        );
        // The premise re-derived: the audit40 pin asserts
        // `pub mod r_audit_merge40;` inside the 16-line
        // END tail; at the suite base the decl sat
        // outside it (94 lines before EOF per the
        // review -- re-measured here).
        let pin = read_anchor(AUDIT40);
        assert!(
            pin.contains("lines().rev().take(16)"),
            "audit40 pin no longer asserts the 16-line tail"
        );
        let base_lib = git(&["show", &format!("{PAIR_BASE}:{LIB_RS}")]);
        let total = base_lib.lines().count();
        let decl = base_lib
            .lines()
            .position(|l| l.contains("pub mod r_audit_merge40;"))
            .expect("decl missing at the pairing base");
        assert!(
            total - decl - 1 >= 16,
            "decl inside the tail -- membership premise moved"
        );
        let s = read_anchor(LANE_SIDECAR);
        let sp = s.find("SECOND PASS").expect("SECOND PASS missing");
        let win = &s[sp..];
        assert!(
            win.contains("comm-head-only") && win.contains("head-only"),
            "SECOND PASS does not bind the committed record"
        );
        assert!(
            !win.contains("r_audit_merge40::mods_rows_sortedness_documented"),
            "the red-at-base pin is still named a member"
        );
    }

    // === F-W25KC-REV-5 (nn): the sidecar carries the
    //        family's three committed sections, and
    //        their disclosures are verbatim-true.

    /// Re-derived: the lane sidecar now carries FOREIGN
    /// STAGED FEEDS, GATES, and SECOND PASS; the FOREIGN
    /// section names the w24 hvc0in staged feed (carrier
    /// :9577 verbatim), the all-zero sibling censuses
    /// (:116068-:116070), and the absent `w25pv done:`
    /// on this pre-fusion run -- each verified against
    /// the committed carrier log.
    #[test]
    fn corr_rev5_gate_sections() {
        let s = read_anchor(LANE_SIDECAR);
        for section in ["FOREIGN STAGED FEEDS", "GATES", "SECOND PASS"] {
            assert!(s.contains(section), "sidecar lacks {section}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.lines()
                .nth(9576)
                .expect("carrier :9577 missing")
                .contains("w24 hvc0in staged n=34"),
            "the w24 hvc0in staged feed moved off :9577"
        );
        assert!(
            log.lines()
                .nth(116069)
                .expect("carrier :116070 missing")
                .contains("w25nl done: ini=0"),
            "the all-zero w25nl census moved off :116070"
        );
        assert!(
            !log.contains("w25pv done:"),
            "a w25pv census appeared on this pre-fusion run"
        );
    }

    // === The five defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        five findings.

    /// The five `defect_n_w25kc_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings stand, and the
    /// append-only corrective addendum names the
    /// F-W25KC-REV-* ids and marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25kc_rev1_sidecar_clk_gloss",
            "defect_n_w25kc_rev2_sidecar_read_buflen",
            "defect_n_w25kc_rev3_sidecar_short_buflen",
            "defect_n_w25kc_rev4_disclosed_red_members",
            "defect_n_w25kc_rev5_sidecar_gate_sections",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "### F-W25KC-REV-1",
            "### F-W25KC-REV-2",
            "### F-W25KC-REV-3",
            "### F-W25KC-REV-4",
            "### F-W25KC-REV-5",
        ] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-keyctl)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25KC-REV-1",
            "F-W25KC-REV-2",
            "F-W25KC-REV-3",
            "F-W25KC-REV-4",
            "F-W25KC-REV-5",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins, the
    //        persona, and the evidence untouched; the
    //        review doc append-only; the TRACKER delta
    //        row-confined; the impl sidecar delta is the
    //        two corrected bullets plus the three
    //        appended sections.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, or `tools` bytes; the frozen
    /// review pin file, the impl pin/doc, the persona
    /// sources, the pack script, and the committed
    /// carrier artifacts are byte-identical; the review
    /// doc delta is append-only; the TRACKER delta is
    /// confined to the new `| corr-w25-keyctl |` END row
    /// (the impl row stands verbatim); the impl
    /// sidecar's delta is exactly the stale gloss lines
    /// this lane replaced plus the appended sections;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN, IMPL_PIN, LOG, LOG_CMD, LANE_DOC, INIT_C, UART_H, PACK_SH,
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only the corr END row
        // (plus the blank separator lines the append
        // carries); the impl row stands verbatim.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-keyctl |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The impl sidecar's delta is exactly the stale
        // fragments this lane replaced; no added line
        // carries a stale literal back.
        let dsc = diff_text(&base, LANE_SIDECAR);
        let mut removed = Vec::new();
        for l in dsc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    removed.push(b.trim().to_string());
                }
            } else if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(
                        !b.contains("0 ms")
                            && !b.contains("clock epoch")
                            && !b.contains("buf, 4096")
                            && !b.contains("buflen 4")
                            && !b.contains("4, buffer primed"),
                        "sidecar add keeps a stale literal: {b:?}"
                    );
                }
            }
        }
        let expected: Vec<String> = [
            "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire",
            "time (clk=0 -- guest monotonic clock epoch; recorded,",
            "never asserted).",
            "red = keyctl(KEYCTL_READ=11, k1, buf, 4096) returned",
            "plen=19 with the payload bytes byte-identical to the",
            "add (bok=1); the poisoned short-buffer probe (buflen",
            "4, buffer primed 0xa5) returned srd=19 (the datalen,",
            "kernel's honest short-buffer contract: ret > buflen",
            "-> copy_to_user skipped) with tch=0 -- the probe",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            removed, expected,
            "sidecar delta exceeded the fix sites: {removed:?}"
        );
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            COMM_HEAD_ONLY,
            COMM_HEALED,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-keyctl/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-keyctl |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-keyctl");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-keyctl").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_keyctl;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_keyctl;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_keyctl\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-keyctl |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_ipv6 <
        // r_corr_w25_keyctl < r_corr_w25_landlock.
        let mine = line_idx(&lib, "\"r_corr_w25_keyctl\"");
        let prev = line_idx(&lib, "\"r_corr_w25_ipv6\"");
        let next = line_idx(&lib, "\"r_corr_w25_landlock\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-keyctl-rev |.
        let rev_row = line_idx(&lib, "\"| w25-keyctl-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-keyctl |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25KC-REV-1",
            "F-W25KC-REV-2",
            "F-W25KC-REV-3",
            "F-W25KC-REV-4",
            "F-W25KC-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            COMM_HEAD_ONLY,
            COMM_HEALED,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_keyctl") || l.contains("corr-w25-keyctl"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-keyctl/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-keyctl/**/*.log",
            "!kernel/logs/corr-w25-keyctl/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
