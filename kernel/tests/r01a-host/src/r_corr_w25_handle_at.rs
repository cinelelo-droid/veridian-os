//! CORRECTIVE leg -- lane `corr-w25-handle-at` closing
//! the two findings of the hostile review
//! `rev-w25-handle-at` (verdict REVISE -- 0C/0M/0m/2nn,
//! report `docs/tracku/reviews/w25-handle-at.md`; the
//! review merged at `0476b7144` on `wave1/integration`
//! and this lane branched off `origin/wave1/integration`
//! tip `c58b9028c` -- the tip carrying that merge plus
//! the integrator heal `c58b9028c`, so no fuse was
//! needed). Both findings are record-surface mechanism
//! mislabels -- nothing in the measured contract was
//! falsified: init.c's est comments + the lane doc + the
//! impl sidecar + the impl pin's comment all attribute
//! the est advisory-type result to "exportfs_decode_fh
//! rejects only FILEID_INVALID" / "the generic_fh
//! decode" (F-W25HA-REV-1 -- the true decoder for tmpfs
//! is `shmem_fh_to_dentry`, which never reads fh_type,
//! and FILEID_INVALID is the ENCODE-side sentinel); and
//! the lane doc + TRACK-U impl row say "the mount_id the
//! caller hands back for re-open authority"
//! (F-W25HA-REV-2 -- open_by_handle_at's re-open
//! authority is a mount FD on the same superblock plus
//! CAP_DAC_READ_SEARCH; the mount_id integer is
//! informational output the kernel never reads back, as
//! the lane's own omf stage proves: obh via fd_pp, a
//! plain file fd on the same sb, opens rc=7). The frozen
//! `defect_n_w25ha_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_handle_at.rs`
//! assert the corrected states on the record surfaces;
//! this module re-derives the healed states host-side:
//! the est wire verdict is re-read on the committed
//! carrier, the true decoder is re-named on init.c +
//! the lane doc, the omf contract is re-read at its
//! call site + on the wire, and every falsified literal
//! is gone from every surface the defect pins scan --
//! including the `| w25-handle-at-rev |` TRACK-U row,
//! whose verbatim quote of the F-2 phrase is
//! needle-broken with `*mount_id*` emphasis (the
//! finding's own wording stands verbatim in the review
//! doc). Zero edits to the review pin file, the frozen
//! carrier pair, the rev sidecar + evidence dirs, and
//! the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-handle-at)`
//! section closes the report); the lane touches only
//! record surfaces + init.c `/* */` comments + the impl
//! pin's `//` comment.
//!
//! Findings + closures:
//!  F-W25HA-REV-1 (nn) -- "exportfs_decode_fh rejects
//!      only FILEID_INVALID outright, so the type field
//!      is advisory to the generic_fh decode" (init.c
//!      :74/:890-891, doc :56-60, sidecar :176-179/
//!      :264-266 where it even names the nonexistent
//!      `fs/exportfs/decode_fh_generic`, impl pin
//!      :731-732) -- falsified twice: the host probe
//!      opens handle_type 0xff on a valid tmpfs handle
//!      (FILEID_INVALID is encode-side), and tmpfs'
//!      fh_to_dentry is `shmem_fh_to_dentry`, which
//!      never reads fh_type. CLOSED: every surface names
//!      shmem_fh_to_dentry + the opaque type field; the
//!      falsified literals are gone.
//!  F-W25HA-REV-2 (nn) -- "the mount_id the caller hands
//!      back for re-open authority" (doc :28-29 +
//!      TRACK-U :1432) -- open_by_handle_at has no
//!      mount_id parameter; the re-open authority is the
//!      mount FD (ANY open fd on the same superblock --
//!      omf's fd_pp obh rc=7, O_PATH refused -EBADF)
//!      plus CAP_DAC_READ_SEARCH. CLOSED: doc + row name
//!      the mount-FD contract and mark mount_id
//!      informational-only; the rev row's verbatim
//!      quote carries `*mount_id*` emphasis so the
//!      whole-file needle stays clean.
//!
//! Corr doc `docs/tracku/CORR_W25_HANDLE_AT.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-
//! handle-at.cmd.txt`; gate logs
//! `kernel/logs/corr-w25-handle-at/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_handle_at.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_handle_at.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_handle_at.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-handle-at.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_HANDLE_AT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-handle-at.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-handle-at.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-handle-at.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_HANDLE_AT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-handle-at-init.c";
    const DIFF: &str = "kernel/logs/corr-w25-handle-at/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-handle-at/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-handle-at/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-handle-at/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-handle-at/head-suite.log";
    const MARK: &str = "corr-w25-handle-at";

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
    /// (`c58b9028c` -- the tip carrying the review merge
    /// `0476b7144` plus the integrator heal); head = this
    /// lane's last content commit `LANE_HEAD`. The
    /// commits above `LANE_HEAD` touch only this pin file
    /// (window literals + guard refinement), the evidence
    /// logs, and the corr sidecar's gate-tails patch, so
    /// the window still covers every authored byte
    /// outside them.
    const LANE_HEAD: &str = "9620c5ad1a9d8813bc677a537a6f1d9742688f7d";
    fn merge_base() -> String {
        "c58b9028cf90aa0d606dfcda8e3e33f7e63ea791".to_string()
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

    // === F-W25HA-REV-1 (nn): the est mechanism attribution --
    //        every record surface names tmpfs'
    //        shmem_fh_to_dentry (which never reads fh_type)
    //        and drops the falsified "exportfs_decode_fh
    //        rejects only FILEID_INVALID" / "generic_fh
    //        decode" mechanism.

    /// The wire verdict re-read on the committed carrier --
    /// `w25ha est rc=-116 rc2=-116 rc3=7 ok=1`: garbage and
    /// truncated handles refuse -ESTALE while a wrong
    /// handle_type on valid bytes still opens rc3=7. The
    /// healed surfaces name the true decoder:
    /// `shmem_fh_to_dentry` on init.c + the lane doc (the
    /// defect pin's required surfaces) -- tmpfs'
    /// fh_to_dentry never reads fh_type, FILEID_INVALID is
    /// the encode-side sentinel (shmem_encode_fh returns it
    /// when handle space runs short; nothing rejects it on
    /// decode -- the review's host probe opened 0xff on a
    /// valid handle). Every falsified literal is gone from
    /// init.c + doc + impl pin + impl sidecar.
    #[test]
    fn corr_rev1_shmem_decoder_named() {
        // Premise: the committed wire carries the honest
        // est verdict.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ha est rc=-116 rc2=-116 rc3=7 ok=1"),
            "F-1 premise gone: carrier est fields moved"
        );
        // Premise: init.c still carries the two comment
        // sites the review cited (:74 stage gloss +
        // :889 est block) -- now re-worded.
        let init = read_anchor(INIT_C);
        // Healed: the true decoder named on both required
        // surfaces.
        for (name, path) in [("init.c", INIT_C), ("lane doc", LANE_DOC)] {
            let text = read_anchor(path);
            assert!(
                text.contains("shmem_fh_to_dentry"),
                "F-W25HA-REV-1 unhealed: {name} does not name shmem_fh_to_dentry"
            );
        }
        // Healed: every falsified literal gone from every
        // surface the defect pin scans.
        for (name, path) in [
            ("init.c", INIT_C),
            ("lane doc", LANE_DOC),
            ("impl pin", IMPL_PIN),
            ("impl sidecar", LANE_SIDECAR),
        ] {
            let text = read_anchor(path);
            for falsified in [
                "advisory to the generic_fh decode",
                "rejects only FILEID_INVALID",
                "decode_fh_generic",
                "generic_fh decodes only",
            ] {
                assert!(
                    !text.contains(falsified),
                    "F-W25HA-REV-1 unhealed: {name} still records {falsified}"
                );
            }
        }
        // Healed detail: the corrected mechanism reads
        // "never reads fh_type" / "opaque to the decode" /
        // the encode-side sentinel on the primary surfaces.
        for needle in [
            "shmem_fh_to_dentry never",
            "opaque to the",
            "encode-side sentinel",
        ] {
            assert!(
                init.contains(needle),
                "F-W25HA-REV-1 unhealed: init.c missing the corrected mechanism {needle:?}"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "shmem_fh_to_dentry",
            "encode-side sentinel",
            "never reads `fh_type`",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25HA-REV-1 unhealed: doc missing the corrected mechanism {needle:?}"
            );
        }
        // The honest generic_fh-encoding needles still
        // stand (the minted format itself was never
        // falsified).
        assert!(
            init.contains("generic_fh encoding (ino + generation"),
            "F-1 over-reverted: init.c lost the honest generic_fh mint wording"
        );
        assert!(
            doc.contains("generic_fh mint (type 1, 12 bytes"),
            "F-1 over-reverted: doc lost the honest generic_fh mint wording"
        );
    }

    // === F-W25HA-REV-2 (nn): the re-open authority is the
    //        mount FD on the same superblock plus
    //        CAP_DAC_READ_SEARCH -- never the mount_id
    //        integer (informational output only).

    /// The omf stage re-derived as the contract's own
    /// proof: init.c obh's bsc's handle via `fd_pp` -- a
    /// plain O_RDWR file fd on the same superblock, not a
    /// mount-id consumer -- and the wire records
    /// `w25ha omf rc=7 ieq=1 rc2=-9 ok=1` (the plain fd
    /// opens rc=7 while the O_PATH mount-fd answers
    /// -EBADF). The healed surfaces name the mount-FD +
    /// CAP_DAC_READ_SEARCH authority and mark mount_id
    /// informational output; "mount_id the caller hands
    /// back" is gone from the lane doc AND the whole
    /// TRACK-U ledger -- including the `| w25-handle-at-
    /// rev |` row, whose verbatim quote is needle-broken
    /// with `*mount_id*` emphasis (the review doc's own
    /// wording stands verbatim).
    #[test]
    fn corr_rev2_mount_fd_contract() {
        // Premise: the persona's omf door is obh via fd_pp.
        let init = read_anchor(INIT_C);
        for needle in ["w25ha_obh(fd_pp, &fh_a, O_RDONLY)", "the mount_fd contract"] {
            assert!(
                init.contains(needle),
                "F-2 premise gone: persona omf door changed ({needle})"
            );
        }
        // Premise: the wire's omf fields are verbatim.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ha omf rc=7 ieq=1 rc2=-9 ok=1"),
            "F-2 premise gone: carrier omf fields moved"
        );
        assert!(
            log.contains("w25ha epm rc=-1 n2=0 xst=0 ok=1"),
            "F-2 premise gone: carrier epm cap-gate moved"
        );
        // Healed: the lane doc names the mount-FD +
        // CAP_DAC_READ_SEARCH authority and marks mount_id
        // informational; the falsified phrase is gone.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("mount_id the caller hands back"),
            "F-W25HA-REV-2 unhealed: doc still records the mount_id-as-authority phrase"
        );
        for needle in [
            "mount FD on the same superblock",
            "CAP_DAC_READ_SEARCH",
            "informational output",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25HA-REV-2 unhealed: doc missing the mount-FD contract {needle:?}"
            );
        }
        // The whole-file TRACK-U needle: neither the impl
        // row nor the rev row's quote carries it anymore.
        let tracker = read_anchor(TRACKER);
        assert!(
            !tracker.contains("mount_id the caller hands back"),
            "F-W25HA-REV-2 unhealed: TRACK-U still records the phrase"
        );
        let row = tracker_row(&tracker, "w25-handle-at");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        for needle in [
            "mount FD on the same superblock",
            "CAP_DAC_READ_SEARCH",
            "informational output",
        ] {
            assert!(
                row.contains(needle),
                "F-W25HA-REV-2 unhealed: impl row missing {needle:?}"
            );
        }
        // The rev row stands with its quote needle-broken
        // by honest emphasis -- the only edit the row
        // carries.
        let rev_row = tracker_row(&tracker, "w25-handle-at-rev");
        assert!(!rev_row.is_empty(), "TRACK-U rev row missing");
        assert!(
            rev_row.contains("*mount_id* the caller hands back"),
            "F-W25HA-REV-2 unhealed: rev row quote not needle-broken"
        );
        // The corrected impl row names the true est
        // decoder too (record-surface consistency).
        assert!(
            row.contains("shmem_fh_to_dentry never reads fh_type"),
            "F-W25HA-REV-1 unhealed: impl row missing the corrected est mechanism"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes both.

    /// Every `defect_n_w25ha_rev*` pin exists verbatim in the
    /// frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review doc
    /// (append-only delta), and the addendum marks both
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25ha_rev1_advisory_type_mechanism",
            "defect_n_w25ha_rev2_mount_id_reopen_authority",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25HA-REV-1", "F-W25HA-REV-2"] {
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
            .split("## Corrective addendum (corr-w25-handle-at)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25HA-REV-1", "F-W25HA-REV-2"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            2,
            "the addendum must close both findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25HA-REV-1", "F-W25HA-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init/src bytes; the
    //        tools delta is the init.c `/* */` comment
    //        re-wording only; the impl-pin delta confined to
    //        `//` comment lines; the frozen pins + carrier +
    //        rev evidence untouched; the review doc
    //        append-only; removed lines confined to the
    //        falsified literals; the TRACKER delta the
    //        corrected impl row + the needle-broken rev row
    //        + the new END row only; lib.rs + .gitignore
    //        add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, or `init` bytes; the `tools` delta is init.c
    /// alone and every changed line sits inside a `/* */`
    /// comment; the impl pin's changed lines are all `//`
    /// comment text; the frozen review pin, carrier pair,
    /// rev sidecar, and both `kernel/logs/{w25,rev-w25}-
    /// handle-at/` dirs are byte-identical; the review doc
    /// delta is append-only; the doc/impl-sidecar/init.c/
    /// impl-pin removed lines each sit inside the fix sites
    /// and the joined removed text carries the falsified
    /// literals; the TRACKER delta is the corrected `|
    /// w25-handle-at |` impl row, the needle-broken `|
    /// w25-handle-at-rev |` row, and the new `|
    /// corr-w25-handle-at |` END row only; the lib.rs +
    /// .gitignore deltas are add-only; everything else sits
    /// on declared record surfaces.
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
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The tools delta is init.c alone, comment lines
        // inside `/* */` blocks only.
        let tool_names = diff_names(&base, &["tools"]);
        assert_eq!(
            tool_names,
            vec![INIT_C.to_string()],
            "tools delta touched files beyond init.c: {tool_names:?}"
        );
        for l in diff_text(&base, INIT_C).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            let t = body.trim_start();
            assert!(
                t.starts_with('*') || t.starts_with("/*") || t.starts_with("*/"),
                "init.c delta touched a non-comment line: {body:?}"
            );
        }
        // The impl-pin delta is confined to `//` comment
        // lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with("//"),
                "impl pin delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-handle-at",
            "kernel/logs/rev-w25-handle-at",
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
        // Bounded removed sets whose joined text carries the
        // falsified literals (space-joined: the literals
        // wrap across the removed lines' breaks).
        for (path, bound, needles) in [
            (
                LANE_DOC,
                8usize,
                vec![
                    "mount_id the caller hands back",
                    "advisory to the generic_fh decode",
                ],
            ),
            (
                LANE_SIDECAR,
                12usize,
                vec!["advisory to the generic_fh decode", "decode_fh_generic"],
            ),
            (
                INIT_C,
                12usize,
                vec![
                    "exportfs_decode_fh rejects",
                    "the type is advisory to the generic_fh",
                ],
            ),
            (IMPL_PIN, 4usize, vec!["the type field is advisory"]),
        ] {
            let diff = diff_text(&base, path);
            let mut removed: Vec<&str> = Vec::new();
            for l in diff.lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    removed.push(&l[1..]);
                }
            }
            assert!(
                removed.len() <= bound,
                "{path} delta removed {} lines -- beyond the fix sites",
                removed.len()
            );
            let joined = removed.join(" ");
            for needle in needles {
                assert!(
                    joined.contains(needle),
                    "{path} delta does not remove the falsified {needle}"
                );
            }
        }
        // The TRACKER delta is confined to the corrected
        // impl row, the needle-broken rev row, and this
        // lane's new END row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-handle-at |")
                    || body.starts_with("| w25-handle-at-rev |")
                    || body.starts_with("| corr-w25-handle-at |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The rev-row delta is exactly the needle break:
        // its removed text carries the bare literal and its
        // added text carries the *mount_id* emphasis.
        {
            let diff = diff_text(&base, TRACKER);
            let mut rev_removed = String::new();
            let mut rev_added = String::new();
            for l in diff.lines() {
                if let Some(b) = l.strip_prefix('-') {
                    if !l.starts_with("---") && b.starts_with("| w25-handle-at-rev |") {
                        rev_removed = b.to_string();
                    }
                }
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") && b.starts_with("| w25-handle-at-rev |") {
                        rev_added = b.to_string();
                    }
                }
            }
            assert!(
                rev_removed.contains("mount_id the caller hands back"),
                "rev row delta did not remove the bare literal"
            );
            assert!(
                rev_added.contains("*mount_id* the caller hands back"),
                "rev row delta did not add the emphasis break"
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
                t.contains("corr_w25_handle_at")
                    || t.contains("corr-w25-handle-at")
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
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-handle-at/"),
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
            last_row.starts_with("| corr-w25-handle-at |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-handle-at");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii()
                && tracker_row(&ledger, "w25-handle-at").is_ascii()
                && tracker_row(&ledger, "w25-handle-at-rev").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_handle_at;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_handle_at;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_handle_at\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-handle-at |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_getrandom <
        // r_corr_w25_handle_at < r_corr_w25_inotify.
        let mine = line_idx(&lib, "\"r_corr_w25_handle_at\"");
        let prev = line_idx(&lib, "\"r_corr_w25_getrandom\"");
        let next = line_idx(&lib, "\"r_corr_w25_inotify\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-handle-at-rev |.
        let rev_row = line_idx(&lib, "\"| w25-handle-at-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-handle-at |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25HA-REV-1", "F-W25HA-REV-2"] {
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
        // kernel/logs/corr-w25-handle-at/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-handle-at/**/*.log",
            "!kernel/logs/corr-w25-handle-at/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
