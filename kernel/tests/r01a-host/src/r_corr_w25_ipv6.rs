//! CORRECTIVE leg -- lane `corr-w25-ipv6` closing the
//! three findings of the hostile review `rev-w25-ipv6`
//! (verdict REVISE -- 0c/1M/1m/1n, report
//! `docs/reviews/REVIEW-W25-IPV6.md`, merged at
//! `42e2c5aad`). The `defect_*_w25v6_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_ipv6.rs` assert
//! the corrected states. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-ipv6)`
//! section closes the report).
//!
//! Findings + closures:
//!  F-W25V6-REV-1 (M) -- the merged tip's FEATURED union
//!      ELF demand (163 pages) exceeded the band the lane
//!      re-aimed (capacity 160, `limit: 4048`). CLOSED
//!      integrator-side before this lane branched:
//!      `init/src/loader.rs` reads `limit: 4051` and the
//!      prov entry `Re-aim (integrator, rev-w25-ipv6
//!      F-1)` appended at the mega-line END records the
//!      union re-measure (146 PT_LOAD = 120+15+11 pages
//!      + 16 stack + DDENV = demand 163, band
//!      3888..4051 inside fence headroom 4051..4096).
//!      Verified green at the base tip; the surface is
//!      untouched by this lane.
//!  F-W25V6-REV-2 (m) -- the lib.rs END admit comment
//!      for LANE w25-ipv6 described run4's abandoned
//!      forked-child design while the shipped persona
//!      is single-process. CLOSED: the comment block
//!      now describes the in-process ::1 TCP6 pair --
//!      connect() completes the loopback handshake
//!      inside the connecting syscall, accept()
//!      returns the session's other kernel endpoint,
//!      the accepted socket's getpeername equals the
//!      connector's getsockname tuple `eq=1`, and
//!      run4's forked-child design is kept only as
//!      named abandoned history.
//!  F-W25V6-REV-3 (n) -- the prov entry's cited
//!      `staging demand 160 exceeds declared span
//!      3888..4047; denied` literal lived only in the
//!      sibling w25-sched baseline log (:216) and no
//!      w25-ipv6 surface named it. CLOSED: the lane
//!      doc `docs/tracku/W25_IPV6.md` ("Denial-line
//!      provenance") and the lane sidecar
//!      `kernel/logs/solo-integration/w25-ipv6.cmd.txt`
//!      both name the committed witness
//!      `kernel/logs/w25-sched/baseline-denial-d160.
//!      host-smp1-m768.log` and record that the lane's
//!      own evidence carries no loader-emitted
//!      `staging demand` line.
//!
//! No corrective re-emit is owed: every fix is a
//! record-class literal (a test-file comment, doc and
//! sidecar provenance notes) -- zero emitted bytes and
//! zero ELF inputs moved, so the committed carrier
//! stays the runtime evidence and the FEATURED union
//! ELF re-measure is not owed (live band 3888..4051 /
//! demand 163 unchanged).
//!
//! Corr doc `docs/tracku/CORR_W25_IPV6.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-ipv6.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-ipv6/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ipv6.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_ipv6.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-IPV6.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IPV6.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ipv6.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_IPV6.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ipv6.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ipv6.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ipv6-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-ipv6/carrier-release.host-smp1-m768.log";
    /// The sibling lane's committed baseline-denial log --
    /// the only committed witness to the `demand 160`
    /// loader denial line (see F-W25V6-REV-3).
    const SCHED_DENIAL: &str = "kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log";
    const MARK: &str = "corr-w25-ipv6";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The line at 0-based index `n`.
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines().nth(n).unwrap_or("")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`42e2c5aad`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `21dfae959`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "ef629bd02838bc68f8a3cacdd0f24096c0230d66";
    fn merge_base() -> String {
        "42e2c5aadfa57260f366e205526bfea01904d85e".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    /// The live `limit: <N>` literal on the `base: 3840`
    /// spec's own row -- extracted, never quoted.
    fn live_stage_span_limit(loader: &str) -> i64 {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse().ok())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    // === F-W25V6-REV-1 (M): the declared span covers the
    //        union demand -- healed integrator-side,
    //        re-derived here.

    /// Re-derived: the live `limit:` row on the `base:
    /// 3888` spec is extracted (never quoted) and reads
    /// 4051, covering the review-tip union demand of 163
    /// pages; the prov chain's own mega-line END carries
    /// the integrator's `Re-aim (integrator, rev-w25-ipv6
    /// F-1)` entry naming this defect's lane and
    /// recording the re-measure (146 PT_LOAD = 120+15+11
    /// + 16 stack + DDENV = demand 163, band 3888..4051
    /// inside fence headroom 4051..4096). The re-anchor
    /// stands: `base: 3840` and the lane's own `Re-aim
    /// (w25-ipv6` entry are still in the chain.
    #[test]
    fn corr_rev1_band_covers_union_demand() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("Re-aim (w25-ipv6"));
        let limit = live_stage_span_limit(&loader);
        assert!(
            limit >= 4051,
            "stage_span limit {limit} under-provisions the union \
             ELF (review-tip demand 163)"
        );
        // The prov entry naming this defect's lane sits at
        // the mega-line END and records the union numbers.
        let entry = loader
            .rfind("Re-aim (integrator, rev-w25-ipv6 F-1)")
            .expect("integrator F-1 prov entry missing");
        let tail = &loader[entry..entry + 2000.min(loader.len() - entry)];
        for needle in ["146 PT_LOAD", "demand 163", "3888..4051", "4051..4096"] {
            assert!(tail.contains(needle), "F-1 prov entry lost {needle}");
        }
        // 120+15+11 = 146 PT_LOAD; +16 stack +1 DDENV = 163.
        assert_eq!(120 + 15 + 11 + 16 + 1, 163);
    }

    // === F-W25V6-REV-2 (m): the admit comment describes
    //        the shipped single-process design.

    /// Re-derived: the `// LANE w25-ipv6` ... `pub mod
    /// r_w25_ipv6;` block carries none of the abandoned
    /// design's literals and now describes the shipped
    /// in-process pair -- and that description is real:
    /// the persona `w25-ipv6-init.c` is single-process
    /// (`No fork`; zero fork/clone/wait4 call sites), its
    /// `apn` mark's `eq=1` really is the accepted
    /// socket's getpeername compared against the
    /// connector's getsockname tuple (the
    /// `peer.sin6_port == self.sin6_port` gate the
    /// review re-derived), and the carrier records the
    /// pair's marks verbatim (`acp fd=6 any=0`, `apn
    /// ... eq=1`, `gpn pt=9666`).
    #[test]
    fn corr_rev2_comment_matches_shipped_persona() {
        let lib = read_anchor(LIB);
        let start = lib
            .find("// LANE w25-ipv6")
            .expect("impl END comment missing");
        let end = lib
            .find("pub mod r_w25_ipv6;")
            .expect("impl END decl missing");
        let block = &lib[start..end];
        // The abandoned run4 design's literals are gone.
        for stale in ["a REAL forked ::1 TCP6 listener", "pipe report", "exit 42"] {
            assert!(
                !block.contains(stale),
                "lib.rs END comment still describes the abandoned \
                 forked-child design ({stale})"
            );
        }
        // The shipped single-process design is what the
        // comment now records.
        for needle in [
            "in-process",
            "single-process",
            "getpeername",
            "getsockname",
            "eq=1",
            "forked-child design abandoned",
        ] {
            assert!(
                block.contains(needle),
                "lib.rs END comment lost the in-process record ({needle})"
            );
        }
        // Re-anchor: the shipped persona really is
        // single-process and the tuple-equality gate is
        // real code, not prose.
        let init = read_anchor(INIT_C);
        assert!(init.contains("No fork"), "init.c lost the NO FORK note");
        for call in ["fork(", "clone(", "wait4("] {
            assert!(
                !init.contains(call),
                "init.c carries a {call} site -- the comment's \
                 single-process claim would be false"
            );
        }
        for needle in ["getpeername", "getsockname", "sin6_port"] {
            assert!(init.contains(needle), "init.c lost {needle}");
        }
        // The carrier's own marks: a NEW accepted
        // descriptor, the tuple-equality mark, the peer
        // name -- both ends real in one process.
        let log = read_anchor(LOG);
        assert!(log.contains("w25v6 acp fd=6 any=0"));
        assert!(log.contains("w25v6 apn rc=0 ad=::1 pt=50052"));
        assert!(log.contains("eq=1"));
        assert!(log.contains("w25v6 gpn rc=0 ad=::1 pt=9666"));
    }

    // === F-W25V6-REV-3 (n): the furnishing log is named
    //        on the lane's own surfaces.

    /// Re-derived: the cited literal sits verbatim at
    /// :216 of the committed sibling baseline log (its
    /// recorded sha256 re-derived live), the lane's own
    /// canonical carrier records no loader-emitted
    /// `staging demand` line (the denied run was never
    /// committed), and both named lane surfaces -- the
    /// doc's "Denial-line provenance" section and the
    /// lane sidecar's "DENIAL-LINE PROVENANCE" block --
    /// carry the furnishing log's path verbatim.
    #[test]
    fn corr_rev3_denial_provenance_named() {
        let denial = read_anchor(SCHED_DENIAL);
        assert!(
            denial.contains("staging demand 160 exceeds declared span 3888..4047; denied"),
            "the cited denial literal vanished"
        );
        assert!(
            line_at(&denial, 215).contains("staging demand 160"),
            "the denial literal is not at :216"
        );
        // The recorded sha256 re-derived live.
        let out = Command::new("sha256sum")
            .arg(anchor_path(SCHED_DENIAL))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        let sha = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .expect("sha field")
            .to_string();
        assert_eq!(
            sha, "29df130565c5c89add5ba9df4adce57fe7af7e7dd8ca9d6714c9ae8ec497958f",
            "sibling denial log sha256 drifted"
        );
        // The lane's own carrier really records no
        // loader-emitted staging denial.
        let log = read_anchor(LOG);
        assert!(
            !log.contains("staging demand"),
            "the committed carrier emits a staging-denial line \
             -- the provenance claim would be false"
        );
        // Both named surfaces carry the furnishing log's
        // name verbatim.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("Denial-line provenance"));
        assert!(
            doc.contains("kernel/logs/w25-sched/baseline-denial-d160"),
            "lane doc lost the furnishing-log name"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("DENIAL-LINE PROVENANCE"));
        assert!(
            sc.contains("kernel/logs/w25-sched/baseline-denial-d160"),
            "lane sidecar lost the furnishing-log name"
        );
        // The defect pin's own surface list (doc, sidecar,
        // impl pin, loader, TRACK-U impl row) is satisfied
        // by the two recorded surfaces -- re-derive it.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-ipv6");
        let pin = read_anchor(IMPL_PIN);
        let loader = read_anchor(LOADER_RS);
        let named = [
            sc.as_str(),
            doc.as_str(),
            pin.as_str(),
            loader.as_str(),
            row,
        ]
        .iter()
        .any(|s| s.contains("baseline-denial-d160"));
        assert!(named, "no w25-ipv6 surface names the furnishing log");
    }

    // === The three defect pins + finding ids are intact;
    //        the addendum closes exactly the three
    //        findings.

    /// The three `defect_*_w25v6_rev*` pin names exist
    /// verbatim in the frozen review pin file, the three
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every
    /// finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25v6_rev1_stage_span_underprovisioned",
            "defect_m_w25v6_rev2_end_comment_describes_forked",
            "defect_n_w25v6_rev3_denial_provenance_unnamed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25V6-REV-1", "F-W25V6-REV-2", "F-W25V6-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-ipv6)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: the lane delta is record surfaces
    //        only -- zero production/ELF-input bytes.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, `vmm_smoke`, or `tools` bytes
    /// (record-class fixes only -- no ELF input moved,
    /// so the FEATURED union ELF re-measure is not
    /// owed); the frozen review pin file is
    /// byte-identical; every touched path is a declared
    /// record surface (impl + corr docs/sidecars, the
    /// review doc, TRACK-U, lib.rs, .gitignore, this
    /// pin, and the lane's gate logs).
    #[test]
    fn corr_scope_declared_surfaces() {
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
        for dir in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "vmm_smoke",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-IPV6.md",
            "docs/tracku/CORR_W25_IPV6.md",
            "docs/tracku/W25_IPV6.md",
            "kernel/logs/solo-integration/corr-w25-ipv6.cmd.txt",
            "kernel/logs/solo-integration/w25-ipv6.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-ipv6/"),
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
            last_row.starts_with("| corr-w25-ipv6 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-ipv6 |"));
        assert!(
            tracker_row(&ledger, "w25-ipv6").is_ascii()
                && tracker_row(&ledger, "corr-w25-ipv6").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ipv6;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_ipv6;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_ipv6\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-ipv6 |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25V6-REV-1", "F-W25V6-REV-2", "F-W25V6-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-ipv6/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ipv6/**/*.log",
            "!kernel/logs/corr-w25-ipv6/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
