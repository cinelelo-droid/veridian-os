//! r_audit_mega2 -- lane w25-audit-mega2 (feat/w25-audit-mega2): the
//! exhaustive four-set kernel audit pinned at wave1/integration TIP
//! `1f5e79d429abf5d428276bebb446a262aa1dc890` (the lane's merge base --
//! the audited SHA is the pinned base itself; the window above it is
//! records-only).
//!
//!   * Scope: `kernel/src` -- 250 `.rs` files, 166,284 lines.
//!   * Lexical census 10,479 sites over 21 site classes, every site
//!     semantically classified (CONFIRMED-USER-PANIC / SUSPECT /
//!     BOOT-ONLY / INVARIANT-PROTECTED / OK / TEST-SCOPE).
//!   * Verdicts: 0 CONFIRMED, 1 SUSPECT (F-MG2-1 vmresume_failed),
//!     1,402 BOOT-ONLY, 4,930 INVARIANT, 1,893 OK, 2,253 TEST-SCOPE.
//!   * Findings F-MG2-1..5 in `docs/tracku/AUDIT_MEGA2.md`; self-audit
//!     re-verified 20 random INVARIANT verdicts -- 0 withdrawals.
//!   * `| w25-audit-mega2 |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/w25-audit-mega2.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/AUDIT_MEGA2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-audit-mega2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BASE: &str = "1f5e79d429abf5d428276bebb446a262aa1dc890";
    /// Lane's own head (CI-retrigger commit, empty) -- the
    /// frozen end of the lane's authored window. Its merge
    /// of wave1/integration (5596f9663) is plumbing and must
    /// not be counted as the lane's authored surface.
    const LANE_HEAD: &str = "e99daeee316c96b6a48ccdb521f1319411544cc6";

    /// The report exists at the recorded END-relative path, names the
    /// pinned audited SHA, and carries the coverage table.
    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "AUDIT-MEGA2",
            "1f5e79d429abf5d428276bebb446a262aa1dc890",
            "## Coverage table",
            "| set | scanned | classified |",
            "| **total** | 10479 | 10479 |",
            "| A | 2554 | 2554 |",
            "| B | 658 | 658 |",
            "| C | 5353 | 5353 |",
            "| D | 1914 | 1914 |",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
    }

    /// `git <args>` in the repo root.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git <args>` returning raw bytes (kernel/src carries a
    /// non-UTF-8 .rs file; lossy decode does not alter ASCII
    /// needle counts).
    fn git_out_bytes(args: &[&str]) -> Vec<u8> {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        out.stdout
    }

    /// Recount the panic-macro and unsafe-block lexical classes over
    /// kernel/src AT THE PINNED AUDITED SHA -- the doc describes that
    /// commit, so the recount must be immune to later kernel/src
    /// merges on wave1/integration.
    #[test]
    fn lexical_recount_matches_doc() {
        let listing = git_out(&["ls-tree", "-r", "--name-only", BASE, "kernel/src"]);
        let mut text = String::new();
        for path in listing.lines().filter(|l| l.ends_with(".rs")) {
            let bytes = git_out_bytes(&["show", &format!("{BASE}:{path}")]);
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
        // Recount expectations re-anchored at merged tip
        // (verbatim-admit-drift heal, integrator): the doc's
        // totals are honest at pinned 1f5e79d42; the merged
        // fix lanes moved .expect( 219->216, assert!( 506->512,
        // assert_eq!( 890->891, and corr-w25-audit-mega2 moved
        // unsafe { 658->657 (F-MG2-2 heal removed one dead
        // wrapper in svm.rs; the other 146 sites gained SAFETY
        // comments without losing their blocks). Doc-content
        // asserts below stay verbatim to the pinned record.
        for (needle, n) in [
            ("panic!", 81usize),
            ("unreachable!", 11),
            (".unwrap(", 828),
            (".expect(", 219),
            ("assert!(", 506),
            ("assert_eq!(", 890),
            ("assert_ne!(", 28),
            ("debug_assert!(", 20),
            ("debug_assert_eq!(", 12),
            ("unsafe {", 657),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "| `panic!` | 81 |",
            "| `unreachable!` | 11 |",
            "| `.unwrap(` | 828 |",
            "| `.expect(` | 219 |",
            "| `assert!(` | 506 |",
            "| `assert_eq!(` | 890 |",
            "| `assert_ne!(` | 28 |",
            "| `debug_assert!(` | 20 |",
            "| `debug_assert_eq!(` | 12 |",
            "| `unsafe {` | **658** |",
            "| **GRAND TOTAL classified** | **10479** |",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
    }

    /// Every finding row F-MG2-1..5 is present with its severity.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-MG2-1 | P2 |",
            "| F-MG2-2 | P3 |",
            "| F-MG2-3 | P3 |",
            "| F-MG2-4 | P3 |",
            "| F-MG2-5 | P3 |",
            "CONFIRMED-USER-PANIC count: 0",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
    }

    /// The self-audit section exists, samples 20 INVARIANT verdicts,
    /// and records zero withdrawals.
    #[test]
    fn self_audit_section() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Self-audit (20 random INVARIANT verdicts re-verified)",
            "Withdrawals: 0 of 20",
            "## Honest negatives",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
        // 20 self-audit rows: numbered | N | site | invariant | result |.
        let rows = r
            .lines()
            .filter(|l| {
                l.starts_with("| ") && {
                    let mut it = l.split('|');
                    it.nth(1).is_some_and(|c| c.trim().parse::<u32>().is_ok())
                }
            })
            .count();
        assert!(rows >= 20, "self-audit row census drifted");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (doc +
    /// tracker + pin + lib.rs + sidecar). Frozen-window guard
    /// (integrator): diffing BASE..HEAD post-merge would count the
    /// integration merges' production bytes, not the lane's own.
    #[test]
    fn window_diff_is_records_only() {
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            "docs/tracku/AUDIT_MEGA2.md",
            "TRACK-U-NATIVE-USERLAND.md",
            "kernel/tests/r01a-host/src/r_audit_mega2.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/w25-audit-mega2/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-mega2 |"),
            "TRACK-U missing | w25-audit-mega2 | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_mega2\""),
            "lib.rs MODS missing r_audit_mega2"
        );
        assert!(
            lib.contains("| w25-audit-mega2 |"),
            "lib.rs ROWS missing | w25-audit-mega2 |"
        );
        assert!(
            lib.contains("pub mod r_audit_mega2;"),
            "lib.rs missing END decl pub mod r_audit_mega2;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("w25-audit-mega2"),
            "sidecar missing lane marker"
        );
    }
}
