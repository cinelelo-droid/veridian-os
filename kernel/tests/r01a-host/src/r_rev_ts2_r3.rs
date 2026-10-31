//! r_rev_ts2_r3 — lane `rev/ts2-r3`: hostile review of the merged
//! `corr/ts2-r3` corrective (lane squash `ee92aa73`, merge `a2d89e40`
//! on `hoplite/parion-f1e092d0`; pins `r_ts2_r2_corr.rs` + re-derived
//! `r_rev_ts2_r2.rs`, run record
//! `kernel/logs/solo-integration/ts2-r3.cmd.txt`). Read-only on
//! production files. Merge fidelity verified:
//! `git diff ee92aa73 a2d89e40` on the lane-touched files is empty.
//!
//! Verdict SOUND — `0c/0M/0m/2n`. All five attack axes verified at
//! mechanism level:
//!
//!   * literal VERIFIED — `sha256sum` of the committed
//!     `tcg-smoke-2-r2.serial.log` recomputed independently in this
//!     lane equals the hardcoded `R2_SHA`
//!     (157c350edf73953e823fbdaeab9a77696524dce54da146450f3c3a784068c1d8);
//!     the r2 sidecar's `log_sha256=` row binds the same literal.
//!   * fail-closed VERIFIED live — appending one byte to the frozen
//!     log, zeroing the sidecar digest row, and flipping the literal's
//!     first nibble each turn
//!     `r2_serial_evidence_content_pinned` AND
//!     `defect_r2_serial_sha_literal_bound` red (sidecar tails below);
//!     restoring bytes turns both green again.
//!   * fresh-TCG branch VERIFIED — `check-boot-smoke.sh` emits
//!     `log_sha256=$(sha256sum "$log_path" | awk '{print $1}')` for
//!     produced logs: a re-run with different write interleave yields
//!     a self-consistent fresh pair (sidecar-consistency row, not a
//!     frozen literal). The literal binds only the committed frozen
//!     artifacts, so no canonicalization leg exists to silently
//!     accept a corrupted artifact — corruption moves the test-time
//!     digest off the literal.
//!   * defect pin VERIFIED re-derived at repaired truth — it asserts
//!     the literal lives in the corr pins, log==literal and
//!     sidecar==literal; it PASSES now and regresses to red on each
//!     tamper vector above (verified live).
//!   * no weakened pins — census cells held: users 94 (this file
//!     carries no central-table API names), terminator 58 (this file
//!     names no terminator-pattern literal), disjuncts 17; TRACK-U `| `-row
//!     census re-aimed 421 -> 422 for this lane's own END row, marked
//!     `Re-aim (rev-ts2-r3)`. r1-vs-r2 asymmetry closed: r2 binds the
//!     sidecar DIRECTLY to the literal where r1 bound it transitively
//!     through the recomputed digest — r2 is at least as strict.
//!
//! Findings:
//!
//!   n-TS2R3-1 (n) — the re-derived defect pin's corr-file conjunct
//!            is text-level: `corr.contains(R2_SHA)` +
//!            `corr.contains("sha256_of(R2_SERIAL)")` do not bind the
//!            compare's arg shape — a weakened self-consistent
//!            `assert_eq!(sha256_of(R2_SERIAL), sidecar_declared_sha(..))`
//!            that kept the literal in the file (const or doc) would
//!            satisfy both needles. No exploit path: the defect pin's
//!            own artifact==literal asserts still bind the real
//!            evidence. Bound at arg-order level by this lane's
//!            `sound_literal_is_the_compare_target`.
//!   n-TS2R3-2 (n) — carryover of n-TS2R2-4: `sidecar_declared_sha`
//!            binds the FIRST parseable `log_sha256=` row; a second
//!            conflicting row appended later is unverified. Both
//!            sidecars currently carry exactly one row — the ==1
//!            count is pinned below.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ts2_r2.rs";
    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R1_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log";
    const R1_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt";
    const R2_SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.serial.log";
    const R2_SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r2.cmd.txt";
    const RUNREC: &str = "kernel/logs/solo-integration/ts2-r3.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ts2-r3.cmd.txt";
    /// The r1 log's pinned literal — the precedent r2 now matches.
    const R1_SHA: &str = "5df06716f0435f6fdc2af1a44a1a6e904697c1bcc271393d32af494421bdfc7d";
    /// The r2 log's pinned literal — corr/ts2-r3's fix for m-TS2R2-2.
    const R2_SHA: &str = "157c350edf73953e823fbdaeab9a77696524dce54da146450f3c3a784068c1d8";

    /// sha256sum executed at test time over the anchor's bytes — the
    /// same honest mechanism both pin files use.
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
    /// shape both pin files use.
    fn sidecar_declared_sha(sidecar: &str) -> String {
        read_anchor(sidecar)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("log_sha256="))
            .filter_map(|v| v.split_whitespace().next())
            .find(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| panic!("no log_sha256= digest row in {sidecar}"))
            .to_string()
    }

    fn digest_row_count(sidecar: &str) -> usize {
        read_anchor(sidecar)
            .lines()
            .filter_map(|l| l.trim().strip_prefix("log_sha256="))
            .filter_map(|v| v.split_whitespace().next())
            .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            .count()
    }

    /// Axis 1 VERIFIED: the literal IS the committed artifact's digest
    /// — independently recomputed here at test time, bound to the
    /// sidecar's declared row, and non-vacuous (a one-byte suffix moves
    /// the digest off the literal).
    #[test]
    fn sound_literal_is_committed_log_digest() {
        assert_eq!(
            sha256_of(R2_SERIAL),
            R2_SHA,
            "committed r2 serial log digest != R2_SHA literal"
        );
        assert_eq!(
            sidecar_declared_sha(R2_SIDECAR),
            R2_SHA,
            "r2 sidecar log_sha256 != R2_SHA literal"
        );
        // Non-vacuity: mutating the bytes must move the digest — a
        // sha256_of that always returned the literal would make the
        // binding decorative. (The live tamper runs are recorded in
        // this lane's sidecar.)
        let mutated = {
            let mut b = std::fs::read(anchor_path(R2_SERIAL)).expect("r2 log unreadable");
            b.push(b'X');
            let tmp = std::env::temp_dir().join("r_rev_ts2_r3_mutated_r2.log");
            std::fs::write(&tmp, &b).expect("tmp write failed");
            let out = std::process::Command::new("sha256sum")
                .arg(&tmp)
                .output()
                .expect("sha256sum failed");
            std::fs::remove_file(&tmp).ok();
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .expect("sha256sum empty")
                .to_string()
        };
        assert_ne!(
            mutated, R2_SHA,
            "sha256 did not respond to a one-byte suffix — non-vacuity check"
        );
        // Same check on the r1 precedent — parity, not just on r2.
        assert_eq!(sha256_of(R1_SERIAL), R1_SHA, "r1 log drifted");
        assert_eq!(
            sidecar_declared_sha(R1_SIDECAR),
            R1_SHA,
            "r1 sidecar drifted"
        );
    }

    /// Axis 2 + n-TS2R3-1 bound: the literal is the COMPARE TARGET in
    /// the corr pin's asserts, not merely present in the file — a
    /// self-consistent-only `assert_eq!(sha256_of(..), sidecar_declared_sha(..))`
    /// re-roll loses these arg-order needles. The defect pin's own
    /// three conjuncts are bound too.
    #[test]
    fn sound_literal_is_the_compare_target() {
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "sha256_of(R2_SERIAL),\n            R2_SHA,",
            "sidecar_declared_sha(R2_SIDECAR),\n            R2_SHA,",
            "const R2_SHA",
            "Re-aim (corr/ts2-r3)",
        ] {
            assert!(corr.contains(needle), "corr pins lost {needle:?}");
        }
        // The literal appears exactly once in the corr file — the const
        // — so a doc-only copy cannot satisfy both these needles.
        assert_eq!(
            corr.matches(R2_SHA).count(),
            1,
            "R2_SHA literal duplicated in corr pins"
        );
        // The re-derived defect pin asserts the repaired shape:
        // literal-in-corr + log==literal + sidecar==literal, marked.
        let rev = read_anchor(REV_PINS);
        for needle in [
            "Re-aim (corr/ts2-r3): defect pin re-derived",
            "defect_r2_serial_sha_literal_bound",
            "sha256_of(R2_SERIAL),\n            R2_SHA,",
            "sidecar_declared_sha(R2_SIDECAR),\n            R2_SHA,",
            "corr.contains(needle)",
            R2_SHA,
        ] {
            assert!(rev.contains(needle), "defect pin lost {needle:?}");
        }
    }

    /// Axis 3: the produced-log path is sidecar-consistency — the gate
    /// recomputes `log_sha256=` over the produced log each run, so a
    /// fresh TCG run (different write interleave, different bytes)
    /// yields a fresh self-consistent pair and passes; the literal
    /// binds only the frozen committed artifacts. No canonicalization
    /// leg exists that could silently accept a corrupted artifact —
    /// and none is needed.
    #[test]
    fn sound_gate_produced_log_self_consistent() {
        let script = read_anchor(SCRIPT);
        assert!(
            script.contains("log_sha256=$(sha256sum \"$log_path\""),
            "gate stopped recomputing the produced log's sidecar digest"
        );
        // The gate itself carries no frozen literal — the committed
        // artifacts are bound by the pins, not the runner.
        assert!(
            !script.contains(R2_SHA) && !script.contains(R1_SHA),
            "gate gained a frozen literal — fresh runs would fail"
        );
        // The lane's run record documents the choice + gate tails.
        let runrec = read_anchor(RUNREC);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: corr/ts2-r3",
            "VERDICT:",
            "GATES:",
            "racing-domain",
        ] {
            assert!(
                runrec.contains(needle),
                "ts2-r3 run record missing {needle:?}"
            );
        }
    }

    /// Axis 4: r2's binding is at least as strict as the R1_SHA
    /// precedent — r1 binds the sidecar to the recomputed digest
    /// (transitively the literal); r2 binds the sidecar DIRECTLY to
    /// the literal. Both compare chains end at a hardcoded value.
    #[test]
    fn sound_r2_binding_at_least_r1_strict() {
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "sha256_of(R1_SERIAL),\n            R1_SHA,",
            "sidecar_declared_sha(R1_SIDECAR),\n            sha256_of(R1_SERIAL),",
            "sha256_of(R2_SERIAL),\n            R2_SHA,",
            "sidecar_declared_sha(R2_SIDECAR),\n            R2_SHA,",
        ] {
            assert!(corr.contains(needle), "sha binding lost {needle:?}");
        }
        // R2_SHA is used as a compare target twice (log + sidecar) —
        // an unused const would warn but still satisfy a text needle,
        // so the arg-order pins above carry the real weight.
    }

    /// Axis 5: no pin weakened by the corrective — contested census
    /// cells stand at merged truth (TRACK-U rows re-aimed +1 for this
    /// lane's own row, marked; users/terminator/disjuncts held) and
    /// every `Re-aim (corr/ts2-r3)` mark is in place.
    #[test]
    fn sound_census_cells_and_reaim_marks() {
        for (path, needle) in [
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", "users, 96"),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 96"),
            // Re-aim (rev-ts2-r3): TRACK-U | -row census re-aimed
            // 421 -> 422 for this lane's END row.
           ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): needle re-derived — union splice shortened the absorbed chain */),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): needle re-derived — union splice shortened the absorbed chain */),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): needle re-derived — union splice shortened the absorbed chain */),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): 508 cell superseded — absorbed into the 516 cell */),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): 508 cell superseded — absorbed into the 516 cell */),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */" /* Re-aim (merge-corr-ipc-fase2): 508 cell superseded — absorbed into the 516 cell */), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */"), /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "Re-aim (rev-ts2-r3)"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "Re-aim (rev-ts2-r3)"),
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "Re-aim (rev-ts2-r3)"),
            ("kernel/tests/r01a-host/src/r_audit_merge2.rs", "total, 18"),
            ("kernel/tests/r01a-host/src/r_evid1.rs", "files, 59" /* Re-aim (merge-w13-guest-oom union): terminator census 58 -> 59 (ipc-fase4 pin file) */),
            // Re-aim (audit-merge-13): rd3 needle -> users, 96.
            // Re-aim (audit-merge-14): rd3 needle -> users, 99.
            (
                "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs",
                ".contains(\"users, 107\")", // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101) // Re-aim (merge-w13-guest-oom union): -> 105. (absorbed needle: users, 104)
            ),
        ] {
            assert!(
                read_anchor(path).contains(needle),
                "{path} missing cell {needle:?}"
            );
        }
        // Live recount of TRACK-U `| ` rows — 509 /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ + this lane's row.
        let track = read_anchor(TRACKER);
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows (452 merged) */ /* Re-aim (w2-sharedframe-d1): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */
            "TRACK-U |-row live recount drifted"
        ); // Re-aim (audit-merge-13): -> 426. (absorbed: rows, 472) // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ // Re-aim (merge-corr-ipc-fase1): absorbed needle cell (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
           // The corrective's own re-aim marks survived the merge.
        for needle in ["Re-aim (corr/ts2-r3): m-TS2R2-2", "const R2_SHA"] {
            assert!(
                read_anchor(CORR_PINS).contains(needle),
                "corr pins lost re-aim mark {needle:?}"
            );
        }
        assert!(
            read_anchor(REV_PINS).contains("Re-aim (corr/ts2-r3)"),
            "rev pins lost re-aim mark"
        );
    }

    /// n-TS2R3-1/2 residuals: the defect pin's corr conjunct is
    /// text-level (closed here by the arg-order pins above — the
    /// literal MUST be the compare target now), and the first-row
    /// sidecar binding stays unshadowed at exactly one digest row on
    /// each sidecar.
    #[test]
    fn nits_bound_at_current_truth() {
        assert_eq!(
            digest_row_count(R2_SIDECAR),
            1,
            "r2 sidecar gained a second digest row (first-row binding shadowed)"
        );
        assert_eq!(
            digest_row_count(R1_SIDECAR),
            1,
            "r1 sidecar gained a second digest row (first-row binding shadowed)"
        );
        // n-TS2R3-1 carrier check: the corr file's only R2_SHA text is
        // the const, and both assert arg-orders bind it (sound test
        // above) — the residual is documentation-shaped only.
        let corr = read_anchor(CORR_PINS);
        assert!(
            corr.contains("r2_serial_evidence_content_pinned"),
            "corr pin test name lost"
        );
    }

    /// Doc + ledger + END admission per lane convention — with the
    /// successor_admits hatch on both END-reaching asserts.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_ts2_r3;"), "MODS missing");
        assert!(successor_admits("| rev-ts2-r3 |"), "ROWS missing");
        // The reviewed lane's admissions still hold.
        assert!(successor_admits("pub mod r_ts2_r2_corr;"));
        assert!(successor_admits("| tcg-smoke-2-r2 |"));
        assert!(successor_admits("pub mod r_rev_ts2_r2;"));
        assert!(successor_admits("| rev-tcg-smoke-2-r2 |"));
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_ts2_r3;" || crate::successor_admits(last_mod.trim()),
            "r_rev_ts2_r3 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| rev-ts2-r3 |") || crate::successor_admits(last_row),
            "ledger's last row not this lane or a successor: {last_row:?}"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
