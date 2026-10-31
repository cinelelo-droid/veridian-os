//! CORRECTIVE leg -- lane `corr-w24-blk-persist-verify` closing
//! the lone finding of the hostile review
//! `rev-w24-blk-persist-verify` (verdict SOUND -- 0c/0M/0m/1n,
//! report `docs/reviews/REVIEW-W24-BLK-PERSIST-VERIFY.md`). The
//! `defect_*_w24bpv_rev*` pin in
//! kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs
//! asserts the corrected state and flips green on this tree
//! with zero edits to the review file and zero edits to the
//! review doc's findings (append-only corrective addendum).
//! F-W24BPV-REV-1 is a record correction on the impl lane
//! doc's `imgdelta=1` bullet
//! (`docs/tracku/W24_BLK_PERSIST_VERIFY.md`): imgdelta's
//! compare is window-scoped -- `pread(/disk.img, ibuf,
//! PROBE_LEN, PROBE_SEC*512)` memcmp'd against the live vda
//! window `rbuf` at the same offset covers PROBE_LEN 4096 = 8
//! sectors at PROBE_SEC 16 -- sectors 0x10..0x17 only. The
//! bullet's "(the 9 written sectors)" over-credited the
//! compare by one sector: the ninth written sector is the
//! 0x18 `W22GEN` ledger, proven by the `att` read-back
//! (`first=57323247454e0100`, gen=1) and the host `w22 img wb
//! sec=0x18` dump, not by imgdelta. The bullet now scopes the
//! detection to the probe window's eight written sectors and
//! names the ledger sector's separate proof. Zero
//! kernel/src/shared/init/tools/vmm_smoke bytes.
//!
//! No corrective carrier re-run is owed: the bytes the
//! finding cites are already on the committed carrier -- the
//! review itself re-derived them there -- so the committed
//! carrier stays the runtime evidence under the frozen pins,
//! and the fix's obligation is re-derived host-side below
//! (the compare's scope re-parsed off `w22-blk-init.c`, the
//! carrier's `att`/`imgdelta`/`wb` lines re-asserted in
//! order, and the corrected bullet re-read for the scoped
//! attribution).
//!
//! Closures (re-derived live, not just grepped):
//!  F-W24BPV-REV-1 (n) -- the imgdelta bullet now scopes the
//!      detection to the probe window's 8 sectors
//!      (0x10..0x17) and names the ninth written sector's
//!      separate proof (the `att` read-back + the host `w22
//!      img wb sec=0x18` dump); "(the 9 written sectors)" is
//!      gone doc-wide.
//!
//! Corr doc `docs/tracku/CORR_W24_BLK_PERSIST_VERIFY.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w24-blk-persist-verify.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_blk_persist_verify.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-BLK-PERSIST-VERIFY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_BLK_PERSIST_VERIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-blk-persist-verify.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_BLK_PERSIST_VERIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-blk-persist-verify.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const INIT_C: &str = "tools/linux-guest/src/w22-blk-init.c";
    const CARRIER_LOG: &str =
        "kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-blk-persist-verify";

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

    /// Whitespace-flattened view of a doc (line wraps are not
    /// load-bearing).
    fn flat(rel: &str) -> String {
        read_anchor(rel)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The `imgdelta` bullet's own text: from its `- ` marker
    /// to the next bullet/heading.
    fn imgdelta_bullet(doc: &str) -> &str {
        let at = doc.find("- `imgdelta=1`").expect("imgdelta bullet lost");
        let rest = &doc[at..];
        let end = rest[1..]
            .find("\n- ")
            .or_else(|| rest[1..].find("\n## "))
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    // === F-W24BPV-REV-1: the imgdelta bullet scopes the
    //     detection to the probe window ===

    /// Re-derived: the compare is window-scoped. `w22-blk-init.c`
    /// reads `PROBE_LEN` (4096 = 8 sectors) off `/disk.img` at
    /// `PROBE_SEC` (16) and memcmps against the live vda window
    /// `rbuf` read at the same offset -- it can only observe
    /// sectors 0x10..0x17. Boot-1's writes are the 8-sector
    /// `wbuf` window (`wr sec=16 n=4096`) plus the 1-sector
    /// `W22GEN` ledger (`wratt sec=24`); the ninth written
    /// sector sits outside imgdelta's window and is proven by
    /// the `att` read-back + the host `w22 img wb sec=0x18`
    /// dump. The corrected bullet scopes the detection to the
    /// probe window and names that separate proof; "(the 9
    /// written sectors)" is gone doc-wide.
    #[test]
    fn corr_rev1_imgdelta_scopes_probe_window() {
        // The compare's real scope, re-parsed off the source.
        let init = read_anchor(INIT_C);
        assert!(init.contains("#define PROBE_LEN 4096"));
        assert!(init.contains("#define PROBE_SEC 16"));
        assert!(init.contains("#define ATTEMPT_SEC 24"));
        // rbuf is the live vda window at PROBE_SEC; ibuf is the
        // pristine image window at the same offset; the memcmp
        // covers PROBE_LEN only.
        assert!(init.contains("pread(fd, rbuf, PROBE_LEN"));
        assert!(init.contains("pread(f, ibuf, PROBE_LEN"));
        assert!(init.contains("memcmp(ibuf, rbuf, PROBE_LEN)"));
        // The boot-1 writes: the 8-sector window + the 1-sector
        // ledger -- 9 written sectors, 8 inside the compare.
        assert!(init.contains("pwrite(fd, wbuf, PROBE_LEN"));
        assert!(init.contains("pwrite(fd, abuf, 512"));
        // The carrier carries the lines the finding cites, in
        // order: persist verdict -> imgdelta -> the ledger's
        // separate proofs (att read-back on the wire; the host
        // wb dump + census at teardown).
        let log = read_anchor(CARRIER_LOG);
        let persist = log
            .find("w22 blkinit boot=2 persist=1")
            .expect("persist verdict lost");
        let delta = log
            .find("w22 blkinit imgdelta=1")
            .expect("imgdelta line lost");
        assert!(persist < delta, "imgdelta/persist order drifted");
        assert!(
            log.contains("att sec=24 rc=512 first=57323247454e0100 att=1"),
            "the att read-back proving the 0x18 ledger lost"
        );
        assert!(
            log.contains("w22 img wb sec=0x18 57323247454e0100"),
            "the host wb dump of the 0x18 ledger lost"
        );
        assert!(
            log.contains("w22 img delta_sectors=9 dumped=9"),
            "the nine-sector host census lost"
        );
        // FIXED surface: the bullet scopes the detection to
        // the probe window's eight written sectors and names
        // the ninth sector's separate proof; the "(the 9
        // written sectors)" attribution is gone doc-wide.
        let doc = read_anchor(LANE_DOC);
        let bullet = imgdelta_bullet(&doc);
        assert!(
            bullet.contains("probe window")
                || bullet.contains("window-scoped")
                || bullet.contains("8-sector")
                || bullet.contains("8 sectors"),
            "imgdelta bullet never scoped the compare"
        );
        assert!(
            bullet.contains("att") && bullet.contains("sec=0x18"),
            "imgdelta bullet lost the ledger sector's proof"
        );
        let f = flat(LANE_DOC);
        assert!(f.contains("imgdelta"), "imgdelta bullet lost");
        assert!(
            !f.contains("the 9 written sectors"),
            "imgdelta still credited with all nine written sectors"
        );
    }

    // === defect pins + addendum ===

    /// The `defect_*_w24bpv_rev*` pin is present verbatim in
    /// the frozen review file, the finding id is named in the
    /// review doc, and the corrective addendum closes exactly
    /// the one finding.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("defect_n_w24bpv_rev1_imgdelta_nine_sector_scope"),
            "defect pin absent from the frozen review file"
        );
        assert!(
            doc.contains("F-W24BPV-REV-1"),
            "finding F-W24BPV-REV-1 absent from review doc"
        );
        let addendum = doc
            .split("## Corrective addendum (corr-w24-blk-persist-verify)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            1,
            "addendum must close exactly the one finding"
        );
    }

    // === scope ===

    /// Record correction only: the lane's delta vs the
    /// integration base carries zero `kernel/src`/`shared`/
    /// `init`/`libveridian`/`tools`/`vmm_smoke/src` bytes, and
    /// the frozen review pin file carries zero bytes in the
    /// delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, the corrected lane doc/sidecar,
    /// and this lane's sidecar. No .gitignore negation this
    /// lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-blk-persist-verify |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-blk-persist-verify |"));
        assert!(
            tracker_row(&ledger, "w24-blk-persist-verify").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_blk_persist_verify;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_blk_persist_verify;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w24_blk_persist_verify\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w24-blk-persist-verify |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("F-W24BPV-REV-1"),
            "corr doc missing F-W24BPV-REV-1"
        );
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
