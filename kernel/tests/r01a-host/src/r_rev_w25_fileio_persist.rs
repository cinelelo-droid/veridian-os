//! Lane `rev-w25-fileio-persist`: the hostile independent review of
//! `w25-fileio-persist` (impl merged into `wave1/integration` at
//! `0145bbc33`; review base `origin/wave1/integration` tip
//! `0145bbc33` -- the merge under review IS the tip). Verdict:
//! **REVISE** -- 1 critical / 0 major / 0 minor / 6 notes. Review
//! doc `docs/reviews/REVIEW-W25-FILEIO-PERSIST.md`; evidence
//! `kernel/logs/rev-w25-fileio-persist/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carriers verbatim: carrier identity (1,144,990 lines,
//! sha256 b33df9ac..), every doc-cited landmark at its claimed line
//! number, the REQ_OUT write path (w11 svc type=1 writes to ext2
//! metadata + payload sector 0xac, type=4 flush of `sync`, 8-sector
//! writeback delta), `bksec=172` verbatim (sector 0xac holds the
//! needle bytes), `bkref=0` semantics (pristine-member scan, img
//! guard), the ordering chain write < reset < match, both feed
//! pacing gates + the w21 door gate, stq=598 = 250 + 348, the
//! stockcpio negative control (all-zero census, `bksec=none`), the
//! probes-dropped dead-park at exits=6693, every companion sha256 +
//! byte size, the gen-1 ro-mount + compare script verbatim, the
//! merge's zero kernel/src/shared/libveridian delta, and the loader
//! census arm 5_194 live recount.
//!
//! Seven `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_C_w25fp_rev1_stage_span_band` (C) -- the union
//!   stage_span re-aim measured the FEATURELESS artifact
//!   (119 PT_LOAD = 96+13+10, demand 136, `limit: 4024`). The
//!   member the lane's own invocation ships is the FEATURED build
//!   (`VMM_SMOKE_FEATURES=w22-virtio-console`; the whole hvc0 door
//!   is `#[cfg(feature = "w22-virtio-console")]`-gated, and the
//!   canonical carrier is full of hvc0 traffic): the featured
//!   union ELF re-measures 123 PT_LOAD (99+13+11) -> demand 140 >
//!   declared 136, so `stage_demand_fits` refuses
//!   `vmm_smoke.elf` on the merge tip. The "smaller than either
//!   solo tip" claim is false under both configs. FIXED:
//!   `limit - 3888 >= 140` and the provenance names the featured
//!   re-measure.
//! - `defect_n_w25fp_rev2_umount_claim` (n) -- the impl pin header
//!   and the lib.rs END comment describe the shipped gen-0 script
//!   as `sync` + `umount`; the shipped script carries no umount
//!   (the leg comment itself: "no umount rides the path"; the
//!   umount belonged to the earlier marker-hvc0-bound variant).
//!   FIXED: both surfaces drop the umount step.
//! - `defect_n_w25fp_rev3_verbatim_quotes` (n) -- the doc's
//!   "verbatim landmarks" bullets quote field-collapsed strings
//!   absent from the log (`commit=3 gen=3`, `commit n=1 gen=1` --
//!   the real lines interpose `defer=2 refused=0`/`@exits=`).
//!   FIXED: quote verbatim or mark the elision.
//! - `defect_n_w25fp_rev4_payload_arith` (n) -- doc + TRACK-U +
//!   pack script claim 3,545 + 543 = 4,088; the committed loader
//!   print says `payload window staged: 4084 pages` with the
//!   kernel member at 3,540 verbatim. FIXED: 3,540 + 544 = 4,084.
//! - `defect_n_w25fp_rev5_tracku_row` (n) -- the impl row carries
//!   `/mnt.data` x2, `3888..4023` for the 135-denial (real 4022),
//!   `limit: 4023 -> 4024` (lane 4022->4024, merge 4027->4024),
//!   `95+13+11` for the union (real 96+13+10 / 99+13+11), and an
//!   "all `w22-virtio-console`-gated" overclaim (the needle,
//!   `w25fp_find`, tallies and census print are unconditional).
//!   FIXED: verbatim values + honest gating.
//! - `defect_n_w25fp_rev6_mount_arm` (n) -- `mount -t ext2` is
//!   presented as the bound mount while the shipped chain is
//!   `|| -t ext4 || mount` and the sibling-resolved .config says
//!   `# CONFIG_EXT2_FS is not set`. FIXED: the doc names the
//!   fallback chain.
//! - `defect_n_w25fp_rev7_dup_log` (n) --
//!   `bksec172-probe-dropped-variants.log` is byte-identical to
//!   `carrier-debug-packed-v2.log` (same sha256, same 75,815,193 B)
//!   yet listed as a separate evidence record. FIXED: drop it or
//!   name it an alias.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FILEIO_PERSIST.md";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fileio-initramfs.sh";
    const RUN_SH: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMM_TOML: &str = "vmm_smoke/Cargo.toml";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fileio_persist.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fileio-persist.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FILEIO-PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fileio-persist-rev.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.cmd.txt";
    const DENIED135: &str =
        "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.denied-stage135.log";
    const DENIED136: &str =
        "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.denied-stage136.log";
    const STOCKCPIO: &str = "kernel/logs/w25-fileio-persist/carrier-debug-stockcpio.log";
    const DROPPED: &str = "kernel/logs/w25-fileio-persist/carrier-debug-probes-dropped.log";
    const PACKED_V2: &str = "kernel/logs/w25-fileio-persist/carrier-debug-packed-v2.log";
    const BKSEC_VAR: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log";
    const MARKER_BOUND: &str =
        "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.marker-hvc0-bound.log";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// 1-based line number -> that line's text.
    fn at_line(log: &str, n: usize) -> &str {
        log.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256 of a repo file via sha256sum(1).
    fn sha256(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(path)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum {path} failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: 1,144,990 lines, the sidecar sha256, and
    /// the run-side .cmd.txt's own `iter1_log_sha256` all agree;
    /// the terminal teardown marker is present.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(CARRIER);
        assert_eq!(
            log.lines().count(),
            1_144_990,
            "canonical carrier line count drifted"
        );
        assert_eq!(
            sha256(CARRIER),
            "b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12",
            "canonical carrier sha256 drifted"
        );
        assert!(
            log.lines()
                .next_back()
                .unwrap()
                .contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing teardown"
        );
        let cmd = read_anchor(CARRIER_CMD);
        for needle in [
            "mode=linux-guest-carrier",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "iter1_log_sha256=b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12",
            "iter1_terminal_marker=observed",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "carrier cmd.txt missing {needle}");
        }
        // The sidecar's recorded invocation names the same run.
        let sc = read_anchor(IMPL_SIDECAR);
        for needle in [
            "VMM_SMOKE_FEATURES=w22-virtio-console",
            "tools/run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "--memory 768",
            "--smp 1",
            "w25fp-canon4",
        ] {
            assert!(sc.contains(needle), "impl sidecar missing {needle}");
        }
        // The sidecar wraps `--timeout\n3600` across a line break.
        assert!(sc.contains("--timeout"), "impl sidecar missing --timeout");
        assert!(sc.contains("3600"), "impl sidecar missing 3600");
    }

    /// Every doc-cited landmark sits at its claimed line number,
    /// verbatim.
    #[test]
    fn landmarks_at_doc_lines() {
        let log = read_anchor(CARRIER);
        for (n, needle) in [
            (12_727, "w22 img staged bytes=196608 sectors=384"),
            (113_739, "w25fp fed gen=0 @exits=18780"),
            (276_327, "[vda] 384 512-byte logical blocks"),
            (333_159, "w25fp-mnt-rc=0 w25fp-wr-done"),
            (333_657, "w17r reset req cf9"),
            (333_665, "SYS_VM_RESET gen=1"),
            (333_666, "w17r reset commit n=1 @exits=58907 gen=1"),
            (418_891, "w25fp fed gen=1"),
            (616_896, "[VMM][hvc0] W25FP-FILE-MARKER-2e9d4c8f0157ab"),
            (617_156, "w25fp-mnt-rc=0 w25fp-file-match=1 w25fp-rd-done"),
            (617_635, "w17r reset req kbd"),
            (617_644, "w17r reset commit n=2"),
            (879_721, "w17r reset req triple"),
            (879_724, "w17r reset commit n=3"),
            (1_144_968, "w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3 pending=0 script=90/90"),
            (1_144_975, "w25fp done: img=1 gen=3 stq=598 mnt=2 wr=1 rd=1 ok=1 mk=1 bksec=172 bkref=0"),
        ] {
            assert!(
                at_line(&log, n).contains(needle),
                "carrier line {n} does not carry {needle}"
            );
        }
    }

    /// The write rode VFS -> ext2 -> bio -> virtio_blk REQ_OUT:
    /// type=1 writes land on ext2 metadata AND the payload sector
    /// inside the gen-0 write window, type=4 is the `sync` flush,
    /// and the writeback delta spans 8 sectors of fs structures --
    /// no single-sector dd signature.
    #[test]
    fn reqout_write_path_verified() {
        let log = read_anchor(CARRIER);
        // REQ_OUT writes in the gen-0 write window.
        for (n, needle) in [
            (333_014, "w11 svc type=1 sector=0x82"),
            (333_022, "w11 svc type=4 sector=0x0"),
            (333_121, "w11 svc type=1 sector=0xac"),
            (333_122, "w11 svc type=1 sector=0x82"),
            (333_123, "w11 svc type=1 sector=0x84"),
            (333_124, "w11 svc type=1 sector=0x86"),
        ] {
            assert!(
                at_line(&log, n).contains(needle),
                "carrier line {n} does not carry {needle}"
            );
        }
        // REQ_IN metadata reads precede the writes in the window.
        assert!(at_line(&log, 332_971).contains("w11 svc type=0 sector=0x82"));
        // The writeback delta: 8 sectors, sector 0xac holds the
        // needle bytes verbatim.
        assert!(at_line(&log, 1_144_943).contains("w22 img wb sec=0xac"));
        assert!(
            at_line(&log, 1_144_943)
                .contains("57323546502d46494c452d4d41524b45522d3265396434633866303135376162"),
            "sector 0xac does not carry the needle bytes"
        );
        assert!(at_line(&log, 1_144_944).contains("w22 img delta_sectors=8 dumped=8"));
        // Gen boundaries: no new writes after gen-0 (ro remount).
        assert!(at_line(&log, 333_667).contains("w22 b1 out=9 wsec=18 flush=2"));
        assert!(at_line(&log, 617_645).contains("w22 b2 out=9 wsec=18 flush=2"));
        assert!(at_line(&log, 879_725).contains("w22 b3 out=9 wsec=18 flush=2"));
        assert!(at_line(&log, 1_144_945)
            .contains("w22 done: img=1 sectors=384 b1_out=9 b1_wsec=18 b1_flush=2"));
    }

    /// Ordering: write-done < cf9 req < commit n=1 < match < commits
    /// n=2/n=3 < done < census -- the persistence chain order is
    /// exactly as claimed.
    #[test]
    fn ordering_write_reset_match() {
        let log = read_anchor(CARRIER);
        let wr = line_idx(&log, "w25fp-wr-done");
        let req1 = line_idx(&log, "w17r reset req cf9");
        let c1 = line_idx(&log, "w17r reset commit n=1");
        let m = line_idx(&log, "w25fp-file-match=1");
        let req2 = line_idx(&log, "w17r reset req kbd");
        let c2 = line_idx(&log, "w17r reset commit n=2");
        let req3 = line_idx(&log, "w17r reset req triple");
        let c3 = line_idx(&log, "w17r reset commit n=3");
        let done = line_idx(&log, "w17r done:");
        let cen = line_idx(&log, "w25fp done:");
        assert!(
            wr < req1
                && req1 < c1
                && c1 < m
                && m < req2
                && req2 < c2
                && c2 < req3
                && req3 < c3
                && c3 < done
                && done < cen,
            "ordering chain broke: wr={wr} req1={req1} c1={c1} m={m} \
             req2={req2} c2={c2} req3={req3} c3={c3} done={done} cen={cen}"
        );
        // Exactly three requests, three commits, one each door.
        assert_eq!(log_lines(&log, "w17r reset req ").len(), 3);
        assert_eq!(log_lines(&log, "w17r reset commit ").len(), 3);
        // The match line lands strictly inside gen-1 (after commit 1,
        // before req 2).
        assert_eq!(log_lines(&log, "w25fp-file-match=1").len(), 1);
    }

    /// Census fields reparse: stq=598 = gen-0 250B + gen-1 348B
    /// (re-derived from the shipped script bytes in source); mnt=2
    /// counts both `w25fp-mnt-rc=0` lines; wr/rd/ok/mk one each.
    #[test]
    fn census_fields_reparse() {
        let leg = read_anchor(LEG_RS);
        // Gen-0 script verbatim (source carries `\n` escapes).
        let g0_src = "echo w25fp-g0-start\\nmkdir -p /mnt/data\\nmount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data\\nrc=$?\\necho W25FP-FILE-MARKER-2e9d4c8f0157ab > /mnt/data/f\\nsync\\necho w25fp-mnt-rc=$rc w25fp-wr-done > /dev/hvc0\\n";
        assert!(leg.contains(g0_src), "gen-0 script bytes drifted");
        // Gen-1 script verbatim: ro mount + cat + compare + verdict.
        let g1_src = "echo w25fp-g1-start\\nmkdir -p /mnt/data\\nmount -t ext2 -o ro /dev/vda1 /mnt/data || mount -t ext4 -o ro /dev/vda1 /mnt/data || mount -o ro /dev/vda1 /mnt/data\\nrc=$?\\ncat /mnt/data/f > /dev/hvc0\\nif [ \\\"$(cat /mnt/data/f)\\\" = \\\"W25FP-FILE-MARKER-2e9d4c8f0157ab\\\" ]; then M=1; else M=0; fi\\necho w25fp-mnt-rc=$rc w25fp-file-match=$M w25fp-rd-done > /dev/hvc0\\n";
        assert!(leg.contains(g1_src), "gen-1 script bytes drifted");
        // Byte totals -> stq=598 (re-derived from the same strings
        // the source pins, with escapes resolved).
        let g0 = "echo w25fp-g0-start\nmkdir -p /mnt/data\nmount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data\nrc=$?\necho W25FP-FILE-MARKER-2e9d4c8f0157ab > /mnt/data/f\nsync\necho w25fp-mnt-rc=$rc w25fp-wr-done > /dev/hvc0\n";
        let g1 = "echo w25fp-g1-start\nmkdir -p /mnt/data\nmount -t ext2 -o ro /dev/vda1 /mnt/data || mount -t ext4 -o ro /dev/vda1 /mnt/data || mount -o ro /dev/vda1 /mnt/data\nrc=$?\ncat /mnt/data/f > /dev/hvc0\nif [ \"$(cat /mnt/data/f)\" = \"W25FP-FILE-MARKER-2e9d4c8f0157ab\" ]; then M=1; else M=0; fi\necho w25fp-mnt-rc=$rc w25fp-file-match=$M w25fp-rd-done > /dev/hvc0\n";
        assert_eq!(g0.len(), 250, "gen-0 byte total drifted");
        assert_eq!(g1.len(), 348, "gen-1 byte total drifted");
        assert_eq!(g0.len() + g1.len(), 598, "stq recount drifted");
        // Census verdict fields on the carrier.
        let log = read_anchor(CARRIER);
        let cen = at_line(&log, 1_144_975);
        for f in [
            "img=1",
            "gen=3",
            "stq=598",
            "mnt=2",
            "wr=1",
            "rd=1",
            "ok=1",
            "mk=1",
            "bksec=172",
            "bkref=0",
        ] {
            assert!(cen.contains(f), "census missing {f}");
        }
        assert_eq!(log_lines(&log, "w25fp-mnt-rc=0").len(), 2);
        assert_eq!(log_lines(&log, "w25fp-wr-done").len(), 1);
        assert_eq!(log_lines(&log, "w25fp-rd-done").len(), 1);
        assert_eq!(log_lines(&log, "W25FP-FILE-MARKER-2e9d4c8f0157ab").len(), 1);
    }

    /// bksec/bkref semantics: the live-backing scan is gated on
    /// `w11_present && w22_img_len != 0`, the pristine-member scan
    /// loops `w22_img_ref_va`, and the stock-cpio control run emits
    /// the all-zero census with `bksec=none` -- a stubbed leg
    /// provably changes the fields.
    #[test]
    fn bksec_bkref_and_negative_check() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25FP_NEEDLE: &[u8] = b\"W25FP-FILE-MARKER-2e9d4c8f0157ab\"",
            "w25fp_find(W11_DISK_VA, w22_img_len)",
            "w22_img_ref_va != 0 && w22_img_len != 0",
            "w25fp_find(w22_img_ref_va + at, w22_img_len - at)",
        ] {
            assert!(leg.contains(needle), "backing-scan wiring missing {needle}");
        }
        // Stock-cpio control: no staged image -> all-zero census.
        let stock = read_anchor(STOCKCPIO);
        let cen = log_lines(&stock, "w25fp done:");
        assert_eq!(cen.len(), 1, "stockcpio census count drifted");
        for f in [
            "img=0",
            "mnt=0",
            "wr=0",
            "rd=0",
            "ok=0",
            "mk=0",
            "bksec=none",
        ] {
            assert!(cen[0].contains(f), "stockcpio census missing {f}");
        }
    }

    /// Feed pacing: one byte per `rdai_armed && rx_claimed &&
    /// wire_pending()==0 && LSR_DR==0` window at BOTH feed sites,
    /// and the w21 door waits `w25fp_script_off == len` at BOTH
    /// sites -- the generation's file work precedes its reset door.
    #[test]
    fn feed_pacing_and_door_gate() {
        let leg = read_anchor(LEG_RS);
        // Two feed sites and two door gates (+ one fed latch).
        assert_eq!(
            leg.matches("w25fp_script_off < ").count(),
            2,
            "w25fp feed-site count drifted"
        );
        assert_eq!(
            leg.matches("w25fp_script_off == ").count(),
            3,
            "w25fp door-gate + fed-latch count drifted"
        );
        // The pacing predicate rides both sites.
        for needle in [
            "rdai_armed()",
            "rx_claimed()",
            "wire_pending() == 0",
            "uart16550::LSR_DR == 0",
            "queue_staged(&w25fp_script[w25fp_script_off..w25fp_script_off + 1])",
            "w25fp_stq += n as u64",
        ] {
            assert!(leg.contains(needle), "pacing wiring missing {needle}");
        }
    }

    /// The probe-drop justification reproduces: the all-5-dropped
    /// control dead-parks at exits=6693 verbatim.
    #[test]
    fn probe_drop_dead_park_verbatim() {
        let log = read_anchor(DROPPED);
        let hits = log_lines(&log, "exits=6693");
        assert!(!hits.is_empty(), "dead-park exits=6693 absent");
        assert!(
            hits.iter().any(|l| l.contains("w4 run done")),
            "dead-park w4-done line absent"
        );
        // And the canonical run's own window print.
        let log = read_anchor(CARRIER);
        assert!(log.contains("payload window staged: 4084 pages"));
        assert!(at_line(&log, 12_709).contains("map_range gpa=0x100000 pages=3540"));
        assert!(at_line(&log, 12_722).contains("w19sb member snap=3540p"));
    }

    /// Every companion artifact matches the sidecar's recorded
    /// sha256 + byte size, and the denial lines are verbatim.
    #[test]
    fn companion_artifacts_verbatim() {
        for (path, sha, bytes) in [
            (
                DENIED135,
                "2bea4b64feecd0071fc3d5e33c547fb2f07be69bae7dc48f2c9e48487cb43153",
                13_392,
            ),
            (
                DENIED136,
                "b70abe58cfc15c07ab078dcf90f81ff16817351d222fec01073a673c9e04bc9d",
                13_555,
            ),
            (
                PACKED_V2,
                "91c122e3aa3b57f0cbd5a74c6e6a3910e34d56c28e18269d1b80b9fe1f36e374",
                75_815_193,
            ),
            (
                STOCKCPIO,
                "dc2adfefcd7493185152e9a012b0612056fe618f9565dc6c6867dbd90859abe1",
                80_860_017,
            ),
            (
                DROPPED,
                "9336058113e180483d56196ec15ab6c902e8c402ab77b33db068d2d1be4e09c5",
                3_906_171,
            ),
            (
                MARKER_BOUND,
                "07a9238c3a0fefa6bca73839b4d8eaae1db6d1f2da512e7d55f85135220483e2",
                22_771_552,
            ),
        ] {
            assert_eq!(sha256(path), sha, "{path} sha256 drifted");
            assert_eq!(
                std::fs::metadata(repo_root().join(path)).unwrap().len(),
                bytes,
                "{path} size drifted"
            );
        }
        let d135 = read_anchor(DENIED135);
        assert!(d135.contains("staging demand 135 exceeds declared span 3888..4022; denied"));
        let d136 = read_anchor(DENIED136);
        assert!(d136.contains("staging demand 136 exceeds declared span 3888..4023; denied"));
    }

    /// The vmm_smoke spec's stage_demand machinery is intact: the
    /// per-PT_LOAD page-span counter, the +16 stack + DDENV demand,
    /// and the `stage_demand_fits` refusal all present.
    #[test]
    fn stage_demand_machinery_intact() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "fn elf_load_pages",
            "let stage_demand = elf_pages + domain_stack_pages(spec) + 1",
            "stage_demand_fits",
            "exceeds declared span",
            "elf_name: \"vmm_smoke.elf\"",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        let claim = read_anchor("init/src/loader/claim_span.rs");
        assert!(claim.contains("pub fn stage_demand_fits"));
        // The shipped member is the FEATURED build: the run script
        // forwards VMM_SMOKE_FEATURES to cargo and the whole hvc0
        // door sits behind the gate.
        let run = read_anchor(RUN_SH);
        assert!(run.contains("VMM_SMOKE_FEATURES") && run.contains("--features"));
        let toml = read_anchor(VMM_TOML);
        assert!(toml.contains("w22-virtio-console = []"));
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.matches("cfg(feature = \"w22-virtio-console\")").count() > 50,
            "console cfg-gate count drifted"
        );
    }

    /// Merge scope: the production delta inside
    /// kernel/src/shared/init/libveridian is exactly
    /// `init/src/loader.rs`; vmm_smoke + tools carry the declared
    /// test-domain and pack-script deltas.
    #[test]
    fn impl_scope_verified() {
        let prod = diff_names(
            "0145bbc33^1",
            "0145bbc33",
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "vmm_smoke",
                "tools",
            ],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-fileio-initramfs.sh".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "merge production delta drifted from the declared set"
        );
        // The loader delta is the stage_span re-aim + provenance.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        // The loader census arm tracks the live recount.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_194"));
        let wc = Command::new("wc")
            .args(["-l", LOADER_RS])
            .current_dir(repo_root())
            .output()
            .expect("wc runs");
        let live: u64 = String::from_utf8_lossy(&wc.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(live, 5_194, "loader arm drifted from live recount");
    }

    /// Rev-lane bookkeeping: review doc, evidence files, sidecar,
    /// TRACK-U rev row, lib.rs admits, .gitignore negations,
    /// successor_admits, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-fileio-persist/evidence-slices.log",
            "kernel/logs/rev-w25-fileio-persist/source-audit.log",
            "kernel/logs/rev-w25-fileio-persist/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_fileio_persist\""));
        assert!(lib.contains("| w25-fileio-persist-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fileio-persist-rev |"));
        assert!(tracker.contains("| w25-fileio-persist |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-fileio-persist/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_fileio_persist;"));
        assert!(successor_admits("| w25-fileio-persist-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25FP-REV-1 (C): the union stage_span band is 4 slots
    /// short for the member the lane's invocation ships. The
    /// integrator re-measured the FEATURELESS union ELF
    /// (119 PT_LOAD = 96+13+10, demand 136, `limit: 4024`), but the
    /// recorded carrier invocation builds
    /// `--features w22-virtio-console` (the entire hvc0 door is
    /// cfg-gated, so the canonical run could only have been the
    /// featured build). Re-measured on this tree, the featured
    /// union ELF is 123 PT_LOAD (99+13+11) -> stage_demand =
    /// 123 + 16 + 1 = 140 > declared 136 -> `stage_demand_fits`
    /// refuses `vmm_smoke.elf` on the merge tip (the same denial
    /// shape the lane's own denied-stage* companions record).
    /// FIXED: the vmm_smoke spec's `stage_span` band width covers
    /// the featured union demand (`limit - base >= 140`, i.e.
    /// `limit: 4028` or wider) and the provenance names the
    /// featured re-measure.
    #[test]
    fn defect_C_w25fp_rev1_stage_span_band() {
        let loader = read_anchor(LOADER_RS);
        // Re-anchor (stays green): the spec + machinery are here.
        let name = line_idx(&loader, "elf_name: \"vmm_smoke.elf\"");
        let rest: String = loader.lines().skip(name).collect::<Vec<_>>().join("\n");
        let span = rest
            .find("stage_span: SlotSpan")
            .expect("vmm stage_span present");
        let window = &rest[span..span + 400];
        let parse = |key: &str| -> u64 {
            let at = window.find(key).unwrap_or_else(|| panic!("{key} missing"));
            window[at + key.len()..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '_')
                .collect::<String>()
                .replace('_', "")
                .parse()
                .expect("numeric literal")
        };
        let base = parse("base:");
        let limit = parse("limit:");
        assert_eq!(base, 3_840, "vmm stage_span base drifted");
        // FIXED surface: the band must cover the featured union
        // demand (123 PT_LOAD + 16 stack + DDENV = 140). The
        // featureless figure (119/136) the merge recorded does not
        // describe the artifact `VMM_SMOKE_FEATURES=w22-virtio-console`
        // produces -- the canonical carrier's own hvc0 traffic
        // proves the member ships featured.
        assert!(
            limit - base >= 140,
            "vmm_smoke stage_span band {}..{} ({} slots) is short of the \
             featured union demand 140 -- the recorded carrier \
             invocation (VMM_SMOKE_FEATURES=w22-virtio-console) \
             produces a 123-PT_LOAD member whose staging demand \
             the loader denies at the tip",
            base,
            limit,
            limit - base,
        );
    }

    /// F-W25FP-REV-2 (n): stale `umount` step on two authored
    /// surfaces. The shipped `W25FP_GEN_SCRIPTS[0]` runs
    /// `echo > f` + `sync` and nothing more (the leg comment
    /// itself says "no umount rides the path"); the impl pin's
    /// doc header claims `` `sync` + `umount` `` and the lib.rs
    /// END comment claims "sync + umount through VFS". FIXED:
    /// neither surface names umount as a shipped step.
    #[test]
    fn defect_n_w25fp_rev2_umount_claim() {
        // Re-anchor (stays green): the shipped script has no umount.
        let leg = read_anchor(LEG_RS);
        let scripts = line_idx(&leg, "const W25FP_GEN_SCRIPTS");
        let block: String = leg
            .lines()
            .skip(scripts)
            .take(8)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !block.contains("umount"),
            "the shipped gen script block gained an umount?"
        );
        // FIXED surface: the impl pin header drops the backticked
        // `umount` step and the lib.rs END comment drops the
        // "umount through VFS" clause.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("`umount`"),
            "impl pin doc header still lists `umount` as a shipped step"
        );
        let lib = read_anchor(LIB_RS);
        let decl = line_idx(&lib, "pub mod r_w25_fileio_persist;");
        let comment: String = lib
            .lines()
            .skip(decl.saturating_sub(30))
            .take(30)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !comment.contains("umount through VFS"),
            "lib.rs END comment still claims sync + umount through VFS"
        );
    }

    /// F-W25FP-REV-3 (n): the doc's "verbatim landmarks" section
    /// quotes two field-collapsed strings absent from the
    /// committed log: `commit=3 gen=3` (the real line carries
    /// `defer=2 refused=0` between) and `commit n=1 gen=1` (the
    /// real line carries `@exits=58907`). FIXED: the doc quotes
    /// the lines verbatim or marks the elision -- the collapsed
    /// forms cannot survive the fix.
    #[test]
    fn defect_n_w25fp_rev3_verbatim_quotes() {
        // Re-anchor (stays green): the real lines are verbatim.
        let log = read_anchor(CARRIER);
        assert!(!log.contains("commit=3 gen=3"));
        assert!(!log.contains("commit n=1 gen=1"));
        assert!(log.contains("commit=3 defer=2 refused=0 gen=3"));
        assert!(log.contains("w17r reset commit n=1 @exits=58907 gen=1"));
        // FIXED surface: the lane doc drops the collapsed forms.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("commit=3 gen=3"),
            "lane doc still quotes the field-collapsed `commit=3 gen=3` \
             as a verbatim landmark"
        );
        assert!(
            !doc.contains("commit n=1 gen=1"),
            "lane doc still quotes the field-collapsed `commit n=1 gen=1` \
             as a verbatim landmark"
        );
    }

    /// F-W25FP-REV-4 (n): payload-window arithmetic contradicts
    /// the carrier's own loader print. Doc + TRACK-U + pack script
    /// claim 3,545 kernel + 543 archive = 4,088 <= 4,095; the
    /// committed print says `payload window staged: 4084 pages`
    /// (:12432) with the kernel member at 3,540 pages verbatim
    /// (:12709 `pages=3540`, :12722 `snap=3540p`) -> real =
    /// 3,540 + 544 = 4,084. The pack script's own header comment
    /// even says 3540. FIXED: name the committed figures.
    #[test]
    fn defect_n_w25fp_rev4_payload_arith() {
        // Re-anchor (stays green): the loader's own print + the
        // member page counts.
        let log = read_anchor(CARRIER);
        assert!(at_line(&log, 12_432).contains("payload window staged: 4084 pages"));
        assert!(at_line(&log, 12_709).contains("pages=3540"));
        assert!(at_line(&log, 12_722).contains("snap=3540p"));
        // FIXED surface: the stale figures leave the authored
        // surfaces and the real total lands in the doc.
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("3545"),
            "pack script still carries the stale kernel-page figure 3545 \
             (the committed member is 3540 pages, 4084 - 544)"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("3,545"),
            "lane doc still claims the kernel member is 3,545 pages"
        );
        assert!(
            doc.contains("4,084") || doc.contains("4084"),
            "lane doc never names the committed staged figure 4,084"
        );
    }

    /// F-W25FP-REV-5 (n): the TRACK-U impl row misquotes the
    /// committed record: `/mnt.data` x2 (real `/mnt/data`),
    /// `3888..4023` for the 135-denial (denied-stage135.log says
    /// `3888..4022` -- 4023 was the 136-denial's bound), `limit:
    /// 4023 -> 4024` (lane diff 4022 -> 4024, merge diff
    /// 4027 -> 4024), `95+13+11` for the union (real: 96+13+10
    /// featureless / 99+13+11 featured), and "all
    /// `w22-virtio-console`-gated" (needle/find/tallies/census
    /// print are unconditional -- w25fp strings live in the
    /// featureless ELF). FIXED: verbatim values + honest gating.
    #[test]
    fn defect_n_w25fp_rev5_tracku_row() {
        // Re-anchor (stays green): the w25fp machinery compiles
        // unconditionally -- the `w22-virtio-console` gate wraps
        // ONLY the sink-fold block, and the census print sits
        // outside it (w25fp strings live in the featureless ELF).
        let leg = read_anchor(LEG_RS);
        let gate_block =
            "#[cfg(feature = \"w22-virtio-console\")]\n    {\n        w25fp_mnt += w22_sink.w25fp_mnt;";
        assert!(
            leg.contains(gate_block),
            "the console gate no longer wraps only the w25fp sink-fold"
        );
        let cen = line_idx(&leg, "w25fp done:");
        let prev = leg.lines().nth(cen - 1).unwrap_or("");
        assert!(
            prev.trim() == "}" || !prev.contains("cfg(feature"),
            "w25fp census print drifted behind a feature gate"
        );
        // FIXED surface: the impl row loses the misquotes.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-fileio-persist |"))
            .expect("impl row present");
        for bad in [
            "/mnt.data",
            "3888..4023",
            "4023 -> 4024",
            "95+13+11",
            "all `w22-virtio-console`-gated",
        ] {
            assert!(
                !row.contains(bad),
                "TRACK-U impl row still carries the misquote {bad}"
            );
        }
    }

    /// F-W25FP-REV-6 (n): doc + sidecar + TRACK-U present
    /// `mount -t ext2 /dev/vda1 /mnt/data` as the bound mount. The
    /// shipped script runs `mount -t ext2 ... || mount -t ext4 ...
    /// || mount ...`, and the sibling lane's verbatim .config
    /// resolution for the same bzImage lineage records
    /// `# CONFIG_EXT2_FS is not set` -- `mnt-rc=0` does not
    /// attribute which arm bound the volume. FIXED: the lane doc
    /// names the fallback chain.
    #[test]
    fn defect_n_w25fp_rev6_mount_arm() {
        // Re-anchor (stays green): the shipped chain verbatim.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains(
            "mount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data"
        ));
        // FIXED surface: the doc names the ext4 fallback.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("-t ext4"),
            "lane doc still presents `-t ext2` as the mount without \
             the shipped `|| mount -t ext4 || mount` fallback chain"
        );
    }

    /// F-W25FP-REV-7 (n):
    /// `carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log`
    /// is byte-identical to `carrier-debug-packed-v2.log` (same
    /// sha256 `91c122e3...`, same 75,815,193 B; `cmp` clean) yet
    /// the doc lists it as a separate evidence record. FIXED:
    /// the duplicate is removed, or the doc admits it is an
    /// identical copy.
    #[test]
    fn defect_n_w25fp_rev7_dup_log() {
        // Re-anchor (stays green): the pair is identical today.
        assert_eq!(
            sha256(PACKED_V2),
            "91c122e3aa3b57f0cbd5a74c6e6a3910e34d56c28e18269d1b80b9fe1f36e374"
        );
        if repo_root().join(BKSEC_VAR).exists() {
            assert_eq!(sha256(BKSEC_VAR), sha256(PACKED_V2));
        }
        // FIXED surface: gone, or honestly named a copy.
        let doc = read_anchor(LANE_DOC);
        let alias = doc
            .lines()
            .find(|l| l.contains("bksec172-probe-dropped-variants"))
            .map(|l| l.contains("identical") || l.contains("copy") || l.contains("alias"))
            .unwrap_or(true);
        assert!(
            !repo_root().join(BKSEC_VAR).exists() || alias,
            "the byte-identical duplicate log still rides under a \
             separate evidence name"
        );
    }
}
