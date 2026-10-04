//! Lane `rev-w25-blk-write-path`: the hostile independent review of
//! `w25-blk-write-path` (impl tip `cf88d0cc1` = P2 of merge
//! `68a5f5ce6cce5a7adbe2a690e37cb062576c8d74`, the
//! `wave1/integration` tip this review cut from; impl's own base /
//! branch point `3553b3468d69b83d7ed55d5bf363f10234d9808b`).
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor / 4 notes.
//! Review doc `docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md`; evidence
//! `kernel/logs/rev-w25-blk-write-path/`.
//!
//! Green re-derivation pins cover the claims that held up byte-exact
//! against the committed carrier (sha256
//! `2c33001466336cedf3a8ad9f0ad9e77a94c991283212240574bca5060a297925`,
//! 132,159 lines -- matches `.cmd.txt`/sidecar):
//!
//! - the REQ_OUT chain is a real guest write: `pre` (:72698) ->
//!   `w11 svc type=1 sector=0x40` (:72711, irq injected :72710)
//!   -> `wr rc=4096` (:74571) -- the model completed the chain
//!   before pwrite returned; `out=1` means it is the only REQ_OUT.
//! - the write reaches the image-backed frames, not a shadow:
//!   `W11Disk::write` is one `copy_nonoverlapping` into
//!   `W11_DISK_VA + sector*512` -- the same frames `read` serves and
//!   `w22 img wb` diffs; `delta_sectors=8 dumped=8` + all 8 sectors
//!   dumped verbatim, and `pat=8` re-derives the fill inside live
//!   frames (`i = (sec-64)*512+j`, `i<7 -> "W25WRIT"[i]` else
//!   `0x40+(i&0x3f)`).
//! - the status byte is honest: `STATUS_S_OK` flips to `IOERR` only
//!   on backend `Err`, lands at `tail.addr+len-1`, and every `fail()`
//!   latches `NEEDS_RESET` behind a named error -- `ok=6 ioerr=0`.
//! - the read-back is a true re-read: `backend.read` per sector of
//!   the same live frames, `O_DIRECT` granted (`od=1`), the shifted
//!   window (60..75) defeats any same-offset echo, `match=1`.
//! - every malformed chain shape is a named routed error: queue.rs
//!   carries 9 indirect/cycle errors, blk.rs 7 request errors.
//! - the indirect shell is counted: `facc=0x130000200` (bit 28
//!   negotiated), flush `descs=3` = shell+hdr+status, write
//!   `descs=4` = shell+hdr+ONE data desc+status, `dsc=23`.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25bwp_rev1_first_time_falsified` -- "proven e2e for
//!   the first time" / "the guest itself never pushed a byte through
//!   its block layer" / "model-side writes only" is falsified by the
//!   merged `w21-blk-write` record (guest pwrite -> `w11 svc type=1`
//!   -> fsync -> read-back `match=1` already proven e2e). Five
//!   surfaces carry it: lane doc, impl pin docstring, TRACK-U row,
//!   lib.rs END decl, sidecar LANE line. FIXED: each surface names
//!   the prior w21 proof or drops the claims.
//! - `defect_n_w25bwp_rev2_wb_head_misquote` -- sidecar quotes the wb
//!   head `5732355752495454` ("byte-for-byte"); the committed dump is
//!   `5732355752495447` (`W25WRIT` + fill byte 0x47). FIXED: the
//!   sidecar carries the committed bytes or drops the quote.
//! - `defect_n_w25bwp_rev3_descs_enumeration` -- sidecar enumerates
//!   "(4 descs: hdr+data+data+status)" -- two data descs; the
//!   carrier's own flush `descs=3` proves the shell is counted, so
//!   the write is shell + hdr + ONE data desc + status. FIXED: the
//!   enumeration names the shell or the single data desc.
//! - `defect_n_w25bwp_rev4_tracker_test_count` -- the TRACK-U row
//!   says "7 tests"; the impl pin compiles 8 `#[test]` fns (the
//!   sidecar itself says 8). FIXED: the row's count equals the pin
//!   file's compiled count.
//! - `defect_n_w25bwp_rev5_w16intx_miscite` -- sidecar cites
//!   `w16intx done` at `(:132136)`; :132136 is `w16 done:
//!   pf_exits=42` (`w16intx done` sits at :132138). FIXED: the cite
//!   names the real line or drops it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const PERSONA: &str = "tools/linux-guest/src/w25-blk-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_BLK_WRITE_PATH.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-blk-write-path.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_blk_write_path.rs";
    const W21_DOC: &str = "docs/tracku/W21_BLK_WRITE.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-blk-write-path.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const CARRIER_LOG: &str = "kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.cmd.txt";
    const CARRIER_SHA: &str = "2c33001466336cedf3a8ad9f0ad9e77a94c991283212240574bca5060a297925";
    /// wave1/integration tip this review cut from (the impl merge).
    const MERGE_TIP: &str = "68a5f5ce6cce5a7adbe2a690e37cb062576c8d74";
    /// The impl lane's own base (branch point / merge-base).
    const IMPL_BASE: &str = "3553b3468d69b83d7ed55d5bf363f10234d9808b";
    /// The impl lane tip (merge P2).
    const IMPL_TIP: &str = "cf88d0cc1";

    /// Last line containing `marker` (the run's final census).
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Pull `key=` fields out of one census line, u64.
    fn field(line: &str, name: &str) -> u64 {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == name.trim_end_matches('=') {
                    return v
                        .split(',')
                        .next()
                        .unwrap_or("0")
                        .parse::<u64>()
                        .unwrap_or(0);
                }
            }
        }
        0
    }

    /// First line index (0-based) containing `needle`.
    fn line_idx(log: &str, needle: &str) -> usize {
        log.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// `git show <rev>:<path>` -> file contents at that rev.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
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

    /// `git log --first-parent --no-merges --name-only --format=
    /// <from>..HEAD` -> files touched by lane-authored non-merge
    /// commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    /// The TRACK-U impl row line (the rev row is a different line).
    fn impl_tracker_row() -> String {
        read_anchor(TRACKER)
            .lines()
            .find(|l| l.starts_with("| w25-blk-write-path |"))
            .unwrap_or("")
            .to_string()
    }

    /// Normalize a surface for wrapped prose: strip `//`/`//!`
    /// comment leaders and collapse whitespace so a claim split
    /// across comment lines still matches its needle.
    fn flat(s: &str) -> String {
        s.replace("//!", " ")
            .replace("//", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and impl sidecar records; the run
    /// completed honestly (terminal marker + teardown present).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 132_159, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            ".cmd.txt lost terminal marker"
        );
        assert!(cmd.contains("marker_misses=0"), ".cmd.txt lost miss count");
        assert!(cmd.contains("exit_status=0"), ".cmd.txt lost exit");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        assert!(side.contains("132159"), "sidecar lost line count");
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown missing"
        );
        assert!(log.contains("w25 blkinit done ok=1"), "done marker missing");
    }

    /// The write scenario's ordering chain, verbatim from the
    /// committed carrier: pre (pristine) -> irq inject -> svc
    /// type=1 (REQ_OUT) -> wr rc=4096 -> svc type=4 (REQ_FLUSH)
    /// -> fsync rc=0 -> two shifted svc reads -> rd rc=8192 ->
    /// match=1 -> imgdelta=1 -> done ok=1 -> delta dump -> w25
    /// census -> post-userspace bound -> teardown.
    #[test]
    fn write_path_scenario_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25 blkinit pre sec=64 n=4096 rc=4096 first=0000000000000000 zero=1",
            "w11 svc type=1 sector=0x40 bytes=4096 status=0 descs=4",
            "w25 blkinit wr sec=64 n=4096 rc=4096 errno=0",
            "w11 svc type=4 sector=0x0 bytes=0 status=0 descs=3",
            "w25 blkinit fsync rc=0 errno=0",
            "w11 svc type=0 sector=0x3c bytes=4096 status=0 descs=4",
            "w11 svc type=0 sector=0x44 bytes=4096 status=0 descs=4",
            "w25 blkinit rd sec=60 n=8192 rc=8192 first=0000000000000000",
            "w25 blkinit match=1",
            "w25 blkinit imgdelta=1",
            "w25 blkinit done ok=1",
            "w22 img delta_sectors=8 dumped=8",
            "w25 done: img=1 out=1 wsec=8 flush=1 wb=8 pat=8 serr=0",
            "w15 post-userspace bound: 8192 kernel exits",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // Ordering: the svc completion precedes the guest marker
        // at every step -- the model finished each chain before
        // the guest's syscall returned. Every needle is unique in
        // the run, so first-occurrence positions form the real
        // order.
        let chain = [
            "blkinit pre sec=64",
            "w11 svc type=1 sector=0x40",
            "blkinit wr sec=64",
            "w11 svc type=4 sector=0x0",
            "blkinit fsync rc=0",
            "w11 svc type=0 sector=0x3c",
            "blkinit rd sec=60",
            "blkinit match=1",
            "blkinit imgdelta=1",
            "blkinit done ok=1",
            "w15 post-userspace bound",
            "w22 img delta_sectors=8 dumped=8",
            "w25 done: img=1",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ];
        let idx: Vec<usize> = chain.iter().map(|n| line_idx(&log, n)).collect();
        assert!(
            idx.iter().all(|&i| i != usize::MAX),
            "ordering chain needle missing: {idx:?}"
        );
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "ordering violated at {:?}", w);
        }
        // The write's completion interrupt is the inject printed
        // immediately before its svc line (:72710 -> :72711).
        let svc_write = line_idx(&log, "w11 svc type=1 sector=0x40");
        assert!(
            log.lines()
                .nth(svc_write - 1)
                .unwrap_or("")
                .contains("w14 irq inject addr=0xfee00000 data=0x25"),
            "write completion irq not adjacent to its svc line"
        );
    }

    /// The write reaches the image-backed frames -- no shadow:
    /// `W11Disk::write` is one `copy_nonoverlapping` into
    /// `off(sector) = va + sector*512` (`va = W11_DISK_VA`) -- the
    /// same VA `read` serves, the same frames `w22 img wb` diffs
    /// at teardown, and the same frames `w25_pattern_sector`
    /// re-derives the fill inside.
    #[test]
    fn write_reaches_backing_no_shadow() {
        let leg = read_anchor(LEG_RS);
        // One-VA disk: off(sector) = va + sector*512; write and
        // read are symmetric slice copies on that same VA.
        for needle in [
            "fn off(&self, sector: u64) -> usize",
            "self.va as usize + (sector * 512) as usize",
            "fn write(&mut self, sector: u64, src: &[u8])",
            "self.off(sector) as *mut u8",
            "fn read(&mut self, sector: u64, dst: &mut [u8])",
            "self.off(sector) as *const u8",
            "copy_nonoverlapping",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The pristine reference the delta diffs against.
        assert!(leg.contains("w22_img_ref_va"), "pristine ref gone");
        // `pat` re-derives the fill inside LIVE frames.
        assert!(
            leg.contains("W11_DISK_VA + sec * blk::SECTOR_BYTES + j"),
            "pat no longer reads live frames"
        );
        let log = read_anchor(CARRIER_LOG);
        // Host-side proof: all 8 diverged sectors dumped verbatim.
        assert!(
            log.contains("w22 img wb sec=0x40 5732355752495447"),
            "sec 0x40 dump head drifted"
        );
        assert!(
            log.contains("w22 img wb sec=0x47 4041424344"),
            "sec 0x47 dump head drifted"
        );
        let wb = log
            .lines()
            .filter(|l| l.contains("w22 img wb sec="))
            .count();
        assert_eq!(wb, 8, "wb dump count drifted");
        assert!(log.contains("w22 img delta_sectors=8 dumped=8"));
        // And the dumps are exactly the written window 0x40..0x47.
        for s in 0x40..=0x47u64 {
            let needle = format!("w22 img wb sec=0x{s:x}");
            assert!(log.contains(&needle), "missing wb dump {needle}");
        }
    }

    /// The status byte is honest: `STATUS_S_OK` written only on
    /// backend success, `STATUS_S_IOERR` only on Err, the byte
    /// lands at `tail.addr + len - 1` (per spec), and every
    /// `fail()` latches `NEEDS_RESET`. On this carrier all six
    /// svc lines report `status=0` and `ok=6 ioerr=0`.
    #[test]
    fn status_byte_honest() {
        let blk = read_anchor(BLK_RS);
        for needle in [
            "let mut status = STATUS_S_OK;",
            "status = STATUS_S_IOERR;",
            "let status_gpa = tail.addr + u64::from(tail.len) - 1;",
            "mem.copy_in(status_gpa, &[status])",
            "fn fail(",
            "set_needs_reset()",
        ] {
            assert!(blk.contains(needle), "blk.rs missing {needle}");
        }
        // `written` credited only for REQ_OUT -- the flush cannot
        // inflate the write census.
        assert!(
            blk.contains("let written = match req_type"),
            "written crediting drifted"
        );
        let log = read_anchor(CARRIER_LOG);
        let svc: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w11 svc type="))
            .collect();
        assert_eq!(svc.len(), 6, "svc line count drifted");
        assert!(
            svc.iter().all(|l| l.contains("status=0")),
            "a chain completed with nonzero status"
        );
        let w14 = last_census(&log, "w14 done: q_live");
        assert_eq!(field(w14, "ok"), 6, "ok drifted");
        assert_eq!(field(w14, "ioerr"), 0, "ioerr drifted");
    }

    /// The read-back is a true re-read: REQ_IN walks
    /// `backend.read` per sector of the same live frames (no
    /// cache layer exists on `W11Disk`), the guest opened
    /// `O_DIRECT` (`od=1`), and the verify window is SHIFTED
    /// (sectors 60..75 -- written bytes sit at the second half),
    /// so `match=1` cannot be a same-offset echo.
    #[test]
    fn readback_true_reread() {
        let blk = read_anchor(BLK_RS);
        assert!(
            blk.contains("backend.read(sec, &mut buf)"),
            "read path gone"
        );
        assert!(blk.contains("mem.copy_in(d.addr + at"), "copy_in gone");
        let leg = read_anchor(LEG_RS);
        // One VA, no cache: read copies the same frames write wrote.
        assert!(leg.contains("self.off(sector) as *const u8"));
        let src = read_anchor(PERSONA);
        for needle in ["O_DIRECT", "VERIFY_SEC", "PROBE_SEC", "pwrite", "pread"] {
            assert!(src.contains(needle), "persona missing {needle}");
        }
        // Shifted constants: probe at 64..71, verify at 60..75.
        assert!(src.contains("VERIFY_SEC 60"), "verify window drifted");
        assert!(src.contains("PROBE_SEC 64"), "probe window drifted");
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w25 blkinit open od=1"),
            "O_DIRECT not granted"
        );
        // The shifted window's head (untouched sectors) reads zeros
        // -- a true re-read, not a pattern replay.
        assert!(
            log.contains("blkinit rd sec=60 n=8192 rc=8192 first=0000000000000000"),
            "shifted read drifted"
        );
        assert!(log.contains("blkinit match=1"), "read-back mismatch");
        // imgdelta: the live window differs from the pristine member.
        assert!(log.contains("blkinit imgdelta=1"), "imgdelta drifted");
    }

    /// Descriptor-chain edge cases are named routed errors, not
    /// silently wrong: queue.rs rejects every malformed indirect /
    /// cyclic shape with a named error; blk.rs rejects every bad
    /// request shape; all route through `fail()` + `NEEDS_RESET`.
    /// The indirect shell is counted in `descs=` (flush `descs=3`
    /// proves it), `facc` negotiates INDIRECT (bit 28), and
    /// `dsc=23` sums every raw descriptor.
    #[test]
    fn chain_edge_cases_routed() {
        let q = read_anchor(QUEUE_RS);
        for needle in [
            "ChainCycle {",
            "IndirectNotNegotiated {",
            "IndirectNextSet {",
            "IndirectLenZero {",
            "IndirectLenNotMultiple {",
            "IndirectAddrMisaligned {",
            "IndirectTableOutOfRange {",
            "IndirectTooLong {",
            "NestedIndirect {",
        ] {
            assert!(q.contains(needle), "queue.rs lost {needle}");
        }
        let blk = read_anchor(BLK_RS);
        for needle in [
            "HeaderBad {",
            "StatusBad {",
            "DataDirection {",
            "FlushWithData {",
            "DataLenNotMultiple {",
            "SectorOutOfCapacity {",
            "MemGap {",
            // The shell: last Direct desc stripped iff any Indirect.
            "any(|d| d.table == TableKind::Indirect)",
            "matches!(d, Some(d) if d.table == TableKind::Direct)",
        ] {
            assert!(blk.contains(needle), "blk.rs lost {needle}");
        }
        let log = read_anchor(CARRIER_LOG);
        // INDIRECT negotiated: bit 28 of facc set + offered.
        let facc_line = log
            .lines()
            .find(|l| l.contains("facc=0x130000200"))
            .expect("facc record");
        assert!(facc_line.contains("offered=0x130000200"), "facc drifted");
        // dsc=23 = 4+4+4+3+4+4 over the six chains, summed live.
        let dsc_sum: u64 = log
            .lines()
            .filter(|l| l.contains("w11 svc type="))
            .map(|l| field(l, "descs"))
            .sum();
        assert_eq!(dsc_sum, 23, "descriptor census drifted");
        let w14 = last_census(&log, "w14 done: q_live");
        assert_eq!(field(w14, "dsc"), 23, "dsc field drifted");
    }

    /// Census honest, field-vs-print-site: `w14 done` members all
    /// equal the count of their svc/irq print sites; `w25 done`
    /// members equal theirs.
    #[test]
    fn census_field_exact() {
        let log = read_anchor(CARRIER_LOG);
        let svc: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w11 svc type="))
            .collect();
        let t = |ty: &str| -> Vec<&&str> {
            svc.iter()
                .filter(|l| l.contains(&format!("type={ty}")))
                .collect()
        };
        // The chain census -- `w14 done:` alone is ambiguous
        // (a `w14 done: msi_delivered` per-function line trails it).
        let w14 = last_census(&log, "w14 done: q_live");
        assert_eq!(field(w14, "chains"), svc.len() as u64, "chains");
        assert_eq!(field(w14, "in"), t("0").len() as u64, "in");
        assert_eq!(field(w14, "out"), t("1").len() as u64, "out");
        assert_eq!(field(w14, "flush"), t("4").len() as u64, "flush");
        let rsec: u64 = t("0").iter().map(|l| field(l, "bytes") / 512).sum();
        let wsec: u64 = t("1").iter().map(|l| field(l, "bytes") / 512).sum();
        assert_eq!(field(w14, "rsec"), rsec, "rsec");
        assert_eq!(field(w14, "wsec"), wsec, "wsec");
        let irq = log
            .lines()
            .filter(|l| l.contains("w14 irq inject addr=0xfee00000 data=0x25"))
            .count() as u64;
        assert_eq!(field(w14, "irq"), irq, "irq");
        assert_eq!(field(w14, "serr"), 0, "serr");
        assert_eq!(field(w14, "reset"), 0, "reset");
        let w25 = last_census(&log, "w25 done:");
        assert_eq!(field(w25, "img"), 1, "img");
        assert_eq!(field(w25, "out"), field(w14, "out"), "w25 out");
        assert_eq!(field(w25, "wsec"), field(w14, "wsec"), "w25 wsec");
        assert_eq!(field(w25, "flush"), field(w14, "flush"), "w25 flush");
        let wb = log
            .lines()
            .filter(|l| l.contains("w22 img wb sec="))
            .count() as u64;
        assert_eq!(field(w25, "wb"), wb, "wb vs dump lines");
        assert_eq!(field(w25, "pat"), 8, "pat");
        assert_eq!(field(w25, "serr"), 0, "w25 serr");
        // w22 done consistent: single boot, run totals.
        let w22 = last_census(&log, "w22 done:");
        assert_eq!(field(w22, "sectors"), 2048, "image sectors");
        assert_eq!(field(w22, "b2_in"), 4, "b2_in");
        assert_eq!(field(w22, "b2_rsec"), 32, "b2_rsec");
    }

    /// Records hold the claimed identities: TRACK-U impl row,
    /// .gitignore negation, loader re-aim + supersession comment,
    /// merge ancestry (impl tip is P2 of the merge; impl base is
    /// the branch point), impl pin test count, sidecar invocation.
    #[test]
    fn records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "W25WRIT",
            "match=1",
            "imgdelta=1",
            "sectors 64..71",
            "w25 done",
            "img=1 out=1 wsec=8 flush=1 wb=8 pat=8 serr=0",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            CARRIER_SHA,
            "132159",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let row = impl_tracker_row();
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w25-blk-write-path/**/*.log"),
            "impl log negation gone"
        );
        let loader = read_anchor(LOADER);
        assert!(loader.contains("4020"), "loader re-aim gone");
        // The volatile records bind to the immutable basis: the row
        // and the census print exist at the merge tip itself.
        let base_tracker = git_show(MERGE_TIP, TRACKER);
        assert!(base_tracker.contains("| w25-blk-write-path |"));
        let base_leg = git_show(MERGE_TIP, LEG_RS);
        assert!(
            base_leg.contains("w25 done:"),
            "merge tip lost census print"
        );
        assert!(base_leg.contains("w25_pattern_sector"));
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 8, "impl pin test count drifted");
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        assert!(
            is_ancestor(IMPL_BASE, IMPL_TIP),
            "impl base not in impl ancestry"
        );
    }

    /// Scope pins: the impl production delta is exactly
    /// linux_leg.rs + tools/linux-guest x2 + init/src/loader.rs
    /// (test domain + sanctioned loader re-aim; zero
    /// kernel/src/shared bytes), and this rev lane authors zero
    /// production bytes.
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(IMPL_BASE, IMPL_TIP, &["kernel/src", "shared"]);
        assert!(prod.is_empty(), "impl touched kernel/src/shared: {prod:?}");
        let code = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert_eq!(
            code,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-blk-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-blk-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl code scope drifted: {code:?}"
        );
        let rev = lane_authored_names(
            MERGE_TIP,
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
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negations, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-blk-write-path/evidence-slices.log",
            "kernel/logs/rev-w25-blk-write-path/source-audit.log",
            "kernel/logs/rev-w25-blk-write-path/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_blk_write_path\""));
        assert!(lib.contains("| w25-blk-write-path-rev |"));
        assert!(lib.contains("pub mod r_rev_w25_blk_write_path;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-blk-write-path-rev |"));
        assert!(tracker.contains("| w25-blk-write-path |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-blk-write-path/**/*.log",
            "!kernel/logs/rev-w25-blk-write-path/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w25_blk_write_path;"));
        assert!(successor_admits("| w25-blk-write-path-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces --------

    /// F-W25BWP-REV-1 (m): the novelty premise "proven e2e for
    /// the first time" / "the guest itself never pushed a byte
    /// through its block layer" / "prior legs proved ...
    /// model-side writes only" is falsified by the merged
    /// `w21-blk-write` record: its doc + carrier already prove a
    /// guest `O_RDWR|O_DIRECT` pwrite -> `w11 svc type=1` REQ_OUT
    /// -> fsync REQ_FLUSH -> read-back `match=1` on the same
    /// device model. The claim stands on five surfaces: lane
    /// doc, impl pin docstring, TRACK-U impl row, lib.rs
    /// END-decl comment, sidecar LANE line. What is actually
    /// new: first write into the IMAGE-BACKED store + host-side
    /// writeback proof + shifted-window re-read. FIXED
    /// (fix-agnostic): each carrying surface names the prior
    /// w21 proof or drops the first-time/never claims.
    #[test]
    fn defect_m_w25bwp_rev1_first_time_falsified() {
        // Re-anchor the refutation: the merged w21 record proves
        // the guest write datapath before this lane.
        let w21 = read_anchor(W21_DOC);
        assert!(w21.contains("w11 svc type=1"), "w21 REQ_OUT gone");
        assert!(w21.contains("match=1"), "w21 read-back gone");
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-blk-write |"), "w21 row gone");
        // The overclaimed atoms (whitespace-normalized so wrapped
        // comment lines still match).
        fn overclaims(f: &str) -> bool {
            f.contains("for the first time")
                || f.contains("never pushed a byte")
                || f.contains("model-side writes only")
                || f.contains("never the write service")
        }
        let names_w21 = |f: &str| f.contains("w21") || f.contains("W21");
        // FIXED: every carrying surface names the prior proof or
        // drops the claims.
        let lib = read_anchor(LIB_RS);
        let decl_at = lib
            .find("pub mod r_w25_blk_write_path;")
            .expect("impl END decl");
        let decl_window = flat(&lib[decl_at.saturating_sub(900)..decl_at]);
        let surfaces = [
            ("lane doc", flat(&read_anchor(LANE_DOC))),
            ("impl pin", flat(&read_anchor(IMPL_PIN))),
            ("TRACK-U impl row", flat(&impl_tracker_row())),
            ("lib.rs END decl", decl_window),
            ("impl sidecar", flat(&read_anchor(LANE_SIDECAR))),
        ];
        for (name, s) in surfaces {
            assert!(
                !overclaims(&s) || names_w21(&s),
                "{name} still claims the write datapath for the first \
                 time without naming the prior w21-blk-write proof"
            );
        }
    }

    /// F-W25BWP-REV-2 (n): the sidecar quotes the wb dump head as
    /// `5732355752495454` " = `W25WRIT` byte-for-byte"; the
    /// committed dump at :132118 is `5732355752495447` (`W25WRIT`
    /// + fill byte `0x40+(7&0x3f)` = 0x47). A misquote of the
    /// lane's own evidence. FIXED: the sidecar carries the
    /// committed bytes or drops the quote.
    #[test]
    fn defect_n_w25bwp_rev2_wb_head_misquote() {
        // Re-anchor the real bytes in the committed carrier.
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w22 img wb sec=0x40 5732355752495447"),
            "committed wb head drifted"
        );
        // FIXED: the false quote is gone.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("5732355752495454"),
            "sidecar still quotes the wrong wb head 5732355752495454"
        );
    }

    /// F-W25BWP-REV-3 (n): the sidecar enumerates the write chain
    /// "(4 descs: hdr+data+data+status)" -- two data descriptors.
    /// The carrier falsifies it: the flush's `descs=3` (:74584)
    /// is shell+hdr+status, proving `c.descs` counts the indirect
    /// shell (INDIRECT negotiated, `facc` bit 28); the write's
    /// `descs=4` is therefore shell + hdr + ONE 4 KiB data desc +
    /// status. FIXED: the enumeration names the shell or the
    /// single data desc.
    #[test]
    fn defect_n_w25bwp_rev3_descs_enumeration() {
        // Re-anchor: descs= counts the shell (flush = 3 reals
        // incl. shell; a direct flush would print 2).
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w11 svc type=4 sector=0x0 bytes=0 status=0 descs=3"),
            "flush descs drifted"
        );
        assert!(log.contains("facc=0x130000200"), "facc record gone");
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("hdr+data+data+status"),
            "sidecar still enumerates two data descs"
        );
    }

    /// F-W25BWP-REV-4 (n): the TRACK-U row records "7 tests"; the
    /// impl pin compiles 8 `#[test]` fns (the lane's own sidecar
    /// says 8). FIXED: the row's count equals the pin file's
    /// compiled count, recomputed live.
    #[test]
    fn defect_n_w25bwp_rev4_tracker_test_count() {
        let n = read_anchor(IMPL_PIN).matches("#[test]").count();
        assert_eq!(n, 8, "re-anchor: impl pin count drifted");
        let row = impl_tracker_row();
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            row.contains(&format!("{n} tests")),
            "TRACK-U row's test count disagrees with the impl pin \
             ({n} #[test] fns)"
        );
    }

    /// F-W25BWP-REV-5 (n): the sidecar cites `w16intx done:
    /// vec30=0 noirq=2` at `(:132136)`; :132136 is `w16 done:
    /// pf_exits=42` -- the cited line sits at :132138. FIXED:
    /// the cite names the real line (or drops it).
    #[test]
    fn defect_n_w25bwp_rev5_w16intx_miscite() {
        // Re-anchor: the log's :132136 is not the w16intx line.
        let log = read_anchor(CARRIER_LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert!(
            lines[132135].contains("w16 done: pf_exits=42"),
            "log :132136 drifted"
        );
        assert!(
            lines[132137].contains("w16intx done:"),
            "log :132138 drifted"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains(":132136"),
            "sidecar still miscites w16intx done at :132136"
        );
    }
}
