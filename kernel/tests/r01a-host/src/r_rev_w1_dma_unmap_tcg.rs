//! Independent hostile review pins for `feat/w1-dma-unmap-tcg` @1f8eb1b2
//! (PR #23 into `wave1/integration`) — a read-only adversarial pass over
//! the evidence-only TCG lane. Verified-good pins re-derive: the §5
//! carry row verbatim in the audit, the ordered ev-arc marker chain in
//! all three committed serials, the verbatim downstream doorbell wedge
//! with every downstream marker genuinely absent, the runner sidecar's
//! fields/digests/line-cited verbatims, the preexisting `free=0`
//! exhaustion on r41-ev's pre-c4 logs, the first-TCG-exercise claim,
//! the lane's conventions, and the zero-production-bytes scope.
//! `defect_n_wdut1_slot_attribution_compresses_two_commits` and
//! `defect_n_wdut2_runner_note_is_ptgpu_boilerplate_undisclosed` assert
//! the FIXED shapes of the two nit findings and stay red on this head
//! until a corrective lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::PathBuf;
    use std::process::Command;

    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const LOG_CELL: &str = "kernel/logs/tcg-dma-unmap";
    const R41EV_CELL: &str = "kernel/logs/r41-ev/ptvblk-ir1";
    const SIDECAR: &str = "kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt";
    const C4_SIDECAR: &str = "kernel/logs/solo-integration/wave-a-c4.cmd.txt";
    const DOC: &str = "docs/tracku/W1_DMA_UNMAP_TCG.md";
    const SUBJECT_PIN: &str = "kernel/tests/r01a-host/src/r_w1_dma_unmap_tcg.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W1-DMA_UNMAP_TCG.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";

    /// Recursive walk of a directory returning every file path --
    /// F-IPC5-REV-3's production-marker sweep walks the production
    /// trees on committed bytes (no git objects needed).
    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(&dir).expect("production dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// The carry row the lane discharges lives verbatim in the audit's
    /// §5 consolidated table and remains `**open**` there — the lane
    /// quotes it, never launders it (the integrator owns the table).
    #[test]
    fn carry_row_verbatim_and_unlaundered() {
        let audit = read_anchor(AUDIT);
        for needle in [
            "**TCG unmap→reclaim consumer**",
            "zero in-tree `virtio_dma_unmap` callers post-39.4",
            "the TCG leg rides the first in-tree consumer",
        ] {
            assert!(audit.contains(needle), "the carry row drifted: {needle}");
        }
    }

    /// The claimed bounds reproduce verbatim AND in order in every
    /// committed iteration — independently re-derived against the
    /// serial, not trusted from the lane's pin.
    #[test]
    fn ev_arc_markers_ordered_in_all_serials() {
        for iter in 1..=3 {
            let log = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log"));
            let mut cursor = 0usize;
            for needle in [
                "pt vblk live map iova=0x40020000",
                "pt vblk ev unmap iova=0x40020000 ok",
                "pt vblk ev remap iova=0x40020000 ok",
                "pt vblk ev unmap-stale iova=0x40021000 ok",
                "pt vblk ev unmap-zero refused",
                "pt vblk live armed",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: marker missing: {needle}"));
                cursor += at + needle.len();
            }
        }
    }

    /// The downstream wedge is real and verbatim — the slot-499
    /// Notification retype into a `free=0` pool followed by the
    /// `[init-choreo] FATAL` — and every marker the runner records as
    /// missing is genuinely absent from the serials. The leg's bounds
    /// land strictly before the FATAL in every iteration, so the wedge
    /// is downstream of this lane, not inside it.
    #[test]
    fn wedge_verbatim_and_downstream_markers_absent() {
        for iter in 1..=3 {
            let log = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log"));
            for needle in [
                "dest_slot=499 requested_type=Notification",
                "free=0",
                "error=insufficient memory in Untyped region",
                "[init-choreo] FATAL: doorbell retype failed",
            ] {
                assert!(
                    log.contains(needle),
                    "iter{iter}: wedge line drifted: {needle}"
                );
            }
            for absent in [
                "pt vblk gen1 handle dead",
                "pt vblk attach",
                "pt fault domain",
                "pt fault attach",
                "pt leg complete",
                "pt gen2 caps live",
                "[init-pt] choreo thread started",
                "[init-pt] choreography complete",
            ] {
                assert!(
                    !log.contains(absent),
                    "iter{iter}: runner-listed missing marker present: {absent}"
                );
            }
            let unmap = log.find("pt vblk ev unmap iova=0x40020000 ok").unwrap();
            let fatal = log.find("[init-choreo] FATAL").unwrap();
            assert!(unmap < fatal, "iter{iter}: wedge precedes the leg's bounds");
        }
    }

    /// The runner sidecar's fields reproduce — TCG backend, the claimed
    /// flags, designed-timeout exits, broken chains, and `exit_status=0`
    /// — and the recorded per-iteration sha256 digests plus the
    /// line-cited verbatim extractions re-derive byte-exact against the
    /// committed logs.
    #[test]
    fn runner_sidecar_fields_digests_and_line_cites() {
        let cmd = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        for needle in [
            "backend=QEMU-TCG",
            "init_features=ptvblk",
            "intremap=1",
            "smp=1",
            "repeat=3",
            "timeout_s=300",
            "iter1_exit_status=124",
            "iter2_exit_status=124",
            "iter3_exit_status=124",
            "iter1_marker_chains=broken",
            "iter2_marker_chains=broken",
            "iter3_marker_chains=broken",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt drifted: {needle}");
        }
        for iter in 1..=3 {
            let path = format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log");
            let digest = Command::new("sha256sum")
                .arg(repo_root().join(&path))
                .output()
                .expect("serial digest");
            assert!(digest.status.success());
            let hash = String::from_utf8_lossy(&digest.stdout);
            assert!(
                cmd.contains(&format!("iter{iter}_log_sha256={}", &hash[..64])),
                "iter{iter} sha256 not bound in cmd.txt"
            );
            let log = read_anchor(&path);
            let lines: Vec<&str> = log.lines().collect();
            for entry in cmd.lines().filter(|l| {
                l.starts_with(&format!("iter{iter}_vblk_verbatim="))
                    || l.starts_with(&format!("iter{iter}_vblk_driver_verbatim="))
                    || l.starts_with(&format!("iter{iter}_claim_denied_verbatim="))
                    || l.starts_with(&format!("iter{iter}_p35_evidence="))
            }) {
                let payload = entry.split_once('=').unwrap().1;
                let (num, text) = payload.split_once(':').expect("line-cited verbatim");
                let num: usize = num.parse().expect("line number");
                assert_eq!(lines[num - 1], text, "iter{iter} line cite {num} drifted");
            }
        }
    }

    /// The "preexisting" half of the wedge claim re-derived: r41-ev's
    /// pre-c4 ptvblk-ir1 serials carry the same 4 MiB pool signature at
    /// `free=0` with tolerated retype failures and no FATAL (the
    /// must-succeed consumer did not exist yet).
    #[test]
    fn wedge_pool_exhaustion_is_preexisting() {
        for iter in 1..=3 {
            let log = read_anchor(&format!("{R41EV_CELL}/r38-2-pttcg.r{iter}.log"));
            let tolerated = log.matches("retype_into_slot: untyped failure").count();
            assert!(
                tolerated >= 4,
                "iter{iter}: r41-ev log lost the tolerated failures ({tolerated})"
            );
            assert!(
                log.contains("watermark=4194304 size=4194304 free=0"),
                "iter{iter}: r41-ev pool signature drifted"
            );
            assert!(
                !log.contains("[init-choreo] FATAL"),
                "iter{iter}: pre-c4 log gained the doorbell FATAL"
            );
        }
        let loader = read_anchor(LOADER);
        assert!(loader.contains("CHOREO_DOORBELL_SLOT: u64 = 499"));
        assert!(loader.contains("retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)")); /* Re-aim (corr-w2-choreo-pool-headroom): doorbell retype now routes the spec-declared reserve pool */
        assert!(loader.contains("FATAL: doorbell retype failed"));
        let c4 = read_anchor(C4_SIDECAR);
        assert!(
            c4.contains("TCG: not run this lane"),
            "wave-a-c4 sidecar lost the not-run record"
        );
    }

    /// "First ptvblk TCG exercise of the doorbell path": no committed
    /// serial log outside this cell carries the doorbell FATAL. The
    /// lane sidecar quotes the line and is `.cmd.txt`, so a `.log`-only
    /// sweep stays stable under future review artifacts.
    #[test]
    fn doorbell_fatal_is_unique_to_this_cell() {
        let out = Command::new("grep")
            .args([
                "-rl",
                "--include=*.log",
                "init-choreo] FATAL",
                "kernel/logs",
            ])
            .current_dir(repo_root())
            .output()
            .expect("fatal sweep");
        let hits = String::from_utf8_lossy(&out.stdout);
        for path in hits.lines() {
            assert!(
                path.contains("tcg-dma-unmap"),
                "another committed serial carries the doorbell FATAL: {path}"
            );
        }
        assert!(
            hits.contains("tcg-dma-unmap"),
            "the sweep went vacuous — the lane's own logs no longer match"
        );
    }

    /// Evidence-only scope re-derived on committed bytes: the lane's
    /// recorded range file set (the `83cfef9f...2bb85697e7` union
    /// enumerated at the rev tip) is pinned verbatim -- every admitted
    /// path exists in the tree and stays inside docs, committed logs,
    /// host pins, or the TRACK-U ledger -- and no lane-identifying
    /// marker ever reached a production source. (The `git diff <sha>`
    /// shell-out was SHA-dependent -- CI's depth-1 checkouts lack the
    /// objects; the union-faithful hunks are committed bytes instead.
    /// F-IPC5-REV-3.)
    #[test]
    fn lane_touches_zero_production_bytes() {
        const LANE_RANGE_FILES: &[&str] = &[
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W1-DMA_UNMAP_TCG.md",
            "docs/tracku/W1_DMA_UNMAP_TCG.md",
            "kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt",
            "kernel/logs/solo-integration/rev-w1-dma-unmap-tcg.cmd.txt",
            "kernel/logs/tcg-dma-unmap/r38-2-pttcg.cmd.txt",
            "kernel/logs/tcg-dma-unmap/r38-2-pttcg.r1.log",
            "kernel/logs/tcg-dma-unmap/r38-2-pttcg.r2.log",
            "kernel/logs/tcg-dma-unmap/r38-2-pttcg.r3.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_rev_w1_dma_unmap_tcg.rs",
            "kernel/tests/r01a-host/src/r_w1_dma_unmap_tcg.rs",
        ];
        assert_eq!(LANE_RANGE_FILES.len(), 12, "lane range census drifted");
        for path in LANE_RANGE_FILES {
            assert!(
                anchor_path(path).exists(),
                "committed lane file missing: {path}"
            );
            assert!(
                *path == "TRACK-U-NATIVE-USERLAND.md"
                    || path.starts_with("docs/")
                    || path.starts_with("kernel/logs/")
                    || path.starts_with("kernel/tests/r01a-host/"),
                "production/tool byte touched: {path}"
            );
        }
        // The union-faithful complement: a lane touching production
        // would have marked it -- no lane-identifying tag lives inside
        // a production source (non-UTF-8 blobs cannot carry a marker
        // and are skipped).
        for dir in ["kernel/src", "shared/src", "init/src", "bootloader/src"] {
            let mut files = Vec::new();
            walk(repo_root().join(dir), &mut files);
            for path in &files {
                let body = std::fs::read_to_string(path).unwrap_or_default();
                for tag in [
                    "dma-unmap-tcg",
                    "dma_unmap_tcg",
                    "DMA_UNMAP_TCG",
                    "tcg-dma-unmap",
                ] {
                    assert!(
                        !body.contains(tag),
                        "lane marker {tag} inside production file {path:?}"
                    );
                }
            }
        }
    }

    /// Lane conventions landed: the subject pin file carries exactly
    /// its five tests, lib.rs holds the END decl, the TRACK-U END row
    /// exists (census re-derived: base 441 → head 442 + this review's
    /// row → 443), the lane sidecar carries its fields, and the lane
    /// doc names the carry/bounds/class verbatim.
    #[test]
    fn subject_conventions_landed() {
        let pin = read_anchor(SUBJECT_PIN);
        let tests = pin.matches("#[test]").count();
        assert_eq!(tests, 5, "subject pin test count drifted");
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w1_dma_unmap_tcg;"));
        let ledger = read_anchor(TRACKER);
        assert!(
            ledger.lines().any(|l| l.starts_with("| dma-unmap-tcg |")),
            "lane's TRACK-U row missing"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w1-dma-unmap-tcg", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "TCG unmap→reclaim consumer",
            "kernel/logs/tcg-dma-unmap",
            "pt vblk ev unmap iova=0x40020000 ok",
            "pt vblk ev remap iova=0x40020000 ok",
            "pt vblk ev unmap-stale iova=0x40021000 ok",
            "pt vblk ev unmap-zero refused",
            "QEMU-TCG",
        ] {
            assert!(doc.contains(needle), "lane doc drifted: {needle}");
        }
    }

    /// F-W1-DMA_UNMAP_TCG-1 (n, expected-red): the lane doc and sidecar
    /// attribute `CHOREO_DOORBELL_SLOT=499` to wave-a-c4 verbatim, but
    /// `ce06c7ec` minted the consumer at slot 498 and `d85ef415`
    /// ("slot-498") bumped it to 499. Fixed shape: the lane's own prose
    /// names the bump commit (or the `498` origin) so the attribution
    /// no longer compresses two commits into one.
    #[test]
    fn defect_n_wdut1_slot_attribution_compresses_two_commits() {
        let doc = read_anchor(DOC);
        let sidecar = read_anchor(SIDECAR);
        assert!(
            ["d85ef415", "slot-498", "498"]
                .iter()
                .any(|needle| doc.contains(needle) || sidecar.contains(needle)),
            "F-W1-DMA_UNMAP_TCG-1: neither doc nor sidecar names the \
             498→499 bump — the =499 attribution still compresses \
             ce06c7ec and d85ef415"
        );
    }

    /// F-W1-DMA_UNMAP_TCG-2 (n, expected-red): the committed runner
    /// cmd.txt's `note=` field is canned r38-2b/ptgpu milestone prose
    /// emitted by the runner itself — verbatim tool output, but
    /// indistinguishable from lane-authored prose to a cold reader.
    /// Fixed shape: the lane doc or sidecar carries a clause
    /// disclosing the field's boilerplate provenance.
    #[test]
    fn defect_n_wdut2_runner_note_is_ptgpu_boilerplate_undisclosed() {
        let cmd = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        assert!(
            cmd.contains("note=") && cmd.contains("ptgpu"),
            "the runner note field vanished — the audit went vacuous"
        );
        let doc = read_anchor(DOC);
        let sidecar = read_anchor(SIDECAR);
        assert!(
            doc.contains("note=") || sidecar.contains("note="),
            "F-W1-DMA_UNMAP_TCG-2: neither doc nor sidecar discloses that \
             the cmd.txt `note=` field is the runner's canned prose"
        );
    }

    /// Review bookkeeping: this review's own artifacts — the review doc
    /// carrying the SOUND verdict and both finding IDs, the review
    /// sidecar's fields, the END lib.rs decl and END TRACK-U row (each
    /// with the successor_admits hatch), and the +1 row census.
    #[test]
    fn review_evidence_and_bookkeeping() {
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "SOUND",
            "0c/0M/0m/2n",
            "F-W1-DMA_UNMAP_TCG-1",
            "F-W1-DMA_UNMAP_TCG-2",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor("kernel/logs/solo-integration/rev-w1-dma-unmap-tcg.cmd.txt");
        for needle in ["BASE:", "BRANCH: rev/w1-dma-unmap-tcg", "GATES:"] {
            assert!(
                sidecar.contains(needle),
                "missing review sidecar field {needle}"
            );
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_w1_dma_unmap_tcg;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-w1-dma-unmap-tcg |") || successor_admits(last_row));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w1-dma-unmap-tcg |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_w1_dma_unmap_tcg::review_evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
