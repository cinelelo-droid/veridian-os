//! CORRECTIVE leg -- lane `corr-w25-copy-file-range` closing
//! the four findings of the hostile review
//! `rev-w25-copy-file-range` (verdict REVISE --
//! 0C/0M/0m/4nn, report
//! `docs/tracku/reviews/w25-copy-file-range.md`; the review
//! merged at `c2af6b0d6` on `wave1/integration` and this
//! lane branched off `origin/wave1/integration` tip
//! `d92f5989c` -- the tip carrying that merge plus the
//! integrator heals, so no fuse was needed). All four
//! findings are record-surface prose drift -- nothing in
//! the measured contract was falsified: the lane doc, the
//! TRACK-U impl row, the impl sidecar, and the impl pin's
//! header comment all assert "the w25 family's FIRST
//! six-argument door" where thirteen committed `*_sc6`
//! persona doors already ride the r10/r8/r9 shape
//! (F-W25CF-REV-1 -- the true claim is first-as-syscall:
//! nr 326 was never called corpus-wide); the ofx record
//! transposes the wire's POST-call pointer values
//! (oi=24/oo=20) into pre-call inputs and invents a clamp
//! ("request 40 returns 16") where the committed call is
//! oi=8/oo=4 len=16, a full copy (F-W25CF-REV-2 -- the
//! lane's real clamp stage is `par`); the par record says
//! "the second explicit window: off 48 len 32 into pmix"
//! where par is a NULL-offset door into pdst, `pmix` is a
//! phantom name (zero committed occurrences), the mount
//! target is `pmnt` not `pmpt`, and the pipe `pf[]` is
//! created inside the `pin` stage, not by `fix`
//! (F-W25CF-REV-3); and the neg record names "off_out
//! beyond the inode ceiling" where the persona feeds a
//! negative off_in (oi=-8, oo=8) into the uint64 wrap
//! check (F-W25CF-REV-4). The frozen `defect_n_w25cf_rev*`
//! pins in `kernel/tests/r01a-host/src/r_rev_w25_copy_file_
//! range.rs` assert the corrected states on the record
//! surfaces; this module re-derives the healed states
//! host-side: the *_sc6 precedent doors are re-read in the
//! thirteen named uart headers plus ext-smp's init.c and
//! the lane's own uart.h credit line, ofx's true inputs
//! are re-read at init.c's call site against the wire's
//! post-call fields, par's NULL-offset clamp shape is
//! re-read at its call site with the pf[] creation point
//! located inside the pin stage, and neg's operand is
//! re-read at `oi = -8`. Zero edits to the review pin
//! file, the frozen carrier pair, the rev sidecar +
//! evidence dirs, and the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-copy-file-range)` section closes the
//! report); the lane touches only record surfaces: doc +
//! TRACK-U row + impl-sidecar prose and the impl pin's
//! `//!` header comment. The init.c comments were already
//! honest -- zero tools bytes.
//!
//! Findings + closures:
//!  F-W25CF-REV-1 (nn) -- "FIRST six-argument door" across
//!      the doc, the TRACK-U row, the sidecar LANE
//!      section, and the impl pin header; falsified by
//!      thirteen prior committed `*_sc6` persona doors
//!      (w25-mmap :71 Oct 4; splice :71, pt :111,
//!      rlimit :139, memfd :78, ipv6 :112 Oct 5;
//!      process-vm :61 `w25pv_sc6`, ppoll :113,
//!      madvise :83, mremap :75, userfaultfd :182,
//!      io-uring :119, netlink-route :165 Oct 6) plus
//!      ext-smp-concurrency's `sc6` driving
//!      mmap(9)+futex(202); the lane's own uart.h:22
//!      credits `w25pv_sc6`. CLOSED: every surface scopes
//!      the first claim to the syscall itself (nr 326
//!      never called corpus-wide) and names the door-shape
//!      precedents (the merged commit body is history,
//!      disclosed).
//!  F-W25CF-REV-2 (nn) -- the ofx record transposed the
//!      post-call pointer values into inputs ("from off_in
//!      24, request 40 returns 16"); the committed call is
//!      `oi = 8; oo = 4; w25cf_cfr(fi, &oi, fo, &oo, 16,
//!      0)` -- a full len-16 copy whose pointers advance
//!      to 24/20. CLOSED: the surfaces record the true
//!      inputs verbatim and name `par` the clamp stage.
//!  F-W25CF-REV-3 (nn) -- "the second explicit window:
//!      off 48 len 32 into pmix" on a NULL-offset door;
//!      `pmix` appears in zero committed surfaces, the
//!      mount target is `pmnt`, and `pipe pf[]` is created
//!      at :540 in the pin stage, not fix. CLOSED: the
//!      surfaces name pmnt + pdst, drop the phantom, and
//!      record par's true NULL-offset shape.
//!  F-W25CF-REV-4 (nn) -- the neg record said "off_out
//!      beyond the inode ceiling"; the persona feeds
//!      `oi = -8` (a negative off_in triggering the uint64
//!      wrap check, its own comment honest) with `oo = 8`.
//!      CLOSED: the surfaces name off_in and the wrap
//!      check.
//!
//! Corr doc `docs/tracku/CORR_W25_COPY_FILE_RANGE.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-copy-
//! file-range.cmd.txt`; gate logs
//! `kernel/logs/corr-w25-copy-file-range/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_copy_file_range.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_copy_file_range.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_copy_file_range.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-copy-file-range.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_COPY_FILE_RANGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-copy-file-range.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-copy-file-range.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-copy-file-range.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_COPY_FILE_RANGE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-copy-file-range-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-copy-file-range-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-copy-file-range-initramfs.sh";
    const DIFF: &str = "kernel/logs/corr-w25-copy-file-range/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-copy-file-range/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-copy-file-range/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-copy-file-range/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-copy-file-range/head-suite.log";
    const MARK: &str = "corr-w25-copy-file-range";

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

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`d92f5989c` -- the tip carrying the review merge
    /// `c2af6b0d6` plus the integrator heals); head = this
    /// lane's last content commit `LANE_HEAD`. The commits
    /// above `LANE_HEAD` touch only this pin file (window
    /// literals + guard refinement), the evidence logs, and
    /// the corr sidecar's gate-tails patch, so the window
    /// still covers every authored byte outside them.
    const LANE_HEAD: &str = "20df17751c7acd5e54a83291d2c46dc43cb02562";
    fn merge_base() -> String {
        "d92f5989c85a1ec12cd2fe073e41176712f1c528".to_string()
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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    // === F-W25CF-REV-1 (nn): every record surface scopes the
    //        first claim to the syscall itself and names the
    //        *_sc6 door-shape precedents.

    /// The door-shape precedent set re-derived: all thirteen
    /// named uart headers carry their committed `*_sc6`
    /// register window, ext-smp-concurrency's own init.c
    /// carries `sc6`, and the lane's uart.h still credits
    /// `w25pv_sc6` -- so nr 326's r10/r8/r9 shape rode the
    /// corpus long before this lane. The healed surfaces
    /// scope the first claim to copy_file_range the SYSCALL
    /// (nr 326 never called corpus-wide) and name the
    /// precedents; none asserts the family-first door.
    #[test]
    fn corr_rev1_first_as_syscall() {
        // Premise: prior six-arg persona doors exist in the
        // tree -- the full thirteen-file precedent census.
        for (file, door) in [
            ("tools/linux-guest/src/w25-mmap-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-splice-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-pt-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-rlimit-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-memfd-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-ipv6-uart.h", "w25v6_sc6(long nr"),
            (
                "tools/linux-guest/src/w25-process-vm-uart.h",
                "w25pv_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-ppoll-uart.h",
                "w25pp_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-madvise-uart.h",
                "w25mad_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-mremap-uart.h",
                "w25mr_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-userfaultfd-uart.h",
                "w25uf_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-io-uring-uart.h",
                "w25_sc6(long nr",
            ),
            (
                "tools/linux-guest/src/w25-netlink-route-uart.h",
                "w25nl_sc6(long nr",
            ),
        ] {
            let h = read_anchor(file);
            assert!(
                h.contains(door),
                "F-1 premise gone: {file} no longer carries {door}"
            );
        }
        // ext-smp-concurrency's own init.c drives sc6 on
        // mmap(9)/futex(202).
        let xsmp = read_anchor("tools/linux-guest/src/ext-smp-concurrency-init.c");
        assert!(
            xsmp.contains("static long sc6(long nr"),
            "F-1 premise gone: ext-smp sc6 moved"
        );
        // The lane's own header credits the precedent.
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("w25pv_sc6"),
            "F-1 premise gone: uart.h no longer names w25pv_sc6"
        );
        // Healed surfaces: the qualified first claim +
        // named precedents; the falsified literal gone.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("FIRST six-argument"),
            "F-W25CF-REV-1 unhealed: doc still claims the family's first six-argument door"
        );
        for needle in [
            "The first claim\nscopes to the syscall itself",
            "*_sc6` persona doors",
            "w25pv_sc6",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25CF-REV-1 unhealed: doc missing the qualified claim {needle:?}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-copy-file-range");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        assert!(
            !row.contains("FIRST six-argument door"),
            "F-W25CF-REV-1 unhealed: TRACK-U row still claims the family's first six-argument door"
        );
        for needle in ["scopes to the SYSCALL", "w25pv_sc6"] {
            assert!(
                row.contains(needle),
                "F-W25CF-REV-1 unhealed: row missing the qualified claim {needle:?}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("FIRST six-argument door"),
            "F-W25CF-REV-1 unhealed: sidecar still claims the family's first six-argument door"
        );
        for needle in ["*_sc6", "w25pv_sc6", "scopes to the syscall"] {
            assert!(
                sidecar.contains(needle),
                "F-W25CF-REV-1 unhealed: sidecar missing the qualified claim {needle:?}"
            );
        }
        // The impl pin's header comment names the shape
        // precedent too.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("six-argument register shape rode no"),
            "F-W25CF-REV-1 unhealed: impl pin header still claims the shape rode no door"
        );
        for needle in ["first claim scopes to the syscall", "w25pv_sc6"] {
            assert!(
                pin.contains(needle),
                "F-W25CF-REV-1 unhealed: impl pin header missing the qualified claim {needle:?}"
            );
        }
    }

    // === F-W25CF-REV-2 (nn): the ofx record carries the true
    //        call inputs and names par the clamp stage.

    /// The committed call re-read: `oi = 8; oo = 4;
    /// w25cf_cfr(fi, &oi, fo, &oo, 16, 0)` -- a full len-16
    /// copy; the wire's `ofx rc=16 ... oi=24 oo=20` fields
    /// are the POST-call pointer values the kernel advanced
    /// (8+16=24 / 4+16=20), not the inputs and not a clamp
    /// (8+16=24 < the 64-byte EOF). The healed surfaces
    /// record oi=8/oo=4 len-16 rc=16 verbatim and name `par`
    /// the lane's clamp stage.
    #[test]
    fn corr_rev2_ofx_true_inputs() {
        // Premise: the persona feeds oi=8/oo=4 len=16.
        let init = read_anchor(INIT_C);
        for needle in ["oi = 8;", "oo = 4;", "w25cf_cfr(fi, &oi, fo, &oo, 16, 0)"] {
            assert!(
                init.contains(needle),
                "F-2 premise gone: persona ofx call changed ({needle})"
            );
        }
        // Premise: the wire's post-call pointer fields
        // reproduce on the committed carrier.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25cf ofx rc=16 pa=64 pb=64 oi=24 oo=20 eq=1"),
            "F-2 premise gone: carrier ofx fields moved"
        );
        // Healed: the doc records the true inputs, drops the
        // invented clamp, and names par the clamp stage.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "oi=8/oo=4 with len 16",
            "`par` is the NULL-offset EOF clamp",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25CF-REV-2 unhealed: doc missing the true record {needle:?}"
            );
        }
        for bad in ["request 40 returns 16", "oi=24/oo=20: rc=16"] {
            assert!(
                !doc.contains(bad),
                "F-W25CF-REV-2 unhealed: doc still records the transposed inputs {bad:?}"
            );
        }
        // The sidecar + row record the true inputs too.
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["oi=8/oo=4 len-16 rc=16", "post-call pointer values"] {
            assert!(
                sidecar.contains(needle),
                "F-W25CF-REV-2 unhealed: sidecar missing the true record {needle:?}"
            );
        }
        assert!(
            !sidecar.contains("oi=24/oo=20 rc=16"),
            "F-W25CF-REV-2 unhealed: sidecar still records post-call pointers as inputs"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-copy-file-range");
        assert!(
            row.contains("ofx oi=8/oo=4 len-16 rc=16"),
            "F-W25CF-REV-2 unhealed: row does not record the true ofx inputs"
        );
    }

    // === F-W25CF-REV-3 (nn): par is the NULL-offset clamp
    //        into pdst, the mount target is pmnt, and the
    //        pipe pf[] is created inside the pin stage.

    /// The persona's real names + the par door's real shape
    /// re-derived: `pmnt`/`pdst` exist in init.c, `pmix` +
    /// `pmpt` in zero committed surfaces; par is
    /// `w25cf_lseek(fi, 48, SEEK_SET)` +
    /// `w25cf_cfr(fi, 0, fo, 0, 4096, 0)` (a NULL-offset
    /// door -- the NULL offsets ride the fds' positions);
    /// `w25_pipe(pf)` sits inside the pin/pou stage block
    /// strictly after the fix stage's abort site. The healed
    /// surfaces name pmnt + pdst, drop the phantom pmix and
    /// the mislabelled len-32 explicit window, and credit
    /// the pipe's creation to pin.
    #[test]
    fn corr_rev3_par_null_offset_pmnt() {
        // Premise: the persona carries pmnt/pdst, never
        // pmix/pmpt, and par is the NULL-offset len-4096
        // clamp.
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "pmix"), 0, "F-3 premise gone: pmix exists");
        assert_eq!(count(&init, "pmpt"), 0, "F-3 premise gone: pmpt exists");
        for needle in [
            "static const char pmnt[]",
            "static const char pdst[]",
            "w25cf_lseek(fi, 48, W25CF_SEEK_SET)",
            "w25cf_cfr(fi, 0, fo, 0, 4096, 0)",
        ] {
            assert!(
                init.contains(needle),
                "F-3 premise gone: persona par shape changed ({needle})"
            );
        }
        // Premise: the pipe pf[] is created inside the pin
        // stage -- strictly after the fix stage's abort site
        // and inside the pin/pou block.
        assert_eq!(count(&init, "w25_pipe(pf)"), 1, "pf[] creation moved");
        let fix_fail = line_idx(&init, "fail(&ln, \"fix\")");
        let pin_comment = line_idx(&init, "pin/pou -- a pipe end");
        let pipe_site = line_idx(&init, "w25_pipe(pf)");
        let pin_fail = line_idx(&init, "fail(&ln, \"pin\")");
        assert!(
            fix_fail < pin_comment && pin_comment < pipe_site && pipe_site < pin_fail,
            "F-3 premise gone: w25_pipe(pf) no longer sits inside the pin stage"
        );
        // Healed: the doc names pmnt/pdst, drops the phantom
        // and the fabricated len-32 window.
        let doc = read_anchor(LANE_DOC);
        for bad in ["pmix", "pmpt", "len 32"] {
            assert!(
                !doc.contains(bad),
                "F-W25CF-REV-3 unhealed: doc still carries {bad:?}"
            );
        }
        for needle in [
            "`pmnt` (the tmpfs mount target)",
            "inside the `pin` stage",
            "the NULL-offset EOF clamp",
            "fo, NULL, 4096, 0) into `pdst`",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25CF-REV-3 unhealed: doc missing {needle:?}"
            );
        }
        // The sidecar + row carry the healed names too.
        let sidecar = read_anchor(LANE_SIDECAR);
        for bad in ["pmix", "pmpt"] {
            assert!(
                !sidecar.contains(bad),
                "F-W25CF-REV-3 unhealed: sidecar still carries {bad:?}"
            );
        }
        for needle in ["pmnt", "NULL-offset lseek-48 + cfr len-4096", "pin stage"] {
            assert!(
                sidecar.contains(needle),
                "F-W25CF-REV-3 unhealed: sidecar missing {needle:?}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-copy-file-range");
        for bad in ["pmix", "pmpt", "len-32"] {
            assert!(
                !row.contains(bad),
                "F-W25CF-REV-3 unhealed: row still carries {bad:?}"
            );
        }
        for needle in [
            "pmnt",
            "NULL-offset lseek-48 + cfr len-4096",
            "inside `pin`",
        ] {
            assert!(
                row.contains(needle),
                "F-W25CF-REV-3 unhealed: row missing {needle:?}"
            );
        }
    }

    // === F-W25CF-REV-4 (nn): the neg record names the real
    //        operand -- a negative off_in into the uint64
    //        wrap check.

    /// The committed operand re-read: `oi = -8; oo = 8;
    /// w25cf_cfr(fi, &oi, fo, &oo, 8, 0)` -- a negative
    /// OFF_IN feeding the uint64 wrap check
    /// (pos_in + count < pos_in in unsigned domain, firing
    /// before rw_verify_area's own signed check), verbatim
    /// -EOVERFLOW. The healed surfaces name off_in + the
    /// wrap check; none names off_out.
    #[test]
    fn corr_rev4_neg_off_in_wrap() {
        // Premise: the persona feeds off_in=-8.
        let init = read_anchor(INIT_C);
        for needle in ["oi = -8;", "a negative off_in"] {
            assert!(
                init.contains(needle),
                "F-4 premise gone: persona neg input changed ({needle})"
            );
        }
        // Premise: the wire's neg verdict is verbatim -75.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25cf neg rc=-75 ok=1"),
            "F-4 premise gone: carrier neg moved"
        );
        // Healed: the surfaces name off_in=-8 + the uint64
        // wrap check; the off_out label is gone.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("off_out"),
            "F-W25CF-REV-4 unhealed: doc still names off_out for neg"
        );
        for needle in [
            "negative\n  off_in=-8, the uint64 wrap check",
            "a negative off_in is\n-EOVERFLOW",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25CF-REV-4 unhealed: doc missing {needle:?}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("off_out"),
            "F-W25CF-REV-4 unhealed: sidecar still names off_out for neg"
        );
        for needle in ["off_in=-8", "uint64 wrap"] {
            assert!(
                sidecar.contains(needle),
                "F-W25CF-REV-4 unhealed: sidecar missing {needle:?}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-copy-file-range");
        assert!(
            !row.contains("off_out"),
            "F-W25CF-REV-4 unhealed: row still names off_out for neg"
        );
        assert!(
            row.contains("negative off_in -EOVERFLOW (the uint64 wrap check)"),
            "F-W25CF-REV-4 unhealed: row does not name the negative off_in"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all four.

    /// Every `defect_n_w25cf_rev*` pin exists verbatim in the
    /// frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review doc
    /// (append-only delta), and the addendum marks all four
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25cf_rev1_first_six_arg_door",
            "defect_n_w25cf_rev2_ofx_inputs_transposed",
            "defect_n_w25cf_rev3_par_fixture_phantoms",
            "defect_n_w25cf_rev4_neg_operand_mislabeled",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25CF-REV-1",
            "F-W25CF-REV-2",
            "F-W25CF-REV-3",
            "F-W25CF-REV-4",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review doc delta is append-only -- the findings
        // stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-copy-file-range)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25CF-REV-1",
            "F-W25CF-REV-2",
            "F-W25CF-REV-3",
            "F-W25CF-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            4,
            "the addendum must close all four findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25CF-REV-1",
            "F-W25CF-REV-2",
            "F-W25CF-REV-3",
            "F-W25CF-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init, tools bytes;
    //        the impl-pin delta confined to `//!` header
    //        comment lines; the frozen pins + carrier + rev
    //        evidence untouched; the review doc append-only;
    //        the doc/impl-sidecar removed lines confined to
    //        the falsified literals; the TRACKER delta the
    //        corrected impl row + the new END row only;
    //        lib.rs + .gitignore add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, `init`, or `tools` bytes (the init.c comments
    /// were already honest -- nothing to heal there); the
    /// impl pin's changed lines are all `//!` header comment
    /// text; the frozen review pin, carrier pair, rev
    /// sidecar, and both `kernel/logs/{w25,rev-w25}-copy-
    /// file-range/` dirs are byte-identical; the review doc
    /// delta is append-only; the doc/impl-sidecar removed
    /// lines each sit inside the fix sites and the joined
    /// removed text carries the falsified literals; the
    /// TRACKER delta is the corrected `| w25-copy-file-range
    /// |` impl row plus the new `| corr-w25-copy-file-range
    /// |` END row only; the lib.rs + .gitignore deltas are
    /// add-only; everything else sits on declared record
    /// surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "init",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The impl-pin delta is confined to `//!` header
        // comment lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with("//!"),
                "impl pin delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-copy-file-range",
            "kernel/logs/rev-w25-copy-file-range",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The lane doc's delta is confined to the falsified
        // fix-site lines: bounded removed set whose joined
        // text carries the falsified classes (the
        // family-first six-arg claim, the phantom fixture
        // names + fabricated len-32 window, the off_out
        // label, the invented ofx clamp).
        let doc_diff = diff_text(&base, LANE_DOC);
        let mut removed: Vec<&str> = Vec::new();
        for l in doc_diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                removed.push(&l[1..]);
            }
        }
        assert!(
            removed.len() <= 32,
            "doc delta removed {} lines -- beyond the fix sites",
            removed.len()
        );
        let joined = removed.join("\n");
        for needle in [
            "FIRST six-argument",
            "pmix",
            "pmpt",
            "len 32",
            "off_out beyond",
            "request 40 returns 16",
        ] {
            assert!(
                joined.contains(needle),
                "doc delta does not remove the falsified {needle}"
            );
        }
        // The impl sidecar's delta is likewise confined to
        // the fix sites whose joined removed text carries the
        // falsified literals.
        let sc_diff = diff_text(&base, LANE_SIDECAR);
        let mut sc_removed: Vec<&str> = Vec::new();
        for l in sc_diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                sc_removed.push(&l[1..]);
            }
        }
        assert!(
            sc_removed.len() <= 48,
            "sidecar delta removed {} lines -- beyond the fix sites",
            sc_removed.len()
        );
        let sc_joined = sc_removed.join("\n");
        for needle in ["FIRST six-argument", "pmix", "pmpt", "off_out"] {
            assert!(
                sc_joined.contains(needle),
                "sidecar delta does not remove the falsified {needle}"
            );
        }
        // The TRACKER delta is confined to the corrected impl
        // row + this lane's new END row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-copy-file-range |")
                    || body.starts_with("| corr-w25-copy-file-range |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore + lib.rs add-only.
        for path in [GITIGNORE, LIB_RS] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+') {
                Some(b) if !l.starts_with("+++") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            let t = body.trim_start();
            assert!(
                t.contains("corr_w25_copy_file_range")
                    || t.contains("corr-w25-copy-file-range")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod "),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-copy-file-range/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-copy-file-range |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-copy-file-range");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-copy-file-range").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_copy_file_range;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_copy_file_range;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_copy_file_range\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-copy-file-range |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: r_corr_w25_chroot_pivot <
        // r_corr_w25_copy_file_range < r_corr_w25_dns_resolve.
        let mine = line_idx(&lib, "\"r_corr_w25_copy_file_range\"");
        let prev = line_idx(&lib, "\"r_corr_w25_chroot_pivot\"");
        let next = line_idx(&lib, "\"r_corr_w25_dns_resolve\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-copy-file-range-rev |.
        let rev_row = line_idx(&lib, "\"| w25-copy-file-range-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-copy-file-range |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25CF-REV-1",
            "F-W25CF-REV-2",
            "F-W25CF-REV-3",
            "F-W25CF-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            UART_H,
            PACK_SH,
            INIT_C,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB carry pre-existing non-ASCII bytes --
        // line-level ASCII on the lines this lane added.
        let base = merge_base();
        for path in [LIB_RS, TRACKER] {
            for l in diff_text(&base, path).lines() {
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") {
                        assert!(b.is_ascii(), "non-ASCII added line in {path}");
                    }
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-copy-file-range/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-copy-file-range/**/*.log",
            "!kernel/logs/corr-w25-copy-file-range/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
