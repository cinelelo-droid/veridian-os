//! CORRECTIVE leg -- lane `corr-w25-netlink-route` closing
//! the four findings of the hostile review
//! `rev-w25-netlink-route` (verdict REVISE -- 0C/0M/0m/4nn,
//! report `docs/tracku/reviews/w25-netlink-route.md`; this
//! lane branched off `origin/wave1/integration` tip
//! `a989845f0` -- the review's own merge commit). The
//! `defect_n_w25nl_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-netlink-route)` section closes the report).
//!
//! Findings + closures:
//!  F-W25NL-REV-1 (nn) -- the lane sidecar
//!      `kernel/logs/solo-integration/w25-netlink-route.cmd.txt`
//!      glossed `ctl=3` as "sockets opened (one per ioctls
//!      batch)" and `fd=4` as "after the three ioctls
//!      sockets closed". The persona opens ONE control
//!      socket -- `ctl = w25nl_socket(AF_INET, SOCK_DGRAM,
//!      0)` at `w25-netlink-route-init.c` :609 returning
//!      fd 3 -- every ioctl in the stage rides it (lo
//!      addr/mask/flags + eth0 index/addr/mask/flags/
//!      hwaddr), plus the `SIOCADDRT` in the drt leg at
//!      :724; it stays open through the whole netlink
//!      chain and closes dead last at :1057 (after nlfd
//!      :1054, nl2 :1055, nl3 :1056). `fd=4` is what the
//!      netlink socket got BECAUSE fd 3 was still open.
//!      CLOSED: the net bullet names ctl=3 the single
//!      control socket's fd value (one socket, all ioctls
//!      + SIOCADDRT, closed last); the skt bullet records
//!      fd=4 as BECAUSE the ctl socket was still open.
//!  F-W25NL-REV-2 (nn) -- the same sidecar recorded
//!      "initramfs.cpio (newc, 16,384 bytes)"; the
//!      byte-exact-reproducing artifact whose sha256 it
//!      records (`224120bc..`) is 16,896 bytes -- 33 newc
//!      blocks, off by exactly one 512-byte block. CLOSED:
//!      the cpio line records 16,896.
//!  F-W25NL-REV-3 (nn) -- the TRACK-U `| w25-netlink-route |`
//!      row described the host pin as "9 tests";
//!      `r_w25_netlink_route.rs` carries exactly eight
//!      `#[test]`s. CLOSED: the row records 8 tests --
//!      surgical, the rest of the row verbatim.
//!  F-W25NL-REV-4 (nn) -- the lane's PR body disclosed "33
//!      newly-red"; the committed record
//!      `kernel/logs/w25-netlink-route/comm-head-only.txt`
//!      carries 34 names (every one a foreign scope/census
//!      guard pin plus the superseded
//!      `r_w25_getrandom::stage_span_reaimed` literal --
//!      the class, zero-own-module, and zero-healed claims
//!      all true). CLOSED: the sidecar's SECOND PASS
//!      section now binds the committed comm file to its
//!      true 34-name count on the durable committed
//!      surface.
//!
//! All four fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective carrier
//! re-run or persona re-pack is owed.
//!
//! Corr doc `docs/tracku/CORR_W25_NETLINK_ROUTE.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-netlink-route.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-netlink-route/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_netlink_route.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_netlink_route.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-netlink-route.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_NETLINK_ROUTE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-netlink-route.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-netlink-route.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_NETLINK_ROUTE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-netlink-route-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-netlink-route-initramfs.sh";
    const COMM: &str = "kernel/logs/w25-netlink-route/comm-head-only.txt";
    const DIFF: &str = "kernel/logs/corr-w25-netlink-route/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-netlink-route/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-netlink-route/head-failed.txt";
    const MARK: &str = "corr-w25-netlink-route";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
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
    /// (w25-keyctl merge `5b54774c5`); head = this lane's own
    /// branch tip `169da95cd` as merged at `f72d88162`.
    const LANE_HEAD: &str = "169da95cd96da3f82c6941efc30647fd3a64a79a";

    fn merge_base() -> String {
        "5b54774c5a74b85d381d2127190244154bcfc077".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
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

    // === F-W25NL-REV-1 (nn): the persona's ctl fd is ONE
    //        control socket -- every ioctl + SIOCADDRT
    //        ride it and it closes last; the sidecar's
    //        corrected gloss records exactly that.

    /// Re-derived from `w25-netlink-route-init.c`: exactly
    /// five `w25nl_socket` call sites exist in the persona
    /// (the `ctl` AF_INET control socket at :609, the three
    /// NETLINK_ROUTE sockets, and the bogus-protocol
    /// probe); every `w25_ioctl` in the netinit stage plus
    /// the `SIOCADDRT` at :724 rides `(int)ctl` (eleven
    /// ioctl sites, zero on any other fd); the netlink
    /// sockets come AFTER it (so `nlfd`=4 BECAUSE `ctl`=3
    /// was open); and the close order is nlfd then nl2
    /// then nl3 then `ctl` dead last at :1057. The
    /// carrier carries `w25nl net ctl=3` and `w25nl skt
    /// fd=4` as singletons. The sidecar's corrected
    /// bullets name the single control socket; the
    /// fabricated three-socket count and the fabricated
    /// close are gone from the whole sidecar.
    #[test]
    fn corr_rev1_ctl_one_control_socket() {
        let c = read_anchor(INIT_C);
        // Five socket() sites total: ctl + three netlink +
        // the bogus-protocol probe -- not a per-ioctl
        // batch.
        assert_eq!(
            hits(&c, "= w25nl_socket("),
            5,
            "the persona's socket count moved"
        );
        for needle in [
            "ctl = w25nl_socket(W25NL_AF_INET, W25NL_SOCK_DGRAM, 0)",
            "gw_rc = w25_ioctl((int)ctl, W25NL_SIOCADDRT, &rte)",
        ] {
            assert!(c.contains(needle), "persona .c moved: {needle}");
        }
        // Every ioctl rides ctl: eleven `(int)ctl` ioctl
        // sites and the socket ioctls never touch nlfd.
        assert_eq!(
            hits(&c, "w25_ioctl((int)ctl,"),
            11,
            "an ioctl moved off the ctl fd"
        );
        // ctl opens at :609 before any netlink socket; the
        // first netlink fd is therefore 4.
        let ctl_open = line_idx(&c, "ctl = w25nl_socket(");
        let nlfd_open = line_idx(&c, "nlfd = w25nl_socket(");
        assert!(
            ctl_open < nlfd_open,
            "the netlink socket precedes the control socket"
        );
        // Close order: nlfd < nl2 < nl3 < ctl (dead last).
        let nlfd_close = line_idx(&c, "rc = w25_close((int)nlfd);");
        let nl2_close = line_idx(&c, "w25_close((int)nl2);");
        let nl3_close = line_idx(&c, "w25_close((int)nl3);");
        let ctl_close = line_idx(&c, "w25_close((int)ctl);");
        assert!(
            nlfd_close < nl2_close && nl2_close < nl3_close && nl3_close < ctl_close,
            "close order moved"
        );
        assert_eq!(ctl_close, 1057, "ctl close moved off :1057");
        // The wire marks stand: ctl=3 then skt fd=4.
        let log = read_anchor(LOG);
        assert_eq!(hits(&log, "w25nl net ctl=3"), 1, "net mark not a singleton");
        assert_eq!(hits(&log, "w25nl skt fd=4"), 1, "skt mark not a singleton");
        // The sidecar's healed bullets: the single control
        // socket is named inside the net bullet; no
        // fabricated count or close survives anywhere.
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("ctl=3 sockets opened") && !s.contains("one per ioctls batch"),
            "the fabricated socket-count gloss survives"
        );
        assert!(
            !s.contains("three ioctls sockets closed"),
            "the fabricated close gloss survives"
        );
        let ni = s.find("net =").expect("net bullet missing");
        let win = &s[ni..(ni + 900).min(s.len())];
        assert!(
            win.contains("control socket") || win.contains("one socket"),
            "the net bullet does not name the single control socket"
        );
        let si = s.find("skt =").expect("skt bullet missing");
        let swin = &s[si..(si + 400).min(s.len())];
        assert!(
            swin.contains("BECAUSE") && swin.contains("still open"),
            "the skt bullet does not record fd=4 as ctl-still-open"
        );
    }

    // === F-W25NL-REV-2 (nn): the sidecar's cpio line
    //        records the sha-exact artifact's true
    //        16,896 bytes.

    /// Re-derived by re-running the committed pack script:
    /// the emitted `initramfs.cpio` is 16,896 bytes whose
    /// sha256 is the recorded `224120bc..` byte-exact, and
    /// the init member inside is 15,928 bytes sha256
    /// `dc8fae1b..` -- the recorded sha was right, the
    /// recorded size was not. The sidecar's cpio line now
    /// records 16,896; no 16,384/16384 literal survives
    /// near the record.
    #[test]
    fn corr_rev2_cpio_size_true() {
        let out_dir = std::env::temp_dir().join("corr-w25nl-cpio");
        std::fs::create_dir_all(&out_dir).expect("scratch dir");
        let cpio = out_dir.join("initramfs.cpio");
        let out = Command::new("bash")
            .arg(anchor_path(PACK))
            .arg(&cpio)
            .current_dir(repo_root())
            .output()
            .expect("pack runs");
        assert!(
            out.status.success(),
            "pack failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let len = std::fs::metadata(&cpio).expect("cpio missing").len();
        assert_eq!(len, 16_896, "the cpio is not 16,896 bytes");
        let sha = Command::new("sha256sum")
            .arg(&cpio)
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&sha.stdout).to_string();
        assert!(
            sha.starts_with("224120bc6a9ff0933e433dccd03c7b8601993d6f2c70899bcda960bb1508b44b"),
            "cpio sha moved: {sha}"
        );
        // The sidecar's cpio record: 16,896 present near
        // the artifact name; the stale size gone near it
        // and from the whole file.
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("16,384") && !s.contains("16384"),
            "the stale cpio size survives"
        );
        let ci = s.find("initramfs.cpio").expect("cpio record missing");
        let cwin = &s[ci..(ci + 400).min(s.len())];
        assert!(
            cwin.contains("16,896") || cwin.contains("16896"),
            "the true cpio size not recorded"
        );
        for needle in [
            "dc8fae1ba4f9d0271b42965be316bea2bec731b342d4652abff10247e1e0fa41",
            "224120bc6a9ff0933e433dccd03c7b8601993d6f2c70899bcda960bb1508b44b",
        ] {
            assert!(s.contains(needle), "recorded sha moved: {needle}");
        }
    }

    // === F-W25NL-REV-3 (nn): the TRACK-U impl row records
    //        the pin file's real 8 tests.

    /// Re-derived: `r_w25_netlink_route.rs` carries exactly
    /// eight `#[test]` attributes; the TRACK-U
    /// `| w25-netlink-route |` row now says "8 tests" and
    /// no longer says "9 tests".
    #[test]
    fn corr_rev3_tracku_row_eight_tests() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "the impl pin's test count moved"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-netlink-route");
        assert!(!row.is_empty(), "the impl row is missing");
        assert!(
            row.contains("8 tests"),
            "the impl row does not record 8 tests"
        );
        assert!(!row.contains("9 tests"), "the stale 9-tests count survives");
    }

    // === F-W25NL-REV-4 (nn): the durable record binds the
    //        committed comm-head-only.txt to its true
    //        34-name count.

    /// Re-derived: the committed
    /// `kernel/logs/w25-netlink-route/comm-head-only.txt`
    /// carries 34 lines (every name a foreign scope/census
    /// guard or the superseded `stage_span_reaimed`
    /// literal -- the file is recounted here), the paired
    /// `comm-healed.txt` is empty, and the sidecar's
    /// SECOND PASS section now names the file and its
    /// true 34 count (the PR-body miscount is corrected
    /// on the committed surface).
    #[test]
    fn corr_rev4_comm_count_true() {
        let comm = read_anchor(COMM);
        let n = comm.lines().filter(|l| !l.trim().is_empty()).count();
        assert_eq!(n, 34, "comm-head-only.txt count moved");
        let healed = read_anchor("kernel/logs/w25-netlink-route/comm-healed.txt");
        assert_eq!(
            healed.lines().filter(|l| !l.trim().is_empty()).count(),
            0,
            "healed list not empty"
        );
        let s = read_anchor(LANE_SIDECAR);
        let sp = s.find("SECOND PASS").expect("SECOND PASS section missing");
        let win = &s[sp..];
        let i = win
            .find("comm-head-only")
            .expect("comm file not bound in SECOND PASS");
        let w = &win[i..(i + 400).min(win.len())];
        assert!(w.contains("34"), "the true 34-name count not recorded");
    }

    // === The four defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        four findings.

    /// The four `defect_n_w25nl_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings stand, and the
    /// append-only corrective addendum names the
    /// F-W25NL-REV-* ids and marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25nl_rev1_sidecar_socket_gloss",
            "defect_n_w25nl_rev2_cpio_size",
            "defect_n_w25nl_rev3_tracku_test_count",
            "defect_n_w25nl_rev4_disclosed_red_count",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "### F-W25NL-REV-1",
            "### F-W25NL-REV-2",
            "### F-W25NL-REV-3",
            "### F-W25NL-REV-4",
        ] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-netlink-route)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25NL-REV-1",
            "F-W25NL-REV-2",
            "F-W25NL-REV-3",
            "F-W25NL-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins, the
    //        persona, and the evidence untouched; the
    //        review doc append-only; the TRACKER delta
    //        row-confined; the impl sidecar delta is the
    //        three fix sites alone.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, or `tools` bytes; the frozen
    /// review pin file, the impl pin/doc, the persona
    /// sources, the carrier log, and the whole
    /// `kernel/logs/w25-netlink-route/` evidence dir are
    /// byte-identical; the review doc delta is
    /// append-only; the TRACKER delta is confined to the
    /// impl row's count fix and the new
    /// `| corr-w25-netlink-route |` END row; the impl
    /// sidecar's delta is exactly the stale gloss/size/
    /// count lines this lane replaced; everything else
    /// sits on declared record surfaces.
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
            REV_PIN,
            IMPL_PIN,
            LOG,
            LANE_DOC,
            INIT_C,
            PACK,
            "kernel/logs/w25-netlink-route",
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
        // The TRACKER delta touches only the impl row (the
        // count fix), the new corr END row, and the blank
        // separator lines the END-append carries between
        // rows.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-netlink-route |")
                    || body.starts_with("| corr-w25-netlink-route |"),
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
                        !b.contains("sockets opened")
                            && !b.contains("sockets closed")
                            && !b.contains("16,384")
                            && !b.contains("16384")
                            && !b.contains("Recorded in the PR body"),
                        "sidecar add keeps a stale literal: {b:?}"
                    );
                }
            }
        }
        let expected: Vec<String> = [
            "net = the ioctl netinit chain ran: ctl=3 sockets opened",
            "(one per ioctls batch), eth0's ifindex read back as",
            "returned a real fd (fd=4 after the three ioctls",
            "sockets closed).",
            "initramfs.cpio (newc, 16,384 bytes): sha256",
            "a regression to stop on. Recorded in the PR body.",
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
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-netlink-route/"),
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
            last_row.starts_with("| corr-w25-netlink-route |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-netlink-route");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-netlink-route").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_netlink_route;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_netlink_route;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_netlink_route\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-netlink-route |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_mount_fs <
        // r_corr_w25_netlink_route < r_corr_w25_posix_mq.
        let mine = line_idx(&lib, "\"r_corr_w25_netlink_route\"");
        let prev = line_idx(&lib, "\"r_corr_w25_mount_fs\"");
        let next = line_idx(&lib, "\"r_corr_w25_posix_mq\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-netlink-route-rev |.
        let rev_row = line_idx(&lib, "\"| w25-netlink-route-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-netlink-route |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25NL-REV-1",
            "F-W25NL-REV-2",
            "F-W25NL-REV-3",
            "F-W25NL-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_netlink_route") || l.contains("corr-w25-netlink-route")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-netlink-route/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-netlink-route/**/*.log",
            "!kernel/logs/corr-w25-netlink-route/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
