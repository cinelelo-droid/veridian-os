//! r_corr_w25_pidfd -- CORRECTIVE lane for the pidfd review
//! wave. Host-side pin closing the findings of
//! `docs/tracku/reviews/w25-pidfd.md` (VERDICT REVISE --
//! 0C/1M/0m/2n; doc-only review, no rev pin module; merged
//! at `db1d7d6e5` onto `wave1/integration`, ahead of the
//! `a4483279b` tip this lane branched off). The three
//! findings:
//!
//! - **M-1** (integrator-owned): the union heal's
//!   `w25-timerfd+w25-pidfd` re-measure clause in
//!   `init/src/loader.rs` is falsified -- it records "154
//!   PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand
//!   171" where the true re-measure on that tip (FEATURED
//!   union ELF sha256 `d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e`)
//!   is LOAD1 0x400000/0x7a000 = 122p, LOAD2
//!   0x47a000/0xe4e0 = 15p, LOAD3 0x489000/0xa9c8 = 11p =
//!   148 PT_LOAD, demand 165, required limit 4053.
//!   Direction SAFE: the armed era band 3888..4059 still
//!   covers 4053 with +6 phantom headroom; no staging
//!   denial. The heal is a SUPERSEDED append INSIDE the
//!   same clause -- the falsified literals stay verbatim
//!   because `r_audit_merge39::stage_span_chain_verified`
//!   pins them in the `[union_heal..fm1)` span.
//! - **nn-1** (tracker record): TRACK-U `| w25-pidfd |`
//!   recorded the `ver1idian` byte-mangle at `:44346`; the
//!   committed carrier wire has it at `:44349`. Healed
//!   integrator-side at `51524dbfd` (the audit m-AM39-2
//!   heal); this lane verifies and pins the healed row.
//! - **nn-2** (integrator-owned): the lib.rs loader-arm
//!   cell 5_260 provenance chain skipped the wave -- no
//!   `Re-aim (w25-pidfd ...)` holds clause. Healed
//!   integrator-side by the union-heals clause; this lane
//!   appends the prescribed corr clause to the chain.
//! - plus the disclosed re-aim:
//!   `r_w25_pidfd::tests::stage_span_reaimed`'s needle was
//!   superseded (4052 -> 4059 era heal -> 4096 at the
//!   radix-12 repartition `b1b2f4102`); re-anchored to
//!   `limit: 4096` with a heal comment.
//!
//! Zero production bytes beyond the loader clause comment
//! graft and the impl-pin needle re-aim; the review doc's
//! findings are append-only closed by `## Corrective
//! addendum (corr-w25-pidfd)`.
//!
//! Corr doc `docs/tracku/CORR_W25_PIDFD.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-pidfd.cmd.txt`;
//! evidence `kernel/logs/corr-w25-pidfd/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-pidfd.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PIDFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-pidfd.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_pidfd.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-pidfd.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log";
    const EVID_DIR: &str = "kernel/logs/corr-w25-pidfd";
    const EVID_PREFIX: &str = "kernel/logs/corr-w25-pidfd/";
    const MARK: &str = "corr-w25-pidfd";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`a4483279b` -- the
    /// corr-w25-mempolicy-home merge). Frozen -- not the
    /// live merge-base -- so later union grafts cannot
    /// re-enter the lane's own window.
    const BASE_SHA: &str = "a4483279b2892f745af7f35b7510f95d9d3ac5d9";
    /// The lane's head at delivery: the commit that lands
    /// the heals + record surfaces + this pin. Frozen by the
    /// "freeze LANE_HEAD" commit.
    const LANE_HEAD: &str = "e11b33b2e1816a802ae8b4e4e23afbf3e33f2849";
    /// Live merge-base cross-check: equals BASE_SHA at
    /// dispatch; drifts only if the integration tip the
    /// branch forked from is rewritten.
    /// heal (integrator, merge-base-drift): a4483279b ->
    /// b1cec22c6 -- the w25-ambient-inventory merge landed
    /// while this lane was in flight; the live merge-base
    /// legitimately advanced. BASE_SHA keeps the true fork.
    /// healed by w25-heal-ambient20 (verbatim-admit-drift):
    /// b1cec22c6 -> 0e07b96d4 -- the corr-wave-25 merge wave
    /// advanced the live base past the last re-anchor; the
    /// frozen lane window `BASE_SHA..LANE_HEAD` is unchanged.
    /// healed by corr-w25-heal-ambient20-rev (F-HA20-1): the
    /// live-resolving assert on this record was self-expiring
    /// -- the scope guard now asserts the frozen endpoints'
    /// own merge-base (a4483279b == BASE_SHA). Retained as
    /// provenance only: no live-resolving assert consumes it.
    /// Kept verbatim for r_rev_w25_heal_ambient20's pinned
    /// heal-fork sha record.
    #[allow(dead_code)]
    const MERGE_BASE: &str = "0e07b96d4b39f55a42b3fee22c3e5161a5a81f79";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint
    /// pair's own merge-base; durable, no live HEAD or
    /// integration-tip resolution (F-HA20-1 re-anchor).
    fn merge_base_of(a: &str, b: &str) -> String {
        let out = Command::new("git")
            .args(["merge-base", a, b])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base {a} {b} failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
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

    /// `git diff <base>..HEAD -- <path>` (full text).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    // === F-W25PF-REV-1 / M-1 -- the falsified union re-measure ===

    /// The `w25-timerfd+w25-pidfd` union re-measure clause now
    /// records the TRUE measure inside the same mega-line,
    /// marked SUPERSEDED with the corr tag: the falsified
    /// 154/122+21+11/171 literals stay verbatim (the frozen
    /// `r_audit_merge39::stage_span_chain_verified` pin
    /// requires them in the `[union_heal..fm1)` span), and
    /// the appended supersession clause carries 148 /
    /// 122+15+11 / demand 165 / sha256 d11fec22.. / required
    /// limit 4053 / era band 3888..4059 / +6 phantom headroom
    /// / direction SAFE. The page-span numbers are
    /// re-derived from the review's recorded LOAD map, not
    /// trusted: ceil(0x7a000/4096)=122, ceil(0xe4e0/4096)=15,
    /// ceil(0xa9c8/4096)=11.
    #[test]
    fn corr_rev1_union_remeasure_clause_healed() {
        // Re-derive the true measure from the LOAD map the
        // review recorded -- vaddr + memsz per segment, the
        // recorded ceil(memsz/4096) convention.
        let load1 = 0x7a000usize.div_ceil(4096);
        let load2 = 0xe4e0usize.div_ceil(4096);
        let load3 = 0xa9c8usize.div_ceil(4096);
        assert_eq!((load1, load2, load3), (122, 15, 11));
        let demand = load1 + load2 + load3 + 16 + 1; // +16 stack + DDENV
        assert_eq!(demand, 165, "true demand");
        assert!(
            3888 + demand == 4053 && 4053 <= 4059,
            "the armed era band covers the true demand with +6 phantom headroom"
        );
        let loader = read_anchor(LOADER_RS);
        // The falsified literals stay verbatim (audit39 pin).
        for needle in [
            "154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171",
            "band 3888..4059 inside fence headroom 4059..4096",
        ] {
            assert!(
                loader.contains(needle),
                "the frozen falsified literals were rewritten: {needle}"
            );
        }
        // The supersession clause carries the true measure.
        for needle in [
            "SUPERSEDED (corr-w25-pidfd heal, F-W25PF-REV-1)",
            "148 PT_LOAD pages (122+15+11) + 16 stack + DDENV = demand 165",
            "required limit 4053",
            "d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e",
            "+6 phantom headroom",
            "direction SAFE",
            "LOAD1 121 -> 122",
        ] {
            assert!(
                loader.contains(needle),
                "the healed clause is missing `{needle}`"
            );
        }
        // Armed literals untouched: base/limit are the
        // radix-12 repartition's, not the era band's.
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("limit: 4096"));
    }

    // === F-W25PF-REV-2 / nn-1 -- the TRACK-U `:44346` miscount ===

    /// TRACK-U `| w25-pidfd |` carries the true `:44349`
    /// line of the `ver1idian` byte-mangle, matching the
    /// committed carrier wire and the lane sidecar; the
    /// healed-at-base state is pinned (integrator heal
    /// `51524dbfd` landed ahead of this lane). The
    /// `| w25-signalfd |` row keeps its own `:44346` -- the
    /// m-AM39-2 wrong-row defect is not re-introduced.
    #[test]
    fn corr_rev2_tracku_mark_line_healed() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-pidfd");
        assert!(row.contains(":44349"), "impl row missing :44349");
        assert!(
            !row.contains(":44346"),
            "impl row still carries the falsified :44346"
        );
        // Re-derive against the committed carrier wire:
        // `ver1idian` sits at line 44349 (1-based).
        let carrier = read_anchor(CARRIER_LOG);
        let line = carrier
            .lines()
            .nth(44348)
            .expect("carrier log has >= 44349 lines");
        assert!(
            line.contains("ver1idian"),
            "carrier :44349 is not the byte-mangle mark"
        );
        let signalfd = tracker_row(&tracker, "w25-signalfd");
        assert!(
            signalfd.contains(":44346"),
            "the signalfd row lost its own :44346 (m-AM39-2 cohesion)"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains(":44349"), "impl sidecar miscounts");
    }

    // === F-W25PF-REV-3 / nn-2 -- the arm-cell provenance gap ===

    /// The lib.rs loader-arm chain carries the
    /// `Re-aim (w25-pidfd union)` holds clause on every
    /// `5_402` arm cell, seated in era position after the
    /// integrator union-heals clause; the cell count 5_402
    /// and the 5_260 figure the clause records are left to
    /// the arm's own recount pins -- this pin checks chain
    /// presence only.
    #[test]
    fn corr_rev3_arm_chain_holds_clause() {
        let lib = read_anchor(LIB_RS);
        let clause = "Re-aim (w25-pidfd union): arm cell holds 5_260 at +0 loader lines (union heal added no lines; live recount confirms)";
        let cells = lib
            .lines()
            .filter(|l| l.contains("\"init/src/loader.rs\" => 5_402"))
            .count();
        assert_eq!(cells, 3, "three loader-arm cells");
        let carrying = lib
            .lines()
            .filter(|l| l.contains("\"init/src/loader.rs\" => 5_402") && l.contains(clause))
            .count();
        assert_eq!(
            carrying, cells,
            "the w25-pidfd holds clause is absent from an arm cell"
        );
        assert!(
            lib.contains(
                "Re-aim (integrator, union heals w25-timerfd + w25-pidfd + rev-w25-pidfd F-nn-2)"
            ),
            "the integrator union-heals clause is missing"
        );
    }

    // === Re-aim -- r_w25_pidfd::stage_span_reaimed ===

    /// The impl pin's armed-literal needle is re-anchored
    /// `4052 -> 4096` (the era limit 4059 was superseded by
    /// the radix-12 repartition `b1b2f4102`, band
    /// 3840..4096) and the heal comment discloses that the
    /// doc-pinned 154/171 measure is F-1-corrected to
    /// 148/165.
    #[test]
    fn corr_rev4_impl_pin_reaimed() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("\"limit: 4096\""),
            "stage_span_reaimed still needles a superseded literal"
        );
        for needle in [
            "heal (corr-w25-pidfd): armed literal re-anchored 4052 -> 4096",
            "radix-12 repartition @b1b2f4102",
            "corrected by F-1 to 148/165",
        ] {
            assert!(
                pin.contains(needle),
                "impl pin heal comment missing `{needle}`"
            );
        }
        assert!(
            !pin.contains("\"limit: 4055\""),
            "the superseded needle is still asserted"
        );
    }

    // === Review bookkeeping byte-verbatim ===

    /// The review is doc-only (no rev pin module exists or
    /// was ever committed); the three finding headings are
    /// byte-verbatim in the review doc and the append-only
    /// `## Corrective addendum (corr-w25-pidfd)` closes all
    /// three at END -- findings above the addendum are not
    /// edited (append-only is scope-pinned).
    #[test]
    fn corr_defect_pins_verbatim() {
        assert!(
            !anchor_path("kernel/tests/r01a-host/src/r_rev_w25_pidfd.rs").exists(),
            "a rev pin module appeared -- the review was doc-only"
        );
        let rev = read_anchor(REVIEW_DOC);
        for heading in [
            "### M-1 (integrator-owned): heal's union stage_span re-measure is falsified",
            "### nn-1 (tracker record): `ver1idian` mark line miscount",
            "### nn-2 (integrator-owned): loader arm 5_260 provenance chain skips the wave",
        ] {
            assert!(rev.contains(heading), "finding heading absent: {heading}");
        }
        let addendum_at = rev
            .find("## Corrective addendum (corr-w25-pidfd)")
            .expect("addendum marker");
        let addendum = &rev[addendum_at..];
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum does not close all three findings"
        );
    }

    // === Scope ===

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the healed records plus the corr surfaces; no foreign
    /// file enters the lane diff.
    #[test]
    fn corr_scope_declared_surfaces() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        // healed by corr-w25-heal-ambient20-rev (F-HA20-1):
        // the live merge-base equality arm against the frozen
        // MERGE_BASE record was self-expiring -- the live base
        // resolves to each new merged tip, so it was born red
        // at the lane's own merge. Re-anchored to the durable
        // frozen-endpoint form: the merge-base of the window's
        // own endpoints is BASE_SHA itself.
        assert_eq!(
            merge_base_of(BASE_SHA, LANE_HEAD),
            BASE_SHA,
            "frozen window endpoints no longer base-consistent"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<String> = [
            GITIGNORE, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, SELF_RS, IMPL_PIN, LOADER_RS,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        declared.sort_unstable();
        let got = diff_names(&window, &[]);
        // Evidence files land under the lane's log dir; the
        // named surfaces must match exactly.
        let declared_plus_evid: Vec<String> = got
            .iter()
            .filter(|f| !f.starts_with(EVID_PREFIX))
            .cloned()
            .collect();
        assert_eq!(
            declared_plus_evid, declared,
            "lane delta outside the declared set: {got:?}"
        );
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "bootloader",
            "crates",
            "vmm_smoke",
            "tools",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // init/ delta is exactly the loader clause comment.
        assert_eq!(
            diff_names(&window, &["init"]),
            vec![LOADER_RS.to_string()],
            "init delta beyond loader.rs"
        );
        // Pin-file delta confined to this file, the impl
        // pin, and lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS || f == IMPL_PIN),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
        // kernel/logs delta confined to the corr sidecar +
        // the evidence dir.
        let log_names = diff_names(&window, &["kernel/logs"]);
        assert!(
            log_names
                .iter()
                .all(|f| f == SIDECAR || f.starts_with(EVID_PREFIX)),
            "kernel/logs delta outside the declared set: {log_names:?}"
        );
    }

    /// Per-file heal confinement: the loader delta is the
    /// single mega-line clause with the falsified literals
    /// kept verbatim and the supersession appended; the
    /// impl-pin delta is the re-aimed needle line only;
    /// lib.rs removed lines are only the three arm cells
    /// (the corr holds clause appended in place); the
    /// review doc is append-only at END; TRACKER additions
    /// are the corr END row only; .gitignore gains only the
    /// lane's negations.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Loader: exactly one line each way -- the clause
        // mega-line carrying the falsified text plus the
        // appended SUPERSEDED clause. Zero armed bytes.
        let ld_diff = diff_text(&window, LOADER_RS);
        let removed = diff_payload(&ld_diff, '-');
        let added = diff_payload(&ld_diff, '+');
        assert_eq!(removed.len(), 1, "loader.rs is one-line healed");
        assert_eq!(added.len(), 1, "loader.rs is one-line healed");
        for needle in ["154 PT_LOAD", "demand 171", "Re-aim (integrator"] {
            assert!(
                removed[0].contains(needle),
                "loader removed line is not the union clause: {needle}"
            );
        }
        for needle in [
            "154 PT_LOAD",
            "demand 171",
            "SUPERSEDED (corr-w25-pidfd heal, F-W25PF-REV-1)",
            "demand 165",
        ] {
            assert!(
                added[0].contains(needle),
                "loader added line missing `{needle}`"
            );
        }
        // The graft is a pure insertion inside the clause
        // mega-line: removing the appended SUPERSEDED clause
        // text yields the removed line byte-identical -- no
        // pre-existing byte (falsified literal or armed
        // narration) was rewritten.
        let graft = " -- SUPERSEDED (corr-w25-pidfd heal, F-W25PF-REV-1): the recorded re-measure is falsified -- LOAD2's 21-page figure read the vaddr-to-end span, not the recorded ceil(filesz/4096) convention's 15, and the \"+7 pages\" union growth is really +1 (LOAD1 121 -> 122); true re-measure on that tip, FEATURED union ELF sha256 d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e: 148 PT_LOAD pages (122+15+11) + 16 stack + DDENV = demand 165, required limit 4053 -- the armed era band 3888..4059 carried +6 phantom headroom, direction SAFE (4053 <= 4059, no denial class)";
        assert!(added[0].contains(graft), "the appended clause text drifted");
        assert_eq!(
            added[0].replace(graft, ""),
            removed[0],
            "the graft is not a pure insertion inside the clause"
        );
        // Impl pin: exactly one line each way -- the needle
        // re-aim + heal comment.
        let pin_diff = diff_text(&window, IMPL_PIN);
        let removed = diff_payload(&pin_diff, '-');
        let added = diff_payload(&pin_diff, '+');
        assert_eq!(removed.len(), 1, "impl pin is one-line healed");
        assert_eq!(added.len(), 1, "impl pin is one-line healed");
        assert!(removed[0].contains("\"limit: 4055\""));
        assert!(
            added[0].contains("\"limit: 4096\"") && added[0].contains("heal (corr-w25-pidfd)"),
            "impl pin re-aim not seated on the needle line"
        );
        // lib.rs: removed lines are the three arm cells
        // only (each re-seated with the corr clause
        // appended); added lines are the re-seated cells
        // plus the MODS/ROWS/END admits.
        let lib_diff = diff_text(&window, LIB_RS);
        for line in diff_payload(&lib_diff, '-') {
            assert!(
                line.contains("\"init/src/loader.rs\" => 5_402"),
                "lib.rs removed a non-arm-cell line: {line}"
            );
        }
        for line in diff_payload(&lib_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with('"')
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod")
                    || t.contains("\"init/src/loader.rs\" => 5_402")
                    || t.is_empty(),
                "lib.rs added a non-admit line: {line}"
            );
        }
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-pidfd)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // TRACKER: additions only -- the corr END row (+ a
        // possible blank); the impl row is byte-frozen (F-2
        // healed integrator-side at base).
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed a line -- the impl row is byte-frozen"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-pidfd-corr |") || line.trim().is_empty(),
                "TRACKER added a line outside the corr row: {line}"
            );
        }
        // .gitignore: additions only, inside the lane's
        // negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/corr-w25-pidfd")
                    || t.starts_with("!kernel/logs/solo-integration/corr-w25-pidfd")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
    }

    // === Lane bookkeeping ===

    /// TRACK-U END row, lib.rs sorted MODS + pair-adjacent
    /// ROWS + END decl, corr doc + sidecar + evidence dir,
    /// review addendum marker, US-ASCII authored surfaces,
    /// the `.gitignore` negations.
    #[test]
    fn corr_bookkeeping() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-pidfd-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-pidfd-corr |"));
        assert!(
            tracker_row(&ledger, "w25-pidfd-corr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_pidfd;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_pidfd;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_pidfd\""), "MODS admit");
        assert!(lib.contains("\"| w25-pidfd-corr |\""), "ROWS admit");
        // The ROWS admit is pair-adjacent to the impl row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"| w25-pidfd |\"") || l.contains("\"| w25-pidfd-corr |\""))
            .collect();
        assert_eq!(rows.len(), 2, "impl+corr ROWS pair");
        assert!(
            rows[0].contains("\"| w25-pidfd |\"") && rows[1].contains("\"| w25-pidfd-corr |\""),
            "corr ROWS not pair-adjacent to the impl row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["M-1", "nn-1", "nn-2", "F-W25PF-REV-1"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, LOADER_RS, IMPL_PIN] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                // The re-seated arm cells carry pre-existing
                // non-ASCII bytes in their legacy clauses;
                // the authored append is the ASCII clause.
                if line.contains("\"init/src/loader.rs\" => 5_402") {
                    assert!(
                        line.contains("Re-aim (w25-pidfd union): arm cell holds 5_260"),
                        "arm cell re-seated without the corr clause"
                    );
                    continue;
                }
                // The grafted clause mega-line carries
                // pre-existing non-ASCII bytes in older
                // clauses; the graft itself is the ASCII
                // SUPERSEDED append pinned in
                // corr_scope_heal_confinement.
                if line.contains("SUPERSEDED (corr-w25-pidfd heal, F-W25PF-REV-1)") {
                    continue;
                }
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr surfaces are committable via the
        // .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-pidfd/**/*.log",
            "!kernel/logs/corr-w25-pidfd/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-pidfd.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing `{needle}`");
        }
        let _ = repo_root();
    }
}
