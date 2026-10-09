//! CORRECTIVE leg -- lane `corr-w25-splice` closing the
//! six findings of the hostile review `rev-w25-splice`
//! (verdict REVISE -- 0c/0M/1m/5n, report
//! `docs/reviews/REVIEW-W25-SPLICE.md`, merged at
//! `4ce57e000`). The `defect_*_w25sp_rev{1..6}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_splice.rs` assert
//! the corrected states; all six flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-splice)` section closes the
//! report).
//!
//! Findings + closures (record-domain only -- the lane
//! delta carries zero code bytes):
//!  F-W25SP-REV-1 (m) -- the ein/eou `-EAGAIN` probes could
//!      not attribute their answer to `SPLICE_F_NONBLOCK`:
//!      `pfd` is minted `O_NONBLOCK` on both ends, so
//!      `flags=0` would answer identically; `fl=00000002`
//!      records the word passed, not its effect. CLOSED:
//!      the lane doc + impl sidecar re-scope the claim to
//!      the nonblocking-descriptor level -- the probes
//!      answer `-EAGAIN` in both directions on the
//!      `O_NONBLOCK` descriptor pair, the flag word
//!      honestly redundant (passed, unisolated).
//!  F-W25SP-REV-2 (n) -- all four guarded stages emit the
//!      counted stage mark BEFORE their own fail check
//!      (`pw` :180 < `pw fail` :184; `mnt` :194 < :199;
//!      `mkf` :225 < :235; `pip` :243 < :251), so an
//!      aborted stage still posts census=1 -- the arm
//!      exclusion dedups the fail line only. CLOSED: the
//!      doc's census claim is re-scoped to the fail-mark
//!      level and discloses the emit-before-check order.
//!  F-W25SP-REV-3 (n) -- the sidecar recorded `init.c (470
//!      lines)` / `uart.h (102 lines)`; the committed files
//!      measure 499 / 114. CLOSED: the sidecar records the
//!      real counts.
//!  F-W25SP-REV-4 (n) -- the sidecar claimed the `w25sp`/
//!      `w25iz` prefixes unused elsewhere; `w25iz` is the
//!      w25-inotify persona's own hush prefix (six emits).
//!      CLOSED: the claim scopes lane-uniqueness to `w25sp`
//!      and names `w25iz` shared with w25-inotify.
//!  F-W25SP-REV-5 (n) -- the sidecar folded w25fp into the
//!      "all-zero fields" sibling censuses, but the cited
//!      :107731 gen=0 feed pairs with the NONZERO fileio-
//!      shape census at :111381 (img=1 stq=250); the
//!      all-zero w25fp at :111388 is the fifo shape.
//!      CLOSED: the sidecar names which census shape the
//!      claim means.
//!  F-W25SP-REV-6 (n) -- two of the three `w25iz` hush
//!      marks are byte-mangled on the wire (:43457
//!      `prhintk-omute  rc=1w`, :44629 `ver1idian-ldd`)
//!      and no record surface disclosed it. CLOSED: the
//!      impl sidecar carries a WIRE DAMAGE disclosure
//!      quoting the carrier's real bytes (the lane doc also
//!      names the garble).
//!
//! All six are claim-text corrections on
//! `docs/tracku/W25_SPLICE.md` and
//! `kernel/logs/solo-integration/w25-splice.cmd.txt`; no
//! corrective carrier re-run is owed (wire bytes unchanged)
//! and the committed carrier stays the runtime evidence
//! under the frozen pins. Zero `kernel/src`/`shared`/`init`/
//! `libveridian`/`vmm_smoke`/`tools` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SPLICE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-splice.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-splice/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_splice.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_splice.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SPLICE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SPLICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-splice.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SPLICE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-splice.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-splice/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-splice-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-splice-uart.h";
    const INOTIFY_C: &str = "tools/linux-guest/src/w25-inotify-init.c";
    const MARK: &str = "corr-w25-splice";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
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
    /// (`4ce57e000`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `7accd28ca`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "da7377d07e2e570c80945f77ae331d71ea6f3b63";
    fn merge_base() -> String {
        "4ce57e000d9276e3bcd5c0ba9fcd33629bceb46a".to_string()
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

    // === F-W25SP-REV-1: the claim is re-scoped to the
    //        nonblocking-descriptor level on both records.

    /// Re-derived: the confounded shape itself is still
    /// present (the probe pipe is minted O_NONBLOCK and both
    /// -EAGAIN probes ride it; `fl=` records the passed flag
    /// word), and the lane doc + impl sidecar now scope the
    /// -EAGAIN claim to the nonblocking descriptors -- the
    /// flag word is honestly redundant.
    #[test]
    fn corr_rev1_eagain_scoped_to_nonblocking_pair() {
        let init = read_anchor(INIT_C);
        // Re-anchors: the mechanism gap is real -- pfd is
        // O_NONBLOCK on both ends, both -EAGAIN probes ride
        // it, and fl= records the word passed.
        assert!(init.contains("w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)"));
        assert!(init.contains("w25_splice(pfd[0]"));
        assert!(init.contains("w25_splice((int)sfd, &zero_off, pfd[1]"));
        assert!(init.contains("eirc == -W25_EAGAIN"));
        assert!(init.contains("eorc == -W25_EAGAIN"));
        assert_eq!(
            init.matches("w25_pipe2(").count(),
            3,
            "probe pipe count moved"
        );
        // The frozen wire proof is unchanged.
        let log = read_anchor(LOG);
        assert!(line_at(&log, 58344).contains("w25sp ein rc=-11 fl=00000002 ok=1"));
        assert!(
            line_at(&log, 60523).contains("w25sp eou fill=65536 rc=-11 fl=00000002 drn=65536 ok=1")
        );
        // The corrected claim on both charged records.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("probes answer `-EAGAIN` in both directions"),
            "doc does not scope -EAGAIN to the probes"
        );
        assert!(
            doc.contains("`O_NONBLOCK` descriptor pair"),
            "doc does not attribute -EAGAIN to the descriptors"
        );
        assert!(
            doc.contains("unisolated"),
            "doc does not bound the flag word"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("O_NONBLOCK descriptor pair"),
            "sidecar does not attribute -EAGAIN to the descriptors"
        );
        assert!(
            side.contains("unisolated"),
            "sidecar does not bound the flag word"
        );
        assert!(
            side.contains("flags=0 would answer identically"),
            "sidecar does not record the flags=0 equivalence"
        );
    }

    // === F-W25SP-REV-2: the doc claim is re-scoped to the
    //        fail-mark level with the emit order disclosed.

    /// Re-derived: all four guarded stages still emit the
    /// counted stage mark before their fail branches (the
    /// code is unchanged -- the fix is claim scope), the
    /// census arms still exclude the `<stage> fail` lines at
    /// both scan sites, and the doc now binds the exclusion
    /// to the fail line and discloses the emit-before-check
    /// order.
    #[test]
    fn corr_rev2_fail_line_scope_disclosed() {
        let init = read_anchor(INIT_C);
        // The buggy order re-anchored per stage so the
        // re-scope can't pass vacuously.
        for (emit, fail) in [
            ("veridian-ldd guest: w25sp pw tries=", "w25sp pw fail"),
            ("veridian-ldd guest: w25sp mnt rc=", "w25sp mnt fail"),
            ("veridian-ldd guest: w25sp mkf sfd=", "w25sp mkf fail"),
            ("veridian-ldd guest: w25sp pip rc=", "w25sp pip fail"),
        ] {
            assert!(
                line_idx(&init, emit) < line_idx(&init, fail),
                "{emit} no longer precedes {fail} -- the defect's re-anchor"
            );
        }
        // The arm exclusions still guard the fail lines at
        // both scan sites.
        let leg = read_anchor(LEG_RS);
        for fail in ["pw fail", "mnt fail", "mkf fail", "pip fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The corrected claim: fail-line scope + the emit
        // order disclosed.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("line is excluded from its stage's count"),
            "fail-mark-level claim missing"
        );
        assert!(
            doc.contains("emit unconditionally BEFORE their own success checks"),
            "emit-before-check disclosure missing"
        );
        assert!(
            doc.contains("the stage still counts"),
            "the surviving stage mark is undisclosed"
        );
        assert!(doc.contains("w25sp done"), "census paragraph gone");
    }

    // === F-W25SP-REV-3: the sidecar records the real line
    //        counts.

    /// Re-derived: the committed persona files measure 499 /
    /// 114 lines and the sidecar's PERSONA block records
    /// exactly those counts.
    #[test]
    fn corr_rev3_sidecar_counts_real() {
        assert_eq!(read_anchor(INIT_C).lines().count(), 499, "init.c drifted");
        assert_eq!(read_anchor(UART_H).lines().count(), 114, "uart.h drifted");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("PERSONA:"), "PERSONA block gone");
        assert!(side.contains("door:"), "door record gone");
        assert!(
            side.contains("w25-splice-init.c (499 lines)"),
            "init.c count not corrected to 499"
        );
        assert!(
            side.contains("w25-splice-uart.h (114 lines)"),
            "uart.h count not corrected to 114"
        );
    }

    // === F-W25SP-REV-4: the uniqueness claim scopes to
    //        w25sp; w25iz is named shared with w25-inotify.

    /// Re-derived: the w25-inotify persona emits `w25iz`
    /// hush marks of its own (six sites), and the sidecar's
    /// prefix claim now scopes lane-uniqueness to `w25sp`
    /// while naming the w25iz sharing.
    #[test]
    fn corr_rev4_w25sp_unique_w25iz_shared() {
        // The sharing is real: w25iz is the inotify lane's
        // own hush prefix.
        let inotify = read_anchor(INOTIFY_C);
        for needle in ["w25iz printk-mute", "w25iz echo-off", "w25iz mounts="] {
            assert!(
                inotify.contains(needle),
                "inotify hush emit missing: {needle}"
            );
        }
        // This lane's own hush emits ride w25iz too.
        let init = read_anchor(INIT_C);
        assert!(init.contains("veridian-ldd guest: w25iz printk-mute rc="));
        // The scoped claim.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("`w25sp` prefix is lane-unique"),
            "the uniqueness claim is not scoped to w25sp"
        );
        assert!(
            side.contains("shared with the w25-inotify persona's own hush marks"),
            "the w25iz sharing is undisclosed"
        );
    }

    // === F-W25SP-REV-5: the sidecar names which w25fp
    //        census shape the all-zero claim means.

    /// Re-derived: both `w25fp done:` censuses ride the
    /// carrier -- the fileio shape at :111381 (nonzero,
    /// gen=0-paired with the cited :107731 feed) and the
    /// all-zero fifo shape at :111388 -- and the sidecar now
    /// names the all-zero set by shape.
    #[test]
    fn corr_rev5_w25fp_census_shapes_named() {
        let log = read_anchor(LOG);
        // Re-anchors: the feed and both census shapes.
        assert!(line_at(&log, 107731).contains("w25fp fed gen=0"));
        let fileio = line_at(&log, 111381);
        assert!(fileio.contains("w25fp done:"));
        assert!(fileio.contains("img=1") && fileio.contains("stq=250"));
        let fifo = line_at(&log, 111388);
        assert!(fifo.contains("w25fp done:"));
        assert!(fifo.contains("all=0"));
        // The corrected enumeration names the shapes.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("fifo-shape w25fp census"),
            "the all-zero w25fp census is not named by shape"
        );
        assert!(
            side.contains("fileio-shape w25fp census"),
            "the fileio shape is unnamed"
        );
        assert!(
            side.contains("img=1 stq=250"),
            "the nonzero fileio census is undisclosed"
        );
    }

    // === F-W25SP-REV-6: the wire damage is disclosed on the
    //        record surfaces.

    /// Re-derived: the carrier still carries the three hush
    /// marks with their wire damage (:43457 prhintk-omute
    /// rc=1w, :44629 ver1idian echo-off, :45618 mounts=0
    /// clean) and both the impl sidecar and the lane doc now
    /// name the garble.
    #[test]
    fn corr_rev6_hush_garble_disclosed() {
        let log = read_anchor(LOG);
        assert!(line_at(&log, 43457).contains("prhintk-omute"));
        assert!(line_at(&log, 43457).contains("rc=1w"));
        assert!(line_at(&log, 44629).contains("ver1idian"));
        assert!(line_at(&log, 45618).contains("w25iz mounts=0"));
        // The disclosure lands on the record surfaces.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("WIRE DAMAGE"), "sidecar disclosure missing");
        assert!(side.contains("prhintk-omute"), "mute garble not carried");
        assert!(side.contains("ver1idian"), "echo-off garble not carried");
        assert!(side.contains("garbled"), "the garble is unnamed");
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("ver1idian"), "doc does not carry the garble");
        assert!(doc.contains("garbled"), "doc does not name the garble");
    }

    // === The six defect pins + finding ids are intact; the
    //        addendum closes exactly the six findings.

    /// The six `defect_*_w25sp_revN` pin names exist verbatim
    /// in the frozen review pin file, the six finding ids
    /// exist in the review doc, and the append-only
    /// corrective addendum marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25sp_rev1_nonblock_flag_not_isolated",
            "defect_n_w25sp_rev2_abort_still_counts_stage",
            "defect_n_w25sp_rev3_sidecar_line_counts_drift",
            "defect_n_w25sp_rev4_w25iz_shared_prefix",
            "defect_n_w25sp_rev5_w25fp_census_not_all_zero",
            "defect_n_w25sp_rev6_garbled_hush_marks_undisclosed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SP-REV-1",
            "F-W25SP-REV-2",
            "F-W25SP-REV-3",
            "F-W25SP-REV-4",
            "F-W25SP-REV-5",
            "F-W25SP-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-splice)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
    }

    // === Scope guard: record surfaces only -- zero code
    //        bytes anywhere in the lane delta.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`,
    /// `vmm_smoke`, or `tools` bytes; the frozen review pin
    /// file is byte-identical; every touched path is a
    /// declared record surface.
    #[test]
    fn corr_scope_record_surfaces_only() {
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
            "docs/reviews/REVIEW-W25-SPLICE.md",
            "docs/tracku/CORR_W25_SPLICE.md",
            "docs/tracku/W25_SPLICE.md",
            "kernel/logs/solo-integration/corr-w25-splice.cmd.txt",
            "kernel/logs/solo-integration/w25-splice.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_splice.rs",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-splice/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, US-ASCII, the review addendum marked, and the
    /// `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-splice |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-splice |"));
        assert!(
            tracker_row(&ledger, "w25-splice").is_ascii()
                && tracker_row(&ledger, "corr-w25-splice").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_splice;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_splice;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_splice\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-splice |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SP-REV-1",
            "F-W25SP-REV-2",
            "F-W25SP-REV-3",
            "F-W25SP-REV-4",
            "F-W25SP-REV-5",
            "F-W25SP-REV-6",
        ] {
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
        // kernel/logs/corr-w25-splice/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-splice/**/*.log",
            "!kernel/logs/corr-w25-splice/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
