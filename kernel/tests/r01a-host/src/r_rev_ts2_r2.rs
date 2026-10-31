//! r_rev_ts2_r2 — lane `rev/tcg-smoke-2-r2`: hostile review of the
//! merged `corr/tcg-smoke-2-r2` corrective (merge `ed4625db` on
//! `hoplite/parion-f1e092d0`, lane squash `578f9696`, re-aim commits
//! `f89ee7c2` + `c0bd5d2f`; pins `r_ts2_r2_corr.rs`, re-derived
//! `r_rev_ts2_r1.rs` + `r_tcg_smoke2_r1.rs`, gate
//! `tools/check-boot-smoke.sh`, wire evidence
//! `kernel/logs/solo-integration/tcg-smoke-2-r2.serial.log` +
//! `tcg-smoke-2-r2.cmd.txt`). Report of record:
//! `docs/audits/REV-TCG-SMOKE-2-R2.md`. Merge fidelity verified:
//! `git diff 578f9696 ed4625db` on the lane-touched files is empty.
//!
//! Verdict SOUND — `0c/0M/2m/4n`. All four attack axes verified at
//! mechanism level:
//!
//!   * m-TS2R1-1 VERIFIED closed — `sha256sum` is executed at test
//!     time over the committed log's bytes (`anchor_path`-resolved)
//!     and bound TWICE: to the hardcoded `R1_SHA` literal in
//!     `r_ts2_r2_corr` and to the r1 sidecar's `log_sha256=` row. An
//!     edited log moves the test-time digest — the literal assert
//!     cannot be satisfied by re-rolling the sidecar. Not a
//!     recomputed-vs-recomputed self-comparison.
//!   * n-TS2R1-1 VERIFIED bound — the tree-wide census reads raw
//!     bytes (`std::fs::read` + `.windows`), so the non-UTF-8
//!     `kernel/src/test.rs` (UTF-16LE) is scanned, not skipped;
//!     live recount == 1 under `census:state_live_b_literal`.
//!   * n-TS2R1-2 VERIFIED bound — `sort -u` on whole rows dedupes a
//!     re-asked `ps` before `uniq -d` on pids; verified live on
//!     synthetic rows: identical re-printed rows stay legal, a pid
//!     shared by two distinct live rows flags.
//!   * defect discrimination VERIFIED — the re-derived
//!     `r_rev_ts2_r1` defect + nit pins bind shapes absent on the
//!     `0ec1ac02` pre-merge tree (FAIL there — sidecar tails).
//!
//! Findings:
//!
//!   m-TS2R2-1 (m, re-aimed closed) — the corrective's own
//!            END-reaching pins were hatchless: `mods.last() ==
//!            "pub mod r_ts2_r2_corr;"` and
//!            `last_row.starts_with("| tcg-smoke-2-r2 |")` with no
//!            `successor_admits` hatch, against the lib.rs convention
//!            the lane itself documents ("every prior END-reaching
//!            reader carries the successor_admits hatch"). Any
//!            successor lane's landing broke both asserts. Re-aimed
//!            this lane — hatch added, marked.
//!   m-TS2R2-2 (m) — CLOSED by corr/ts2-r3: the r2 serial log's sha
//!            binding was self-consistent only (`sidecar log_sha256=
//!            == sha256sum(log)`, pinned to no fixed literal — a
//!            re-rolled log+sidecar pair passed every pin). The
//!            corrective hardcodes `R2_SHA` in the r2 corr pins and
//!            the r2 evidence pin now compares the produced log's
//!            recomputed digest against the literal (not only the
//!            sidecar); the defect pin is re-derived below to bind
//!            the repaired shape (literal in pins + log==literal +
//!            sidecar==literal).
//!   n-TS2R2-1 (n) — the tree-wide census needle is the exact literal
//!            `b" state=live`: a producer shaped `" state=live"`
//!            (str literal + as_bytes), `b"state=live"` (leading
//!            space emitted separately), a raw byte-string, assembled
//!            fragments, or a non-.rs source (asm / include_bytes! /
//!            non-ASCII-encoded text inside an .rs) evades the count.
//!            The walk also prunes any dir whose path contains
//!            `/.git` (covers `.github/`). Strictly stronger than the
//!            SHELL-scoped count it replaced; still not a semantic
//!            sole-producer bound.
//!   n-TS2R2-2 (n) — dup-pid is a union across prints: `sort -u`
//!            dedupes identical rows log-wide, so a pid RECYCLED
//!            between two successive `ps` prints (retry after a
//!            seeded domain exits and its pid is reused under another
//!            seeded name) flags a false `ps_census_dup_pid=` — a
//!            per-print check would be tighter.
//!   n-TS2R2-3 (n) — the dup bound is pid-direction only: a domain
//!            listed live twice under DISTINCT pids
//!            (`  pid 8 live registry` + `  pid 9 live registry`)
//!            passes both bounds — the name set dedupes `registry`
//!            and no pid repeats. A name-duplication bound would
//!            catch it.
//!   n-TS2R2-4 (n) — `sidecar_declared_sha` binds the FIRST
//!            parseable `log_sha256=` row only; a second conflicting
//!            row appended later is unverified (currently 1 row on
//!            each sidecar).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs";
    const REV_R1_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ts2_r1.rs";
    const R1_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_smoke2_r1.rs";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R1_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log";
    const R1_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt";
    const R2_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.serial.log";
    const R2_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.cmd.txt";
    const AUDIT: &str = "docs/audits/REV-TCG-SMOKE-2-R2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-smoke-2-r2.cmd.txt";
    /// The committed r1 log's pinned digest — a literal the corr pins
    /// hardcode, so editing the log cannot be masked by re-rolling the
    /// sidecar.
    const R1_SHA: &str =
        "5df06716f0435f6fdc2af1a44a1a6e904697c1bcc271393d32af494421bdfc7d";
    /// The committed r2 log's digest — the literal corr/ts2-r3
    /// hardcodes into the r2 corr pins, closing m-TS2R2-2: neither
    /// the log nor the sidecar can be re-rolled without a literal
    /// compare failing.
    const R2_SHA: &str =
        "157c350edf73953e823fbdaeab9a77696524dce54da146450f3c3a784068c1d8";

    /// sha256sum executed at test time over the anchor's bytes — the
    /// same honest mechanism the corr lane uses.
    fn sha256_of(path: &str) -> String {
        let out = std::process::Command::new("sha256sum")
            .arg(anchor_path(path))
            .output()
            .expect("sha256sum failed to run");
        assert!(out.status.success(), "sha256sum {path} failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .expect("sha256sum empty output")
            .to_string()
    }

    /// First parseable `log_sha256=` digest row in a sidecar — the
    /// shape both the corr pin and the re-derived defect pin use.
    fn sidecar_declared_sha(sidecar: &str) -> String {
        read_anchor(sidecar)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("log_sha256="))
            .filter_map(|v| v.split_whitespace().next())
            .find(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| panic!("no log_sha256= digest row in {sidecar}"))
            .to_string()
    }

    /// Independent byte-wise recount of the `b" state=live` literal
    /// across every .rs outside the pin harness — the same walk the
    /// corr lane pins, re-derived here so the check does not rest on
    /// the reviewed code's own counter.
    fn state_live_literal_census() -> usize {
        let mut n = 0usize;
        let mut stack = vec![repo_root()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("tree unreadable") {
                let p = e.expect("dirent").path();
                let s = p.to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    if !s.contains("/.git")
                        && !s.ends_with("/target")
                        && !s.contains("kernel/tests")
                    {
                        stack.push(p);
                    }
                } else if s.ends_with(".rs") && !s.contains("kernel/tests") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    n += bytes
                        .windows(b"b\" state=live".len())
                        .filter(|w| *w == b"b\" state=live")
                        .count();
                }
            }
        }
        n
    }

    /// m-TS2R1-1 VERIFIED closed: the sha256 check is executed at
    /// test time against the committed log's bytes and bound to a
    /// hardcoded literal — not a recomputed-vs-recomputed
    /// self-comparison, and the log cannot be edited without the pin
    /// failing.
    #[test]
    fn sound_sha_binds_committed_log() {
        let corr = read_anchor(CORR_PINS);
        // The literal is pinned in the corr pins and the compare is
        // sha256sum-over-anchor-bytes — a self-comparison would carry
        // no literal digest.
        assert!(
            corr.contains("sha256_of(R1_SERIAL)"),
            "corr pins lost the test-time sha256sum recompute"
        );
        assert!(
            corr.contains(R1_SHA),
            "corr pins lost the r1 log digest literal"
        );
        // Independent recompute at this test's run time: the committed
        // r1 log's digest IS the literal — an edited log fails here.
        assert_eq!(
            sha256_of(R1_SERIAL),
            R1_SHA,
            "committed r1 serial log digest drifted from the pinned literal"
        );
        // The r1 sidecar's declared digest binds the same value.
        assert_eq!(
            sidecar_declared_sha(R1_SIDECAR),
            R1_SHA,
            "r1 sidecar log_sha256 != pinned r1 log digest"
        );
        // The re-derived defect pin recomputes sha256sum on the
        // committed log and compares declared-vs-actual.
        let rev = read_anchor(REV_R1_PINS);
        for needle in [
            "Command::new(\"sha256sum\")",
            "anchor_path(SERIAL)",
            "declared, actual",
            "m-TS2R1-1: sidecar log_sha256 != committed r1 log digest",
        ] {
            assert!(rev.contains(needle), "defect pin lost {needle:?}");
        }
        // The content pin asserts the probe answers on the committed
        // log itself (probe answers + the seven live rows).
        let serial = read_anchor(R1_SERIAL);
        for needle in [
            "spawned bye pid=8 state=live",
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(serial.contains(needle), "r1 serial lost {needle:?}");
        }
        for row in [
            "registry",
            "virtio_blk_driver",
            "vfs_server",
            "console",
            "tmpfs",
            "shell",
            "bootcheck",
        ] {
            let suffix = format!(" live {row}");
            assert!(
                serial
                    .lines()
                    .any(|l| l.trim_end().starts_with("  pid ") && l.trim_end().ends_with(&suffix)),
                "r1 serial lost the live row for {row}"
            );
        }
    }

    /// n-TS2R1-1 VERIFIED bound: the census is byte-wise (`fs::read`
    /// + `.windows`, not `read_to_string`), so the non-UTF-8
    /// `kernel/src/test.rs` (UTF-16LE) is scanned, not skipped — and
    /// the tree-wide recount is 1, keyed in the central table.
    #[test]
    fn sound_census_bytewise_treewide() {
        let corr = read_anchor(CORR_PINS);
        for needle in ["std::fs::read(&p)", ".windows(", "kernel/src/test.rs"] {
            assert!(
                corr.contains(needle),
                "census lost the byte-wise/non-UTF-8 shape {needle:?}"
            );
        }
        // The premise is non-vacuous: kernel/src/test.rs really is
        // non-UTF-8 and inside the walk's scope (an .rs outside
        // kernel/tests), so only the byte-wise read can scan it.
        let t = std::fs::read(anchor_path("kernel/src/test.rs"))
            .expect("kernel/src/test.rs unreadable");
        assert!(
            std::str::from_utf8(&t).is_err(),
            "kernel/src/test.rs became UTF-8 — the byte-wise census \
             claim needs re-derivation"
        );
        // Independent live recount == the central-table cell.
        assert_eq!(
            state_live_literal_census(),
            1,
            "tree-wide `b\" state=live` literal census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"census:state_live_b_literal\" => \"1\""),
            "central table lost census:state_live_b_literal"
        );
        // The sole producer remains shell's spawn-ACK tail write.
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("b\" state=live").count(),
            1,
            "shell gained a second state=live literal site"
        );
        assert!(
            shell.contains("let live = b\" state=live\\r\\n\";"),
            "the sole tree-wide producer left shell/src/main.rs"
        );
        // n-TS2R2-1 residual is documented, not hidden: the bound is
        // the exact literal — evasion shapes count 0 today.
        for evasion in ["b\"state=live", "br\" state=live", "br#\""] {
            assert_eq!(
                read_anchor(SHELL).matches(evasion).count(),
                0,
                "evasion-shaped state=live producer present: {evasion:?}"
            );
        }
        let audit = read_anchor(AUDIT);
        assert!(
            audit.contains("n-TS2R2-1"),
            "audit lost the literal-shape residual note"
        );
    }

    /// n-TS2R1-2 VERIFIED bound: `sort -u` on whole rows dedupes a
    /// re-asked `ps` before `uniq -d` on pids — verified live on
    /// synthetic rows through the script's own pipeline shape.
    #[test]
    fn sound_dup_pid_distinct_rows() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "probe_ps_census_dup_pid()",
            "| sort -u | awk '{print $2}' | sort | uniq -d",
            "ps_census_dup_pid=",
            "probe_ps_census_bounded()",
            "probe_ps_census_extra)",
        ] {
            assert!(script.contains(needle), "dup-pid bound lost {needle:?}");
        }
        // Dedupe precedes pid extraction inside the function body.
        let f = script
            .find("probe_ps_census_dup_pid()")
            .expect("dup-pid fn gone");
        let dedupe = script[f..]
            .find("sort -u")
            .expect("dedupe lost");
        let extract = script[f..]
            .find("awk '{print $2}'")
            .expect("pid extraction lost");
        let dup = script[f..].find("uniq -d").expect("dup detect lost");
        assert!(
            dedupe < extract && extract < dup,
            "dup-pid pipeline must dedupe rows before uniq -d on pids"
        );
        // Live semantics through the script's own pipeline shape.
        let dup_pids = |rows: &str| -> String {
            let out = std::process::Command::new("sh")
                .arg("-c")
                .arg(
                    "printf '%s' \"$1\" | grep -aoE '  pid [0-9]+ live [^[:space:]]+' \
                     | sort -u | awk '{print $2}' | sort | uniq -d",
                )
                .arg("probe")
                .arg(rows)
                .output()
                .expect("sh failed to run");
            assert!(out.status.success(), "dup-pid pipeline failed");
            String::from_utf8_lossy(&out.stdout).to_string()
        };
        assert!(
            dup_pids("  pid 8 live bye\n  pid 8 live bye\n").is_empty(),
            "identical re-printed rows must dedupe legal (re-asked ps)"
        );
        assert_eq!(
            dup_pids("  pid 8 live bye\n  pid 8 live zed\n").trim(),
            "8",
            "a pid shared by two distinct live rows must flag"
        );
        assert!(
            dup_pids("  pid 8 live bye\n  pid 9 live bye\n").is_empty(),
            "distinct pids carrying one name pass the pid bound \
             (n-TS2R2-3 documents the name-dup residual)"
        );
        // The bound is wired into both the bounded conjunct and the
        // failure/report surfaces.
        for needle in [
            "-z \"$(probe_ps_census_dup_pid)\"",
            "ps_dup=\"$(probe_ps_census_dup_pid | paste -sd, -)\"",
            "echo \"ps_census_dup_pid=$ps_dup\" >> \"$cmd_side\"",
        ] {
            assert!(script.contains(needle), "dup-pid surface lost {needle:?}");
        }
    }

    /// The re-derived defect + nit pins discriminate on the pre-fix
    /// shape: every conjunct they bind is absent on the `0ec1ac02`
    /// pre-merge tree (verified FAIL on that worktree — sidecar
    /// tails), and the Re-aim marks are in place.
    #[test]
    fn sound_defect_pins_discriminate_prefix() {
        let rev = read_anchor(REV_R1_PINS);
        for needle in [
            "Re-aim (tcg-smoke-2-r2): defect pin re-derived",
            "Re-aim (tcg-smoke-2-r2): nit pins re-derived",
            "defect_r1_serial_evidence_unpinned",
            "l.contains(\"read_anchor(\") && l.contains(\"tcg-smoke-2-r1\")",
            "log_sha256=",
            "probe_ps_census_dup_pid()",
            "census:state_live_b_literal",
        ] {
            assert!(rev.contains(needle), "review pin lost {needle:?}");
        }
        // The reviewed lane's pin file carries its Re-aim marks.
        let corr1 = read_anchor(R1_PINS);
        assert!(
            corr1.contains("Re-aim (tcg-smoke-2-r2)"),
            "r1 pins carry no Re-aim (tcg-smoke-2-r2) mark"
        );
        // The corr pins' own defect/nit bindings stay.
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "m_ts2r1_1_serial_evidence_content_pinned",
            "n_ts2r1_1_literal_census_tree_wide",
            "n_ts2r1_2_ps_census_bounds_pids",
            "r2_serial_evidence_content_pinned",
        ] {
            assert!(corr.contains(needle), "corr pins lost {needle:?}");
        }
    }

    /// m-TS2R2-1 — the corrective's own END-reaching pins were
    /// hatchless (no `successor_admits` on the last-mod or last-row
    /// asserts) while the lib.rs convention — documented on this very
    /// lane's decl block — requires the hatch so successor lanes can
    /// land. Re-aimed closed this lane: the hatches must stay.
    #[test]
    fn reaim_corr_end_pins_carry_successor_hatch() {
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "Re-aim (rev-tcg-smoke-2-r2): m-TS2R2-1",
            "successor_admits",
            "pub mod r_ts2_r2_corr;",
            "| tcg-smoke-2-r2 |",
       ] {
            assert!(corr.contains(needle), "corr pins lost {needle:?}");
        }
        // The moved TRACK-U census cells carry this lane's marks.
        /* Re-aim (rev-ts2-r3): rows cells 421 -> 422 — the rev/ts2-r3
           lane appended its own TRACK-U END row. */
        for (path, needle) in [
            (
                "kernel/tests/r01a-host/src/r_audit_merge10.rs",
               "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge10.rs",
                "Re-aim (rev-tcg-smoke-2-r2)",
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge11.rs",
               "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge11.rs",
                "Re-aim (rev-tcg-smoke-2-r2)",
            ),
        ] {
            assert!(
                read_anchor(path).contains(needle),
                "{path} missing re-aimed cell {needle:?}"
            );
        }
    }

    /// m-TS2R2-2 defect pin — CLOSED by corr/ts2-r3: the r2 serial
    /// log's digest is literal-bound like the r1 log's — the corr
    /// pins hardcode `R2_SHA` and the r2 evidence pin compares the
    /// produced log's recomputed sha256 against it (not only against
    /// the sidecar's declared `log_sha256=` row), so a re-rolled
    /// log+sidecar pair fails the literal.
    /* Re-aim (corr/ts2-r3): defect pin re-derived at repaired truth —
       binds the FIXED shape: the literal lives in the corr pins, the
       committed log's recomputed digest == the literal, and the
       sidecar row == the literal. */
    #[test]
    fn defect_r2_serial_sha_literal_bound() {
        // The literal is pinned in the corr pins and the produced
        // log's digest is compared against it — a self-consistent
        // re-roll cannot satisfy a hardcoded value.
        let corr = read_anchor(CORR_PINS);
        for needle in [R2_SHA, "sha256_of(R2_SERIAL)"] {
            assert!(
                corr.contains(needle),
                "r2 literal binding lost {needle:?} from the corr pins"
            );
        }
        // Independent recompute at this test's run time: the committed
        // r2 log's digest IS the literal — an edited log fails here.
        assert_eq!(
            sha256_of(R2_SERIAL),
            R2_SHA,
            "committed r2 serial log digest drifted from the pinned literal"
        );
        // The r2 sidecar's declared digest binds the same literal.
        assert_eq!(
            sidecar_declared_sha(R2_SIDECAR),
            R2_SHA,
            "r2 sidecar log_sha256 != pinned r2 log digest"
        );
    }

    /// n-TS2R2-1/2/3/4 residuals are documented in the report of
    /// record and the bound shapes they relax stay in place.
    #[test]
    fn nits_bound_at_current_truth() {
        let audit = read_anchor(AUDIT);
        for needle in [
            "SOUND",
            "m-TS2R1-1",
            "n-TS2R1-1",
            "n-TS2R1-2",
            "m-TS2R2-1",
            "m-TS2R2-2",
            "n-TS2R2-1",
            "n-TS2R2-2",
            "n-TS2R2-3",
            "n-TS2R2-4",
            "ed4625db",
            "578f9696",
            "c0bd5d2f",
            "f89ee7c2",
            "5df06716f0435f6fdc2af1a44a1a6e904697c1bcc271393d32af494421bdfc7d",
        ] {
            assert!(audit.contains(needle), "REV-TCG-SMOKE-2-R2.md missing {needle:?}");
        }
        // n-TS2R2-4: each sidecar currently carries exactly one
        // parseable digest row — the first-row binding is unshadowed.
        let count_digest_rows = |sidecar: &str| -> usize {
            read_anchor(sidecar)
                .lines()
                .filter_map(|l| l.trim().strip_prefix("log_sha256="))
                .filter_map(|v| v.split_whitespace().next())
                .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                .count()
        };
        assert_eq!(
            count_digest_rows(R1_SIDECAR),
            1,
            "r1 sidecar gained a second digest row (first-row binding shadowed)"
        );
        assert_eq!(
            count_digest_rows(R2_SIDECAR),
            1,
            "r2 sidecar gained a second digest row (first-row binding shadowed)"
        );
    }

    /// Doc + ledger + END admission per lane convention — with the
    /// successor_admits hatch on both END-reaching asserts.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_ts2_r2;"), "MODS missing");
        assert!(successor_admits("| rev-tcg-smoke-2-r2 |"), "ROWS missing");
        // The reviewed lane's admissions still hold.
        assert!(successor_admits("pub mod r_ts2_r2_corr;"));
        assert!(successor_admits("| tcg-smoke-2-r2 |"));
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_ts2_r2;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_ts2_r2 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| rev-tcg-smoke-2-r2 |")
                || crate::successor_admits(last_row),
            "ledger's last row not this lane or a successor: {last_row:?}"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}

// Re-aim (rev-vfs-reap): TRACK-U +1 absorbed.
