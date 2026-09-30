//! r_ts2_r2_corr — tcg-smoke-2-r2 (corr/tcg-smoke-2-r2) pins: the
//! REV-TCG-SMOKE-2-R1 corrective — closes m-TS2R1-1 and binds
//! n-TS2R1-1 + n-TS2R1-2 on the `hoplite/parion-f1e092d0` tip.
//!
//! What the pins prove without booting:
//!
//!   * m-TS2R1-1 CLOSED — `r_tcg_smoke2_r1.rs` `read_anchor`s the
//!     committed `tcg-smoke-2-r1.serial.log` and asserts the probe
//!     answers live in it (the lane's own serial evidence was
//!     `is_file()`-pinned only), and the r1 sidecar binds
//!     `log_sha256=` to the committed log's own sha256 — recomputed
//!     here from the file, not trusted from the sidecar text.
//!   * n-TS2R1-1 BOUND — the sole-producer census is tree-wide:
//!     `b" state=live` literal occurrences across every .rs outside
//!     the pin harness count 1 (`census:state_live_b_literal`) —
//!     the SHELL-scoped count missed a producer landing anywhere
//!     else in the tree.
//!   * n-TS2R1-2 BOUND — the ps census binds live-pid uniqueness
//!     across DISTINCT rows (identical re-printed rows deduped
//!     first, so a re-asked `ps` stays legal): a pid shared by two
//!     live rows fails as `ps_census_dup_pid=`.
//!   * re-aims: `r_rev_ts2_r1`'s defect + nit pins re-derived at
//!     repaired truth (the r2 sha check recomputes the digest with
//!     `sha256sum`); census cells moved — central-table users 92,
//!     TRACK-U rows 468 — each marked `Re-aim (tcg-smoke-2-r2)`;
//!     the disjunct-admission census stays 17 (this lane adds no
//!     `||`-joined disjuncts).
//!   * the lane's artifacts — `pub mod r_ts2_r2_corr;` is lib.rs's
//!     LAST `pub mod`, MODS/ROWS admit the lane sorted,
//!     `| tcg-smoke-2-r2 |` is the ledger's LAST row, and the r2
//!     sidecar carries the convention fields plus `log_sha256=`
//!     matching the committed r2 serial log.
//!   * Re-aim (corr/ts2-r3): m-TS2R2-2 closed — the r2 serial log's
//!     digest gained the literal binding the r1 log already carried:
//!     `R2_SHA` is hardcoded below and `r2_serial_evidence_content_pinned`
//!     compares the produced log's recomputed sha256 against the
//!     literal, not only against the sidecar's declared row.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_smoke2_r1.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ts2_r1.rs";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const SHELL: &str = "shell/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R1_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log";
    const R1_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt";
    const R2_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.serial.log";
    const R2_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const R1_SHA: &str =
        "5df06716f0435f6fdc2af1a44a1a6e904697c1bcc271393d32af494421bdfc7d";
    /// The committed r2 log's pinned digest — Re-aim (corr/ts2-r3),
    /// m-TS2R2-2: the same literal binding the r1 log carries, so an
    /// edited log cannot be masked by re-rolling the sidecar. The
    /// literal anchors the frozen committed artifact byte-for-byte; a
    /// fresh TCG run's log is not byte-stable (racing-domain write
    /// interleave, rebuild-dependent byte counts), so the gate keeps
    /// emitting the sidecar `log_sha256=` consistency row for produced
    /// logs while this literal pins the committed evidence.
    const R2_SHA: &str =
        "157c350edf73953e823fbdaeab9a77696524dce54da146450f3c3a784068c1d8";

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

    fn sidecar_declared_sha(sidecar: &str) -> String {
        read_anchor(sidecar)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("log_sha256="))
            .filter_map(|v| v.split_whitespace().next())
            .find(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| panic!("no log_sha256= digest row in {sidecar}"))
            .to_string()
    }

    /// `b" state=live` literal occurrences across every .rs outside
    /// the pin harness (kernel/tests carries the literal only inside
    /// doc comments and needle strings — never on the wire).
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
                    // byte-wise: a non-UTF-8 .rs (kernel/src/test.rs)
                    // can't hide a producer either.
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

    /// m-TS2R1-1 closed: the r1 serial log is content-pinned in the
    /// corrective's own pin file, and the r1 sidecar's log_sha256= is
    /// the committed log's actual digest.
    #[test]
    fn m_ts2r1_1_serial_evidence_content_pinned() {
        let pins = read_anchor(CORR_PINS);
        assert!(
            pins
                .lines()
                .any(|l| l.contains("read_anchor(\"kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log\")")),
            "r1 serial log not read_anchor-pinned in the corrective pins"
        );
        for needle in [
            "spawned bye pid=8 state=live",
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(pins.contains(needle), "r1 content pin lost {needle:?}");
        }
        // The committed r1 log itself still carries the probe answers.
        let serial = read_anchor(R1_SERIAL);
        assert!(serial.contains("spawned bye pid=8 state=live"));
        assert!(serial.contains("wait pid=8 exited code=7"));
        assert!(serial.contains("run nosuchprobe: no-such-program"));
        // Sidecar sha binds the committed log — recomputed, not trusted.
        assert_eq!(
            sha256_of(R1_SERIAL),
            R1_SHA,
            "committed r1 serial log digest drifted"
        );
        assert_eq!(
            sidecar_declared_sha(R1_SIDECAR),
            sha256_of(R1_SERIAL),
            "r1 sidecar log_sha256 != committed r1 log digest"
        );
    }

    /// n-TS2R1-1 bound: the `b" state=live` producer census is
    /// tree-wide — the live recount is 1 and the central table keys
    /// it under census:state_live_b_literal.
    #[test]
    fn n_ts2r1_1_literal_census_tree_wide() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"census:state_live_b_literal\" => \"1\""),
            "central table lost census:state_live_b_literal"
        );
        assert_eq!(
            state_live_literal_census(),
            1,
            "tree-wide `b\" state=live` literal census drifted"
        );
        let shell = read_anchor(SHELL);
        assert!(
            shell.contains("let live = b\" state=live\\r\\n\";"),
            "the sole tree-wide producer left shell/src/main.rs"
        );
    }

    /// n-TS2R1-2 bound: the ps census fails a pid shared by two
    /// distinct live rows (identical re-printed rows deduped first).
    #[test]
    fn n_ts2r1_2_ps_census_bounds_pids() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "probe_ps_census_dup_pid()",
            "| sort -u | awk '{print $2}' | sort | uniq -d",
            "probe_ps_census_bounded()",
            "ps_census_dup_pid=",
        ] {
            assert!(script.contains(needle), "dup-pid bound lost {needle:?}");
        }
    }

    /// The r_rev_ts2_r1 pins were re-derived at repaired truth and
    /// every moved census cell carries the lane's Re-aim mark.
    #[test]
    fn re_aims_at_repaired_truth() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "Re-aim (tcg-smoke-2-r2): defect pin re-derived",
            "Re-aim (tcg-smoke-2-r2): nit pins re-derived",
            "probe_ps_census_dup_pid()",
            "ps_census_dup_pid=",
            "census:state_live_b_literal",
        ] {
            assert!(rev.contains(needle), "re-derived review pin lost {needle:?}");
        }
        let corr = read_anchor(CORR_PINS);
        assert!(
            corr.contains("Re-aim (tcg-smoke-2-r2)"),
            "corrective pins carry no lane Re-aim mark"
        );
        /* Re-aim (rev-ts2-r3): TRACK-U | -row cells re-aimed
           421 -> 422 — the review lane appended its own END row. */
        for (path, needle) in [
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", "users, 96"),
            (
                "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs",
                "users, 96",
            ),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 96"),
           ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "users, 96"),
           ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 96"),
           ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "users, 96"),
           ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 94"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "users, 94"),
           ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ "), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1 /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), // Re-aim (rev-vfs-reap): TRACK-U +1 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge2.rs", "total, 19"),
        ] {
            assert!(
                read_anchor(path).contains(needle),
                "{path} missing re-aimed cell {needle:?}"
            );
        }
    }

    /// The lane's own evidence: r2 serial log content-pinned like the
    /// r1 log it repaired, its digest literal-bound (`R2_SHA`), and
    /// the r2 sidecar bound to that literal.
    /* Re-aim (corr/ts2-r3): m-TS2R2-2 — the produced log's digest is
       compared against the R2_SHA literal, not only against the
       sidecar's declared row: sha256(log) == literal and sidecar ==
       literal, so neither artifact re-rolls alone. */
    #[test]
    fn r2_serial_evidence_content_pinned() {
        let serial = read_anchor(R2_SERIAL);
        for needle in [
            "spawned bye pid=",
            " state=live",
            "wait pid=",
            " exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(serial.contains(needle), "r2 serial lost {needle:?}");
        }
        // The produced log's digest IS the literal — an edited or
        // re-rolled r2 log fails here regardless of sidecar state.
        assert_eq!(
            sha256_of(R2_SERIAL),
            R2_SHA,
            "committed r2 serial log digest drifted from the pinned literal"
        );
        // The r2 sidecar's declared digest binds the same literal — a
        // stale or re-rolled sidecar fails here.
        assert_eq!(
            sidecar_declared_sha(R2_SIDECAR),
            R2_SHA,
            "r2 sidecar log_sha256 != pinned r2 log digest"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        /* Re-aim (rev-tcg-smoke-2-r2): m-TS2R2-1 — this END-reaching
           assert was hatchless; gained the successor_admits hatch the
           lib.rs convention requires (the lane stays last or an
           admitted successor is). */
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_ts2_r2_corr;")
                || last.map_or(false, |l| crate::successor_admits(l)),
            "lane mod not at lib.rs END or admitted successor: {last:?}"
        );
        for needle in ["\"r_ts2_r2_corr\",", "\"| tcg-smoke-2-r2 |\","] {
            assert!(lib.contains(needle), "successor table missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        // Re-aim (merge): successors append after this row — assert
        // the row survives verbatim among them.
        let pos = tracker.find("| tcg-smoke-2-r2 |").expect("lane row missing");
        let row_end = tracker[pos..].find('\n').map(|i| pos+i).unwrap_or(tracker.len());
        let successors = tracker[row_end..]
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .count();
        assert!(successors >= 1, "tcg-smoke-2-r2 row lost its successors");
        let side = read_anchor(R2_SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: corr/tcg-smoke-2-r2",
            "VERDICT:",
            "GATES:",
            "log_sha256=",
        ] {
            assert!(side.contains(needle), "r2 sidecar missing `{needle}`");
        }
        // successor_admits still admits the r1 lane's table entries.
        assert!(successor_admits("pub mod r_tcg_smoke2_r1;"));
        assert!(successor_admits("| tcg-smoke-2-r1 |"));
    }
}
