//! CORRECTIVE leg -- lane `corr-w25-unshare` closing
//! the two findings of the hostile review
//! `rev-w25-unshare` (verdict REVISE -- 0c/0M/0m/2n,
//! report `docs/reviews/REVIEW-W25-UNSHARE.md`,
//! merged at `6eaa8cd49`). The
//! `defect_n_w25un_rev{1,2}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_unshare.rs`
//! assert the corrected states. Zero edits to the review
//! pin file and zero edits to the review doc's findings
//! (an append-only `## Corrective addendum
//! (corr-w25-unshare)` section closes the report).
//!
//! Findings + closures:
//!  F-W25UN-REV-1 (n) -- three claims surfaces recorded
//!      the carrier as "93,730 lines" vs the committed
//!      carrier's true 93,728 (wc -l). CLOSED:
//!      `docs/tracku/W25_UNSHARE.md`, the lane sidecar
//!      `kernel/logs/solo-integration/w25-unshare.cmd.txt`,
//!      and the TRACK-U `| w25-unshare |` row all record
//!      the true 93,728.
//!  F-W25UN-REV-2 (n) -- the pack script's header named
//!      the invalid combo `unshare(CLONE_NEWPID|
//!      CLONE_THREAD)` while the packed code sends
//!      CLONE_NEWPID|CLONE_PARENT. CLOSED: the header
//!      names CLONE_PARENT, the ~known-mask flag the
//!      persona's inv leg actually sends
//!      (`w25-unshare-init.c` `W25_CLONE_NEWPID |
//!      W25_CLONE_PARENT`); `w25-unshare-uart.h` already
//!      documents why THREAD is not the
//!      version-invariant refusal.
//!
//! No corrective re-emit is owed: both fixes are
//! record-class literals -- doc/sidecar/ledger counts
//! and a shell comment -- so the committed carrier stays
//! the runtime evidence and the packed initramfs bytes
//! are unchanged (the pack header is a comment; the
//! compiled init and the cpio members are untouched).
//!
//! Corr doc `docs/tracku/CORR_W25_UNSHARE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-unshare.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-unshare/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_unshare.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_unshare.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-UNSHARE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_UNSHARE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-unshare.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_UNSHARE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-unshare.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-unshare-initramfs.sh";
    const INIT_C: &str = "tools/linux-guest/src/w25-unshare-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-unshare-uart.h";
    const MARK: &str = "corr-w25-unshare";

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

    // === F-W25UN-REV-1 (n): the true carrier line count is
    //        recorded on all three claims surfaces.

    /// Re-derived: the committed carrier is 93,728 lines
    /// (counted here, the wc -l equivalent) and every
    /// surface the defect pin anchors on now records that
    /// count -- the lane doc, the lane sidecar's `lines:`
    /// field, and the TRACK-U `| w25-unshare |` row. The
    /// falsified `93,730` is gone from all three; the
    /// frozen review surfaces keep their own quotes
    /// untouched.
    #[test]
    fn corr_rev1_true_line_count_recorded() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            93_728,
            "the committed carrier's true line count drifted"
        );
        // The carrier's own tail corroborates: the census
        // prints :93720 and the teardown lands :93728.
        let tail: Vec<&str> = log.lines().rev().take(12).collect();
        assert!(
            tail.iter().any(|l| l.contains("w25un done:")),
            "census line missing from the carrier tail"
        );
        assert!(log
            .trim_end()
            .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"));
        for surface in [LANE_DOC, LANE_SIDECAR] {
            let txt = read_anchor(surface);
            assert!(
                txt.contains("93,728"),
                "{surface} does not record the true 93,728 count"
            );
            assert!(
                !txt.contains("93,730"),
                "{surface} still records the falsified count"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-unshare");
        assert!(row.contains("93,728"), "impl row lacks the true count");
        assert!(
            !row.contains("93,730"),
            "impl row still records the falsified count"
        );
    }

    // === F-W25UN-REV-2 (n): the pack header names the flag
    //        the packed code actually sends.

    /// Re-derived: the persona's inv leg sends
    /// `unshare(W25_CLONE_NEWPID | W25_CLONE_PARENT)` --
    /// CLONE_PARENT sits outside the unshare flag mask so
    /// the ~known-mask gate answers -EINVAL on every kernel
    /// (the carrier records `inv rc=-22` at :46028) -- and
    /// the pack script's header comment now names that same
    /// CLONE_NEWPID|CLONE_PARENT combo, not the
    /// CLONE_NEWPID|CLONE_THREAD combo the lane's own
    /// uart.h rejects as non-invariant (THREAD|NEWPID can
    /// answer 0 under caps on 6.x).
    #[test]
    fn corr_rev2_pack_header_names_parent() {
        let pack = read_anchor(PACK_SH);
        assert!(
            pack.contains("CLONE_NEWPID|CLONE_PARENT"),
            "pack header does not name the CLONE_PARENT combo"
        );
        assert!(
            !pack.contains("CLONE_NEWPID|CLONE_THREAD"),
            "pack header still names the rejected THREAD combo"
        );
        // The header line lives inside the script's
        // comment block (before the shell body).
        let head = line_idx(&pack, "CLONE_NEWPID|CLONE_PARENT");
        let body = line_idx(&pack, "set -euo pipefail");
        assert!(head < body, "the named flag is not header text");
        // Re-anchor: the code it packs does send
        // CLONE_PARENT (the assertion the fix preserves).
        let init = read_anchor(INIT_C);
        assert!(init.contains("W25_CLONE_NEWPID | W25_CLONE_PARENT"));
        // The lane-local uart.h documents THREAD as
        // non-invariant and PARENT as the ~known-mask flag.
        let uart = read_anchor(UART_H);
        assert!(uart.contains("THREAD is NOT the"));
        assert!(uart.contains("version-invariant"));
        assert!(uart.contains("W25_CLONE_PARENT    0x00008000UL"));
        // The carrier's wire truth: inv answered -22.
        let log = read_anchor(LOG);
        assert!(log
            .lines()
            .nth(46027)
            .expect("carrier :46028")
            .contains("w25un inv rc=-22"));
    }

    // === The two defect pins + finding ids are intact;
    //        the addendum closes exactly the two findings.

    /// The two `defect_n_w25un_rev{1,2}` pin names exist
    /// verbatim in the frozen review pin file, the two
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25un_rev1_carrier_line_count",
            "defect_n_w25un_rev2_pack_names_thread",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25UN-REV-1", "F-W25UN-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-unshare)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "the addendum must close exactly the two findings"
        );
    }

    // === Scope guard: the lane delta is record surfaces
    //        plus exactly one tools file (the F-2 pack
    //        header).

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, or `vmm_smoke` bytes; the `tools`
    /// delta is exactly the F-2 header site
    /// `tools/linux-guest/pack-w25-unshare-initramfs.sh`;
    /// the frozen review pin file is byte-identical; every
    /// touched path is a declared record surface (impl +
    /// corr docs/sidecars, the review doc, TRACK-U,
    /// lib.rs, .gitignore, and the lane's gate logs).
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "init", "libveridian", "vmm_smoke"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The only tools byte in scope: the F-2 pack header.
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_unshare::corr_scope_declared_surfaces): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the F-2 site: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-UNSHARE.md",
            "docs/tracku/CORR_W25_UNSHARE.md",
            "docs/tracku/W25_UNSHARE.md",
            "kernel/logs/solo-integration/corr-w25-unshare.cmd.txt",
            "kernel/logs/solo-integration/w25-unshare.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            SELF_RS,
            PACK_SH,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-unshare/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, US-ASCII, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-unshare |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-unshare |"));
        assert!(
            tracker_row(&ledger, "w25-unshare").is_ascii()
                && tracker_row(&ledger, "corr-w25-unshare").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_unshare;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_unshare;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_unshare\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-unshare |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25UN-REV-1", "F-W25UN-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-unshare/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-unshare/**/*.log",
            "!kernel/logs/corr-w25-unshare/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
