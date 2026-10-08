//! Lane `mtcore-r2-corr` — the corrective closing the
//! mtcore-r1-rev-1 findings (`docs/reviews/REVIEW-MTCORE-R1.md`,
//! verdict REVISE 0c/0M/0m/2n; branch `corr/mtcore-r2` cut from
//! `rev/mtcore-r1` `1771a6cd`). Scope is `crates/microtensor-core`'s
//! `quant/vnni.rs` (+28 LoC) + pins/docs — zero `kernel/src` bytes.
//!
//! Dispositions:
//!
//!   * R1R-MTCORE-1 (note, FIXED): `sum_i8_reference`'s doc cited
//!     `sum_i8_vnni_unchecked` — a symbol that exists nowhere. The
//!     doc now names the real hardware path:
//!     `dot_u8_i8_vnni_unchecked` evaluated with an all-ones
//!     activation vector (which IS the machine `sum_i8_reference`
//!     emulates — the same per-lane `dpbusds_lane_fold`).
//!   * R1R-MTCORE-2 (note, FIXED): `clamp_i64_to_i32`'s unreachable
//!     `try_from` Err arm fell back to a fixed `i32::MAX` — a dead
//!     wrong-sign answer if the guards ever weakened. It now falls
//!     back by sign (`< 0` → `i32::MIN`, else `i32::MAX`), and the
//!     crate test `clamp_i64_to_i32_saturates_by_sign` drives both
//!     signs (i64::MIN/MAX, ±1 past the i32 bounds, exact bounds,
//!     in-range).
//!
//! Re-aims this lane lands: `r_mtcore_r1_rev1.rs`'s two truth-binding
//! pins flip to closure pins (two `mtcore-r2-corr` markers); the
//! crate recounts in `r_mtcore_audit1.rs` (per-file census + total),
//! `r_mtcore_rev1.rs`, and `r_mtcore_r1_corr.rs` re-aim to the new
//! 18-file / 3,488-LoC truth (three markers). The crate recount is
//! now 18 files / 3,488 LoC; `stub.rs` stays 526 LoC.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mtcore-r2-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-MTCORE-R1.md";
    const CORR_MD: &str = "docs/corr/MTCORE-R2-CORRECTIVE.md";

    const R1REV_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_r1_rev1.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_audit1.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_rev1.rs";
    const R1CORR_PINS: &str = "kernel/tests/r01a-host/src/r_mtcore_r1_corr.rs";

    const VNNI: &str = "crates/microtensor-core/src/quant/vnni.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Everything below the `## U-ledger` heading.
    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ── R1R-1: the cite names a real symbol ───────────────────────

    /// The `sum_i8_reference` doc names `dot_u8_i8_vnni_unchecked`
    /// with the all-ones-activation qualification; the phantom
    /// `sum_i8_vnni_unchecked` cite is gone file-wide.
    #[test]
    fn r1r1_doc_cite_is_real() {
        let v = read_anchor(VNNI);
        assert!(
            !v.contains("sum_i8_vnni_unchecked"),
            "R1R-1 reopened: phantom cite back in vnni.rs"
        );
        let vf = flat(&v);
        for needle in [
            "identicalto`dot_u8_i8_vnni_unchecked`",
            "evaluatedwithanall-onesactivationvector",
        ] {
            assert!(vf.contains(needle), "R1R-1 anchor gone: `{needle}`");
        }
    }

    // ── R1R-2: the Err arm fails by sign ──────────────────────────

    /// `clamp_i64_to_i32`'s unreachable Err arm is now sign-correct
    /// (`unwrap_or_else` selecting `i32::MIN` for negatives,
    /// `i32::MAX` for positives) and the both-signs probe test is
    /// pinned in-file.
    #[test]
    fn r1r2_err_arm_sign_correct() {
        let raw = read_anchor(VNNI);
        let leg = raw
            .split("fn clamp_i64_to_i32")
            .nth(1)
            .expect("clamp_i64_to_i32 gone");
        let leg = &leg[..leg.find("pub fn").expect("clamp leg unterminated")];
        let code = flat(leg);
        for needle in [
            "ifvalue>i64::from(i32::MAX){i32::MAX}",
            "elseifvalue<i64::from(i32::MIN){i32::MIN}",
            "i32::try_from(value).unwrap_or_else(|_|{ifvalue<0{i32::MIN}else{i32::MAX}})",
        ] {
            assert!(code.contains(needle), "R1R-2 anchor gone: `{needle}`");
        }
        assert!(
            !code.contains("unwrap_or(i32::MAX)"),
            "R1R-2 reopened: fixed-MAX Err arm returned"
        );
        for needle in [
            "fn clamp_i64_to_i32_saturates_by_sign(",
            "(i64::MIN, i32::MIN)",
            "(i64::MAX, i32::MAX)",
        ] {
            assert!(raw.contains(needle), "R1R-2 probe anchor gone: `{needle}`");
        }
    }

    /// The corrective report exists and binds the two findings.
    #[test]
    fn report_shape() {
        let doc = read_anchor(CORR_MD);
        for needle in [
            "MTCORE-R2 Corrective",
            "findings-closed",
            "R1R-MTCORE-1",
            "R1R-MTCORE-2",
            "corr/mtcore-r2",
            "1771a6cd",
            "3,488",
        ] {
            assert!(doc.contains(needle), "report anchor gone: `{needle}`");
        }
        // The review report is untouched history — the phantom cite
        // string still appears there (as the filed defect).
        let rev = read_anchor(REVIEW_MD);
        assert!(
            rev.contains("sum_i8_vnni_unchecked"),
            "review report lost the filed-defect text"
        );
    }

    // ── lane bookkeeping ──────────────────────────────────────────

    /// `| mtcore-r2-corr |` is the last `|` row of `## U-ledger`
    /// (or a successor's) — and when it is ours, its cells carry the
    /// lane artifacts.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| mtcore-r2-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| mtcore-r2-corr |`"
        );
        if let Some(own) = ledger.lines().find(|l| l.starts_with("| mtcore-r2-corr |")) {
            for cell in [
                "corr/mtcore-r2",
                "mtcore-r2-corr:",
                "docs/corr/MTCORE-R2-CORRECTIVE.md",
                "r_mtcore_r2_corr",
                "mtcore-r2-corr.cmd.txt",
            ] {
                assert!(
                    own.contains(cell),
                    "| mtcore-r2-corr | row missing `{cell}`"
                );
            }
        }
    }

    /// `pub mod r_mtcore_r2_corr;` is lib.rs's LAST mod decl (or a
    /// successor's), and it is declared exactly once.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mtcore_r2_corr;" || crate::successor_admits(last.trim()),
            "the last lib.rs mod is not r_mtcore_r2_corr or a successor (found: {last})"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_mtcore_r2_corr;")
                .count(),
            1,
            "r_mtcore_r2_corr declared more than once"
        );
    }

    /// The sidecar exists at the convention path and carries the run
    /// fields the ledger row advertises.
    #[test]
    fn sidecar_present_with_fields() {
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: 1771a6cd",
            "BRANCH: corr/mtcore-r2",
            "COMMITS:",
            "SCOPE: crates/microtensor-core",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// The lane is registered in `successor_admits`:
    /// `"r_mtcore_r2_corr"` sits inside MODS sorted between
    /// `"r_mtcore_r1_rev1"` and `"r_mtcore_rev1"`, and
    /// `"| mtcore-r2-corr |"` inside ROWS sorted between
    /// `"| mtcore-r1-rev-1 |"` and `"| mtcore-rev-1 |"`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = flat(&read_anchor(LIB_RS));
        let prev = lib
            .find("\"r_mtcore_r1_rev1\",")
            .expect("MODS r1_rev1 missing");
        let mine = lib
            .find("\"r_mtcore_r2_corr\",")
            .expect("MODS r_mtcore_r2_corr missing");
        let next = lib.find("\"r_mtcore_rev1\",").expect("MODS rev1 missing");
        assert!(
            prev < mine && mine < next,
            "MODS insert not sorted between r_mtcore_r1_rev1 and r_mtcore_rev1"
        );
        let prev_row = lib
            .find("\"|mtcore-r1-rev-1|\",")
            .expect("ROWS mtcore-r1-rev-1 missing");
        let my_row = lib
            .find("\"|mtcore-r2-corr|\",")
            .expect("ROWS mtcore-r2-corr missing");
        let next_row = lib
            .find("\"|mtcore-rev-1|\",")
            .expect("ROWS mtcore-rev-1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted between | mtcore-r1-rev-1 | and | mtcore-rev-1 |"
        );
    }

    /// Every re-aim this lane touched carries its marker: two
    /// `mtcore-r2-corr)` sites in `r_mtcore_r1_rev1.rs` (the two
    /// converted truth-binding pins) plus one recount marker in each
    /// of `r_mtcore_audit1.rs`, `r_mtcore_rev1.rs`,
    /// `r_mtcore_r1_corr.rs`.
    #[test]
    fn re_aims_marked() {
        for (path, want) in [
            (R1REV_PINS, 2usize),
            (AUDIT_PINS, 1usize),
            (REV1_PINS, 1usize),
            (R1CORR_PINS, 1usize),
        ] {
            let src = read_anchor(path);
            assert_eq!(
                count(&src, "mtcore-r2-corr)"),
                want,
                "{path} missing an mtcore-r2-corr re-aim marker"
            );
        }
    }

    /// The crate recount after this lane: 18 sources / 3,488 lines
    /// under `crates/microtensor-core/src` (vnni +28 vs the reviewed
    /// tree). `stub.rs` is untouched at 526 LoC; kernel/src recount
    /// pins (owned by earlier lanes) stay true — zero kernel/src
    /// bytes moved.
    #[test]
    fn mtcore_src_recount() {
        let root = repo_root().join("crates/microtensor-core/src");
        let (mut files, mut loc) = (0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("mtcore src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        assert_eq!(
            (files, loc),
            (18, 3_488),
            "microtensor-core recount drifted — re-derive if crates/ moved"
        );
    }
}
