//! CORRECTIVE leg -- lane `corr-w15-blk-mount` closing all five
//! findings of the hostile review `rev-w15-blk-mount`
//! (verdict REVISE -- 0c/0M/0m/5n,
//! `docs/reviews/REVIEW_W15_BLK_MOUNT.md`). Branched off the
//! review head `df2188721` and fused with the
//! `wave1/integration` tip `f252f4e15` (union-merge; the rev
//! head was already merged, the fuse brought the w15-net-bind
//! impl/rev rows in ahead).
//!
//!   * F-W15BM-REV-1 (n): `w15_blk_line_hit` matches only
//!     bounded forms -- `virtio_blk`, `virtio-pci`, and the
//!     `vda` family as `vda:`/`vda1`/`/dev/vda`; the
//!     enumeration-ordered `virtioN` names are gone entirely
//!     (they cannot attribute a line to the blk function).
//!   * F-W15BM-REV-2 (n): the lane doc states the guest-owned
//!     attribution (guest-kernel-text RIPs, the type-1 sanity
//!     signature, the guest's own `PCI: Using configuration
//!     type 1` print) instead of hedging.
//!   * F-W15BM-REV-3 (n): `resets` is scoped to observed
//!     transitions into 0 in the lane doc + ADR -- a
//!     write-0-at-0 (including a first-write reset) is
//!     invisible to the census, indistinguishable from
//!     untouched.
//!   * F-W15BM-REV-4 (n): the impl sidecar states the gating
//!     asymmetry -- sibling census lines print unconditionally
//!     (presence feeds only `q_live`); `w15 blk:` is elided
//!     when the device is absent.
//!   * F-W15BM-REV-5 (n): the lane doc's section-2 excerpt
//!     block shows the run-end census in the committed log's
//!     own order (`w14 done: q_live` -> `w15 blk:` -> `w14 blk
//!     done:`).
//!
//! `defect_*_w15bm_rev*` pins flip green via the artifact
//! fixes -- zero edits to the review file's defect tests or
//! the review doc's findings (a corrective addendum marks
//! each CLOSED). Lane doc `docs/tracku/W15_BLK_MOUNT_CORR.md`;
//! sidecar
//! `kernel/logs/solo-integration/corr-w15-blk-mount.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W15_BLK_MOUNT.md";
    const LANE_DOC: &str = "docs/tracku/W15_BLK_MOUNT.md";
    const CORR_DOC: &str = "docs/tracku/W15_BLK_MOUNT_CORR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-blk-mount.cmd.txt";
    const KLOG: &str = "kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_BLK_MOUNT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-blk-mount.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_blk_mount.rs";

    // === F-W15BM-REV-1 (n): the token set is bounded ===

    /// Re-derive the instrument's behavior from its committed
    /// source: pull every `line.contains("...")` literal out of
    /// `w15_blk_line_hit`'s body and drive candidate guest
    /// lines through the extracted token set. The bounded
    /// forms hit real blk-bind evidence; the defect's false
    /// positives (drvdata, `*vda*` paths, virtio10+) must miss.
    #[test]
    fn corr_rev1_vlines_tokens_bounded() {
        let leg = read_anchor(LEG_RS);
        let f = leg.find("fn w15_blk_line_hit").expect("the census fn");
        let end = leg[f..].find("\n}").map(|e| f + e).unwrap();
        let body = &leg[f..end];
        let mut toks: Vec<&str> = Vec::new();
        let mut rest = body;
        while let Some(i) = rest.find("line.contains(\"") {
            let after = &rest[i + "line.contains(\"".len()..];
            let stop = after.find('"').expect("token close");
            toks.push(&after[..stop]);
            rest = &after[stop..];
        }
        assert!(toks.len() >= 3, "bounded token set extracted");
        for bad in ["vda", "virtio0", "virtio1", "virtio2"] {
            assert!(
                !toks.iter().any(|t| *t == bad),
                "unbounded token still present: {bad}"
            );
        }
        for need in ["vda:", "vda1", "/dev/vda"] {
            assert!(
                toks.iter().any(|t| *t == need),
                "bounded form missing: {need}"
            );
        }
        let hit = |line: &str| toks.iter().any(|t| line.contains(t));
        for line in [
            "virtio_blk virtio1: [vda] 32768 512-byte logical blocks",
            "virtio-pci 0000:00:04.0: enabling device (0000 -> 0003)",
            " vda: vda1",
            "EXT4-fs (vda1): mounted filesystem with ordered data mode",
            "mount: mounting /dev/vda1 on /root failed",
        ] {
            assert!(hit(line), "real bind evidence missed: {line}");
        }
        for line in [
            "drvdata: no such property on the platform device",
            "br-lan: port 2(vda-side note) entered forwarding",
            "virtio10: features ok",
            "virtio21: virtio_console device probe",
            "/run/media/vdab/partition index",
        ] {
            assert!(!hit(line), "non-evidence line hit: {line}");
        }
    }

    // === F-W15BM-REV-2 (n): attribution stated, not hedged ===

    /// The attribution is re-derived from the committed log
    /// itself (every conf1-door exit is guest kernel text; the
    /// type-1 print is the guest's own), then the lane doc is
    /// required to carry that provenance and drop the hedge.
    #[test]
    fn corr_rev2_ovmf_attribution_stated() {
        let log = read_anchor(KLOG);
        let mut conf1 = 0usize;
        for line in log.lines() {
            if line.contains("qual=0xcf") {
                conf1 += 1;
                assert!(
                    line.contains("rip=0xffffffff8"),
                    "conf1 exit at non-guest-text RIP: {line}"
                );
            }
        }
        assert_eq!(conf1, 109, "conf1 exit count drifted");
        assert!(
            log.contains("PCI: Using configuration type 1 for base access"),
            "the guest's own type-1 print"
        );
        let doc = read_anchor(LANE_DOC)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !doc.contains("OVMF preboot or"),
            "the hedge is resolved -- state the attribution"
        );
        for needle in [
            "rip=0xffffffff8",
            "pci_check_type1",
            "pci_direct",
            "PCI: Using configuration type 1 for base access",
            "109/109",
        ] {
            assert!(doc.contains(needle), "doc missing attribution {needle}");
        }
    }

    // === F-W15BM-REV-3 (n): resets visibility scoped ===

    /// The poll's counting semantics re-derived from source --
    /// `c.resets += 1` sits inside the transition guard's zero
    /// arm, before the `c.last` latch -- and mirrored on
    /// synthesized status streams (a write-0-at-0 yields no
    /// count; a nonzero->0 transition yields one). The lane
    /// doc + ADR carry the scoped phrasing, the overclaims
    /// gone.
    #[test]
    fn corr_rev3_resets_visibility_scoped() {
        let leg = read_anchor(LEG_RS);
        let f = leg.find("fn w15_blk_bind_poll").expect("the poll fn");
        let end = leg[f..].find("\n}").map(|e| f + e).unwrap();
        let body = &leg[f..end];
        let guard = body.find("if st != c.last {").expect("transition guard");
        let zarm = body.find("if st == 0 {").expect("zero arm");
        let inc = body.find("c.resets += 1;").expect("resets increment");
        let latch = body.find("c.last = st;").expect("last latch");
        assert!(
            guard < zarm && zarm < inc && inc < latch,
            "resets counts only transitions into 0, before the latch"
        );
        // Mirror the committed poll semantics on synthesized
        // streams: write-0-at-0 produces no transition (and no
        // reset count); a nonzero->0 transition counts once.
        let sim = |seq: &[u8]| -> (u64, u64) {
            let (mut last, mut trans, mut resets) = (0u8, 0u64, 0u64);
            for &st in seq {
                if st != last {
                    trans += 1;
                    if st == 0 {
                        resets += 1;
                    }
                    last = st;
                }
            }
            (trans, resets)
        };
        assert_eq!(sim(&[0, 0, 0]), (0, 0), "write-0-at-0 invisible");
        assert_eq!(sim(&[3, 0]), (2, 1), "3->0 counts once");
        assert_eq!(sim(&[3, 0, 0, 7, 0]), (4, 2), "each ->0 counts");
        for (path, bad) in [(LANE_DOC, "reset writes"), (ADR, "write-to-zero")] {
            assert!(
                !read_anchor(path).contains(bad),
                "{path} still carries the overclaim {bad}"
            );
        }
        for path in [LANE_DOC, ADR] {
            let s = read_anchor(path);
            assert!(
                s.contains("transitions into 0"),
                "{path} missing the scoped phrasing"
            );
            assert!(
                s.contains("invisible"),
                "{path} missing the invisible-case scope"
            );
        }
    }

    // === F-W15BM-REV-4 (n): the gating asymmetry is stated ===

    /// The sidecar states the asymmetry, and the claim itself
    /// is re-derived from the leg: every `w15_blk_bind_print`
    /// call's immediately preceding code line is
    /// `if w11_present {`; every sibling census print
    /// (`w14_census_print`, `w14_msix_done`) is NOT inside such
    /// a guard -- presence reaches the sibling only as the
    /// `q_live` argument.
    #[test]
    fn corr_rev4_sibling_gating_asymmetry() {
        let sidecar = read_anchor(SIDECAR_IMPL);
        assert!(
            !sidecar.contains("like the sibling"),
            "the parity misdescription is gone"
        );
        for needle in ["elided entirely", "only the `q_live` field"] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing asymmetry {needle}"
            );
        }
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let prev_code = |idx: usize| -> String {
            let mut j = idx;
            while j > 0 {
                j -= 1;
                let t = lines[j].trim();
                if !t.is_empty() && !t.starts_with("//") {
                    return t.to_string();
                }
            }
            String::new()
        };
        for (i, l) in lines.iter().enumerate() {
            if l.contains("w15_blk_bind_print(&w11_blk, &w15_blk_bind);") {
                assert_eq!(
                    prev_code(i),
                    "if w11_present {",
                    "w15 blk print must sit directly under the presence guard"
                );
            }
        }
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if t.starts_with("w14_census_print(") || t.starts_with("w14_msix_done(") {
                assert_ne!(
                    prev_code(i),
                    "if w11_present {",
                    "sibling census line is unconditional: {t}"
                );
            }
            if t.starts_with("w14_census_print(") {
                assert!(
                    t.contains("w11_present"),
                    "presence reaches the sibling only as the q_live arg"
                );
            }
        }
    }

    // === F-W15BM-REV-5 (n): the excerpt follows log order ===

    /// The lane doc's section-2 excerpt block is re-checked
    /// against the committed log's own byte order: every
    /// excerpted `[vmm_smoke]` line must appear verbatim and in
    /// strictly increasing position -- an excerpt in log order.
    #[test]
    fn corr_rev5_excerpt_log_order() {
        let doc = read_anchor(LANE_DOC);
        let block = doc
            .split("```")
            .find(|b| b.contains("w13 pci done") && b.contains("w15 blk:"))
            .expect("the section-2 excerpt block");
        let log = read_anchor(KLOG);
        let mut cursor = 0usize;
        for line in block.lines().filter(|l| l.contains("[vmm_smoke]")) {
            let at = log[cursor..]
                .find(line)
                .map(|o| cursor + o)
                .unwrap_or_else(|| panic!("excerpt line not in log: {line}"));
            cursor = at + line.len();
        }
        let q = block.find("w14 done: q_live").expect("q_live line");
        let b15 = block.find("w15 blk:").expect("w15 blk line");
        let b14 = block.find("w14 blk done:").expect("w14 blk done line");
        assert!(q < b15 && b15 < b14, "excerpt in log order");
    }

    // === defect pins verbatim ===

    /// The review file's five defect pins assert the correct
    /// state and flip green only through this lane's fixes --
    /// the pin names exist verbatim, zero edits; the review
    /// doc's findings stay byte-stable and the corrective
    /// addendum marks each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_n_w15bm_rev1_vlines_tokens_bounded",
            "defect_n_w15bm_rev2_ovmf_hedge_resolved",
            "defect_n_w15bm_rev3_resets_visibility_scoped",
            "defect_n_w15bm_rev4_sibling_gating_parity",
            "defect_n_w15bm_rev5_excerpt_log_order",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W15BM-REV-{n}")),
                "missing finding F-W15BM-REV-{n}"
            );
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-blk-mount |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-blk-mount |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_blk_mount;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_blk_mount;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w15_blk_mount\""), "MODS admit");
        assert!(lib.contains("\"| corr-w15-blk-mount |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W15BM-REV-{n}")),
                "corr doc missing F-W15BM-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
