//! CORRECTIVE leg -- lane `corr-w25-mount-fs` closing the four
//! findings of the hostile review `rev-w25-mount-fs` (verdict
//! REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W25-MOUNT-FS.md`, merged at
//! `d7777a35a`; this lane branched off `wave1/integration` at
//! that tip). The `defect_{m,n}_w25mf_rev{1..4}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mount_fs.rs` assert
//! the corrected states; the closures land with zero edits to
//! the review pin file's `defect_*` assertions and zero edits
//! to the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-mount-fs)` section closes the report).
//!
//! Findings + closures:
//!  F-W25MF-REV-1 (m) -- the impl sidecar's SECOND PASS
//!      claimed "0 healed; 85 newly-red" beside totals that
//!      required newly - healed = 24; the committed gate
//!      evidence did not self-derive. CLOSED: the block was
//!      re-derived at the surviving commits (9fa35faaf vs
//!      f0a51649e -- the same 10,562-test inventory the
//!      recorded block named; the @45db51738 tree did not
//!      survive the lane's squash-merge). The record now
//!      carries head 9,876/667 against base 9,874/662 and the
//!      true 0-healed / 5-newly-red name diff (5 - 0 ==
//!      667 - 662), with every recorded figure kept verbatim
//!      inside labeled-correction provenance; the sorted
//!      failed-name lists of both re-derived runs are
//!      committed under kernel/logs/corr-w25-mount-fs/.
//!  F-W25MF-REV-2 (n) -- the impl sidecar's GOAL EVIDENCE
//!      cited the teardown mark at `:109897`; the carrier's
//!      own last line is `:109894`. CLOSED: the cite names
//!      the true line.
//!  F-W25MF-REV-3 (n) -- the `w25mf mnt` mark printed
//!      `dev=vda1 fstype=ext4 ro=1` as call-argument
//!      literals among the measured `rc=`. CLOSED: the
//!      persona slurps /proc/mounts BEFORE the mark prints
//!      and emits the tuple parsed off the kernel's own
//!      matched mount-table row -- a mount that silently
//!      dropped MS_RDONLY now prints ro=0; on a correct run
//!      the emitted text is byte-identical to the frozen
//!      carrier's mark.
//!  F-W25MF-REV-4 (n) -- the hand-built image mounted and
//!      read byte-exact but was not e2fsck-clean (the block
//!      bitmap's marked frontier ran one block past the
//!      authored set and both bitmaps left their out-of-range
//!      tail padding unset), undisclosed on every surface.
//!      CLOSED: the writer marks bits 0..20 (blocks 1..21 --
//!      bit i <-> block i+1 under first_data_block=1, with
//!      block 0 the boot reserve outside the bitmap) and
//!      sets both bitmaps' tail padding; e2fsck -fn on the
//!      writer's image exits clean (22/960 blocks, 14/64
//!      files).
//!
//! All four defect_* pins flip green by real change -- every
//! re-anchor is satisfiable, so no caveat class is owed. No
//! carrier re-emission is owed or possible: the frozen
//! carrier's sha256 and 109,894-line count are re-anchored
//! verbatim, so it stays the runtime evidence of the run
//! that happened; REV-3/REV-4 correct the emitters so any
//! future emission is honest.
//!
//! Corr doc `docs/tracku/CORR_W25_MOUNT_FS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-mount-fs.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-mount-fs/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::collections::BTreeSet;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mount_fs.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_fs.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mount_fs.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MOUNT-FS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MOUNT_FS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mount-fs.cmd.txt";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-fs.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_FS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-initramfs.sh";
    const REV1_BASE_FAILED: &str = "kernel/logs/corr-w25-mount-fs/rev1-repro-base-failed.txt";
    const REV1_HEAD_FAILED: &str = "kernel/logs/corr-w25-mount-fs/rev1-repro-head-failed.txt";
    const MARK: &str = "corr-w25-mount-fs";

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

    /// sha256 of a repo file via the system tool.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// Parse the integer just before `suffix` in `src`
    /// (e.g. "5 newly-red" -> field_before(src, " newly-red")
    /// == 5). Thousands separators tolerated.
    fn field_before(src: &str, suffix: &str) -> Option<u64> {
        let at = src.find(suffix)?;
        let pre = &src[..at];
        let digits: String = pre
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == ',')
            .collect::<String>()
            .chars()
            .rev()
            .filter(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok()
    }

    // === F-W25MF-REV-1: the SECOND PASS record self-derives

    /// Re-derived: the corrected SECOND PASS block reconciles
    /// arithmetically -- the claimed `newly - healed` equals the
    /// fail-set delta its own recorded totals imply -- and it
    /// names the run it diffed (the surviving commits
    /// 9fa35faaf vs f0a51649e). The claimed head-only set is
    /// recomputed here off the committed sorted failed-name
    /// lists of the two re-derived runs; the recorded
    /// "85 newly-red" figure survives only inside the labeled
    /// correction provenance.
    #[test]
    fn corr_rev1_sidecar_pairdiff_reconciles() {
        let side = read_anchor(IMPL_SIDECAR);
        let sec2_at = side
            .find("SECOND PASS")
            .expect("sidecar keeps a SECOND PASS block");
        let sec2 = &side[sec2_at..];
        assert!(sec2.contains("paired comm diff vs base f0a51649e"));
        assert!(sec2.contains("head (lane, committed)"));
        let base_at = side
            .find("base f0a51649e (tip)")
            .expect("base totals recorded");
        let base_f = field_before(&side[base_at..], " fail").expect("base fail count");
        let head_f = field_before(&sec2[sec2.find("committed").unwrap_or(0)..], " fail")
            .expect("head fail count");
        let newly = field_before(sec2, " newly-red").expect("a newly-red claim");
        let healed = field_before(sec2, " healed").expect("a healed claim");
        // The corrected claim satisfies the fail-set identity.
        assert_eq!(
            newly as i64 - healed as i64,
            head_f as i64 - base_f as i64,
            "SECOND PASS diff claim does not reconcile with \
             recorded totals (newly {newly}, healed {healed}, \
             fail delta {})",
            head_f as i64 - base_f as i64
        );
        // The block names the run it diffed.
        assert!(
            sec2.contains("9fa35faaf") && sec2.contains("f0a51649e"),
            "the corrected block does not name the diffed commits"
        );
        // The claimed name-diff is recomputed off the
        // committed sorted failed lists of the re-derived
        // runs -- not trusted from prose.
        let base_l = read_anchor(REV1_BASE_FAILED);
        let head_l = read_anchor(REV1_HEAD_FAILED);
        let bset: BTreeSet<&str> = base_l.lines().filter(|l| !l.trim().is_empty()).collect();
        let hset: BTreeSet<&str> = head_l.lines().filter(|l| !l.trim().is_empty()).collect();
        let head_only: Vec<&str> = hset.difference(&bset).copied().collect();
        let base_only: Vec<&str> = bset.difference(&hset).copied().collect();
        assert_eq!(
            head_only.len() as u64,
            newly,
            "the committed repro lists give a different head-only count"
        );
        assert_eq!(
            base_only.len() as u64,
            healed,
            "the committed repro lists give a different base-only count"
        );
        for name in [
            "r_audit_merge24::tests::defect_am24_2_loader_arm_unreaimed",
            "r_audit_merge32::tests::defect_m_am32_1_loader_marker_orphan",
            "r_rev_w21_cf9_reset::tests::zero_unowned_production_bytes",
            "r_rev_w21_console_open::tests::zero_unowned_production_bytes",
            "r_w25_udp_datagram::tests::stage_span_reaimed",
        ] {
            assert!(
                head_only.contains(&name),
                "the head-only set lost {name} -- the classified \
                 expected-red names are the re-derived truth"
            );
        }
        // The recorded claim is kept verbatim only inside the
        // labeled correction provenance.
        let at = sec2
            .find("85 newly-red")
            .expect("the recorded claim quote is gone");
        let win = &sec2[at.saturating_sub(400)..at + 40.min(sec2.len() - at)];
        assert!(
            win.contains("corr-w25-mount-fs"),
            "the recorded figure is not labeled as corrected"
        );
    }

    // === F-W25MF-REV-2: the teardown cite names the true line

    /// Re-derived: the impl sidecar's GOAL EVIDENCE cites the
    /// teardown mark at `:109894` -- the carrier's own last
    /// line -- and the wrong `:109897` cite is gone. The
    /// carrier's identity is re-parsed off the committed log
    /// itself (109,894 lines, the teardown mark last).
    #[test]
    fn corr_rev2_teardown_cite_true() {
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            !side.contains(":109897"),
            "the stale teardown cite survives"
        );
        let cite = side
            .lines()
            .find(|l| l.contains("exiting; teardown via SYS_PROCESS_EXIT"))
            .expect("the teardown cite is gone");
        assert!(
            cite.contains(":109894"),
            "the teardown cite does not name the true line"
        );
        // The carrier itself still ends on that line -- the
        // frozen evidence, not a re-emission.
        let log = read_anchor(LOG);
        let lines = log.lines().count();
        assert_eq!(lines, 109_894, "carrier line count drifted");
        assert!(
            log.lines()
                .last()
                .expect("carrier nonempty")
                .contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "the teardown mark is not the carrier's last line"
        );
    }

    // === F-W25MF-REV-3: the mnt mark's tuple is measured

    /// Re-derived: the persona slurps `/proc/mounts` BEFORE the
    /// `w25mf mnt` mark prints, locates the kernel's own
    /// mount-table row, and emits `dev=`/`fstype=`/`ro=` parsed
    /// off that matched row -- the compile-time call-argument
    /// literal is gone, so a mount that silently dropped
    /// MS_RDONLY prints `ro=0`. The emit order keeps `mnt`
    /// before `mtab`, the independent `/dev/vda1 /mnt ext4 ro`
    /// leg is verbatim, and the frozen carrier's mark is still
    /// the byte-exact evidence of the run that happened.
    #[test]
    fn corr_rev3_mnt_mark_measured() {
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("\"dev=vda1 fstype=ext4 ro=1\""),
            "the call-argument literal is still emitted"
        );
        // The measurement precedes the mark.
        let slurp = init
            .find("mf_slurp(\"/proc/mounts\"")
            .expect("the /proc/mounts slurp is gone");
        let mnt = init
            .find("mf_rc(&ln, \"mnt\", mnt_rc)")
            .expect("the mnt mark emit is gone");
        assert!(
            slurp < mnt,
            "the mount-table row is not measured before the mark prints"
        );
        // The tuple fields are parsed off the matched row.
        for needle in [
            "\"/dev/vda1 /mnt ext4 ro\"",
            "mf_ln_span(&ln, row + ds, de - ds)",
            "mf_ln_span(&ln, row + s[2], e[2] - s[2])",
            "row[s[3]] == 'r'",
            "\" ro=\"",
            "\" fstype=\"",
        ] {
            assert!(
                init.contains(needle),
                "the measured emit is missing {needle}"
            );
        }
        // The mtab leg still prints after the mnt mark.
        let mtab = init
            .find("mf_kv(&ln, \"mtab hit=\")")
            .expect("the mtab leg is gone");
        assert!(mnt < mtab, "the mark order drifted");
        // The frozen carrier's mark is byte-exact history.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1"),
            "the frozen carrier's mnt mark drifted"
        );
        assert!(
            log.contains("w25mf mtab hit=1"),
            "the frozen carrier's mtab mark drifted"
        );
    }

    // === F-W25MF-REV-4: the writer emits fsck-clean metadata

    /// Re-derived: the pack writer marks the block bitmap's
    /// `bit i <-> block i+1` frontier correctly for the
    /// first_data_block=1 image (bits 0..20 = blocks 1..21;
    /// block 0 is the boot reserve outside the bitmap, counted
    /// in the used total), sets both bitmaps' out-of-range
    /// tail padding, and discloses the fix -- and the produced
    /// image is e2fsck-clean with the used counts reconciling
    /// (22/960 blocks, 14/64 files). The re-derivation runs
    /// the committed writer's own python body and the real
    /// e2fsck, never a re-typed model of either.
    #[test]
    fn corr_rev4_image_fsck_clean() {
        let pack = read_anchor(PACK_SH);
        for needle in [
            "for i in range(USED_BLOCKS - 1):",
            "for i in range(NBLOCKS - 1, BLK * 8):",
            "for i in range(NINODES, BLK * 8):",
            "for i in range(14):",
            "padding",
            "reserve",
            "e2fsck",
        ] {
            assert!(pack.contains(needle), "pack writer missing {needle}");
        }
        // The used-set arithmetic re-derived off the authored
        // layout: boot reserve 0 + sb 1 + gd 2 + bmap 3 +
        // imap 4 + itable 5..12 + root 13 + lost+found 14 +
        // hello 15..18 + w25dir 19 + inner 20..21 = 22.
        let used = 1 + 1 + 1 + 1 + 1 + 8 + 1 + 1 + 4 + 1 + 2;
        assert_eq!(used, 22, "the authored used set drifted");
        // Run the writer's own heredoc body on a scratch dir
        // and e2fsck the produced image's fs region (LBA 128,
        // 1920 sectors).
        let dir = std::env::temp_dir().join(format!("w25mf-fsck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        std::fs::write(dir.join("init"), b"corr-pin\0").expect("stub init");
        let body = pack
            .split("<<'PYEOF'")
            .nth(1)
            .expect("the writer's python heredoc is gone")
            .split("PYEOF")
            .next()
            .expect("heredoc terminator");
        let script = dir.join("writer.py");
        std::fs::write(&script, body).expect("script write");
        let _generator_turn = crate::source_pins::generator_turn();
        let out = Command::new("python3")
            .arg(&script)
            .arg(&dir)
            .arg(dir.join("out.cpio"))
            .output()
            .expect("python3 runs");
        assert!(
            out.status.success(),
            "pack writer failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let img = std::fs::read(dir.join("disk.img")).expect("disk.img absent");
        assert!(img.len() >= 2048 * 512, "image truncated");
        let fsp = dir.join("fs.img");
        std::fs::write(&fsp, &img[128 * 512..(128 + 1920) * 512]).expect("fs extract");
        let out = Command::new("e2fsck")
            .args(["-fn"])
            .arg(&fsp)
            .output()
            .expect("e2fsck runs");
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "the written image is not fsck-clean:\n{txt}"
        );
        assert!(
            txt.contains("22/960 blocks"),
            "the used-block count drifted:\n{txt}"
        );
        assert!(
            txt.contains("14/64 files"),
            "the used-inode count drifted:\n{txt}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // === The defect pins + finding ids are intact

    /// The four `defect_{m,n}_w25mf_revN` pin names exist
    /// verbatim in the review pin file with their FIXED
    /// asserts unedited, the four finding ids exist in the
    /// review doc, and the append-only corrective addendum
    /// marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25mf_rev1_sidecar_pairdiff_reconciles",
            "defect_n_w25mf_rev2_teardown_line_cite",
            "defect_n_w25mf_rev3_mnt_mark_literal_fields",
            "defect_n_w25mf_rev4_image_fsck_nits",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the re-anchors and FIXED asserts remain
        // verbatim.
        for fixed in [
            "sec2.contains(\"paired comm diff vs base f0a51649e\")",
            "!side.contains(\":109897\")",
            "!init.contains(\"\\\"dev=vda1 fstype=ext4 ro=1\\\"\")",
            "pack.contains(\"padding\") && pack.contains(\"reserve\")",
        ] {
            assert!(rev.contains(fixed), "defect assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MF-REV-1",
            "F-W25MF-REV-2",
            "F-W25MF-REV-3",
            "F-W25MF-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-mount-fs)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `libveridian`, `init`, or
    /// `vmm_smoke` bytes; the `tools` delta is exactly the
    /// mount persona + pack writer; the frozen review pin file
    /// is byte-identical to base. The impl sidecar's corrected
    /// blocks, the review doc's append-only addendum, the
    /// TRACK-U END row, the lib.rs admits, and this lane's own
    /// pin/doc/sidecar/gate logs are the only other surface
    /// bytes.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for scope in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored production bytes in {scope}: {names:?}"
            );
        }
        let init = diff_names(&base, &["init"]);
        assert!(
            init.is_empty(),
            "init delta outside the sanctioned set: {init:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke"]);
        assert!(smoke.is_empty(), "vmm_smoke delta must be empty: {smoke:?}");
        let tools = diff_names(&base, &["tools"]);
        let mut tools_sorted = tools.clone();
        tools_sorted.sort();
        let want: Vec<String> = [PACK_SH, INIT_C].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            tools_sorted, want,
            "tools delta must be exactly the persona + writer: {tools:?}"
        );
        // The frozen review pin file carries zero edits.
        let rev = diff_names(&base, &[REV_PIN]);
        assert!(
            rev.is_empty(),
            "the review pin file must stay frozen: {rev:?}"
        );
        // The impl pin file carries zero edits too.
        let impl_pin = diff_names(&base, &[IMPL_PIN]);
        assert!(
            impl_pin.is_empty(),
            "the impl pin file must stay frozen: {impl_pin:?}"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
    /// and `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mount-fs |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-mount-fs |"));
        assert!(
            tracker_row(&ledger, "w25-mount-fs").is_ascii()
                && tracker_row(&ledger, "w25-mount-fs-rev").is_ascii()
                && tracker_row(&ledger, "corr-w25-mount-fs").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mount_fs;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mount_fs;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mount_fs\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mount-fs |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MF-REV-1",
            "F-W25MF-REV-2",
            "F-W25MF-REV-3",
            "F-W25MF-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            IMPL_SIDECAR,
            INIT_C,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The carrier is frozen verbatim -- sha + line count
        // re-parsed off the committed log, never trusted.
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 109_894);
        assert!(sha256_of(LOG)
            .starts_with("57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee"));
        // The gate logs land under
        // kernel/logs/corr-w25-mount-fs/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mount-fs/**/*.log",
            "!kernel/logs/corr-w25-mount-fs/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
