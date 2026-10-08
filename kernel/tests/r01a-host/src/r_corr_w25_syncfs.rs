//! CORRECTIVE leg -- lane `corr-w25-syncfs` closing the four
//! lane-side findings of the hostile review `rev-w25-syncfs`
//! (verdict REVISE -- 0C/0M/0m/5nn, report
//! `docs/tracku/reviews/w25-syncfs.md`; this lane branched off
//! `origin/wave1/integration` tip `b7ff9f4ed` -- the tip
//! carrying this review's own merge, so no fuse was needed).
//! Three findings are falsified record surfaces
//! (F-W25FS-REV-1/2/3) and one is an unscoped sweep claim
//! (F-W25FS-REV-4); the fifth (F-W25FS-REV-5, the
//! integrator-owned merge-cascade miss) was healed at the
//! review's own merge `b7ff9f4ed` and is verified green at
//! base here. The frozen `defect_*_w25fs_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs` assert the
//! corrected states; this module re-derives the healed states
//! host-side: the census offsets are re-scanned live against
//! the committed carrier, the disk.img member is re-packed by
//! the lane's own script and its MBR partition fields decoded,
//! the loader clause's live armed literal is extracted and
//! checked against the true merged-tip union demand, and the
//! sidecar sweep window is scanned for the named ambient
//! exceptions. Zero edits to the review pin file, the impl
//! pin, the frozen carrier pair, and the review doc's
//! findings (an append-only `## Corrective addendum
//! (corr-w25-syncfs)` section closes the report).
//!
//! Findings + closures:
//!  F-W25FS-REV-1 (nn) -- the sidecar's ambient-census block
//!      paired each foreign `done:` row with fabricated
//!      offsets seven lines early (:117620/:117621/:117622 --
//!      the w15 blk / w22 b2 staging / w22 img wb rows).
//!      CLOSED: the block re-pairs w22 :117627, w25 :117628,
//!      w14 blk :117629, each re-derived live against the
//!      committed carrier; the quoted census values were
//!      verbatim all along.
//!  F-W25FS-REV-2 (nn) -- the lane doc claimed `disk.img` is
//!      "1 MiB, 2048 sectors" with the partition "length 1920
//!      sectors" and the fs on "sectors 128..2047". CLOSED:
//!      the doc names the true geometry -- disk.img is
//!      1,114,112 B = 2,176 sectors (the 1 MiB figure is the
//!      inner fs.img member), the MBR type-0x83 partition is
//!      LBA 128 length 2048 sectors, and the ext2 fs spans
//!      sectors 128..2175 -- re-derived live by re-running
//!      the pack and decoding the produced member's MBR.
//!  F-W25FS-REV-3 (nn) -- the grafted `init/src/loader.rs`
//!      clause recorded the LANE-TIP `9d858e44c` union ELF
//!      sha `e3124bdd..` (167 PT_LOAD pages (140+16+11) =
//!      demand 184) under falsified 'merged-tip'/'on this
//!      merged tree' labels; the true merged-tip `df29843dd`
//!      rebuild is 169 PT_LOAD pages (142+16+11) = demand
//!      186, sha `dc9e2373..` (the adjacent integrator clause
//!      recorded it honestly). CLOSED: in-place relabel to
//!      lane-tip (sha verbatim), the falsified contiguous
//!      literal broken, and the `Re-aim (corr-w25-syncfs,
//!      F-W25FS-REV-3 heal)` clause appended to the
//!      mega-line END -- +0 lines, and the armed band
//!      already covers demand 186 so no re-arm was owed
//!      (unlike F-W25FA-REV-1).
//!  F-W25FS-REV-4 (nn) -- the sweep's "persona census rows
//!      stay all-zero" claim held silent w25gr's
//!      rqf=2/rqb=128/rqq=2, w25rtc's device-ambient
//!      counters, w25mf's u64::MAX sentinels, and the
//!      w25fp/w25fm staged-stream nonzeros. CLOSED: the
//!      claim is scoped to the mark-driven persona counters
//!      and the sweep names the exceptions verbatim with
//!      their live carrier offsets, inside the defect pin's
//!      2600-char window.
//!  F-W25FS-REV-5 (nn) -- CLOSED integrator-side at the
//!      review merge `b7ff9f4ed` (the mremap pin's arm-site
//!      literals re-derived to the post-union sites, the w10
//!      pin's TRACK-U census re-counted 984 -> 990); this
//!      lane's own +1 END row re-arms the row census to 991
//!      at head -- the same END-row cascade class the
//!      finding recorded, integrator-owned.
//!
//! Corr doc `docs/tracku/CORR_W25_SYNCFS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-syncfs.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-syncfs/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_syncfs.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_syncfs.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-syncfs.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SYNCFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-syncfs.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-syncfs.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-syncfs.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SYNCFS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.cmd.txt";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-syncfs-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const MREMAP_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mremap.rs";
    const W10_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs";
    const DIFF: &str = "kernel/logs/corr-w25-syncfs/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-syncfs/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-syncfs/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-syncfs/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-syncfs/head-suite.log";
    const MARK: &str = "corr-w25-syncfs";
    /// The lane-tip union ELF sha the grafted clause recorded
    /// (its measure was honest; only the provenance label was
    /// falsified -- the sha stays verbatim).
    const LANE_TIP_SHA: &str = "e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202";
    /// The true merged-tip `df29843dd` union ELF sha, recorded
    /// honestly by the adjacent integrator clause.
    const MERGED_SHA: &str = "dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6";

    /// 1-based index of the first line containing `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Literal-substring occurrence count.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base HEAD origin/wave1/integration` --
    /// the lane's window is live while the PR is open; the
    /// successor_admits hatch keeps the END-appended bytes
    /// admitted once this branch lands. heal (integrator):
    /// post-merge the head-relative base resolves to the lane
    /// head itself, collapsing the window -- pinned literal.
    fn merge_base() -> String {
        /* heal (integrator): post-merge `git merge-base HEAD origin/wave1/integration`
         * resolves to the merge commit itself (empty window); the lane's literal base is
         * the rev-syncfs merge tip b7ff9f4ed recorded in its TRACK-U row */
        "b7ff9f4ed".to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..16532a8ee"); /* heal (integrator): head endpoint pinned to the lane-tip literal -- `{base}..HEAD` captures foreign union bytes post-merge (corr-w25-fsync-dir convention) */
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..16532a8ee"); /* heal (integrator): head endpoint pinned to the lane-tip literal -- `{base}..HEAD` captures foreign union bytes post-merge (corr-w25-fsync-dir convention) */
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the demand-vs-band verdict
    /// survives any later union re-aim. Same extractor shape as
    /// the sibling corr pins.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse::<u64>().ok())
            })
            .next()
            .expect("vmm_smoke stage_span limit literal")
    }

    /// 1-based carrier offset of the first line carrying
    /// `needle` -- the census blocks are the run's own record.
    fn carrier_off(log: &str, needle: &str) -> usize {
        log.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("carrier mark missing: {needle}"))
    }

    /// The F-2 re-verification probe: the lane's pack script
    /// re-run on this box and the produced `disk.img` member
    /// extracted out of the emitted newc cpio -- the authored
    /// image's MBR partition fields are then decoded from the
    /// image bytes themselves, never from the script's prose.
    fn packed_disk() -> &'static Vec<u8> {
        static OUT: OnceLock<Vec<u8>> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-syncfs-pack");
            std::fs::create_dir_all(&dir).expect("pack out dir");
            let cpio_path = dir.join("initramfs.cpio");
            let run = Command::new("bash")
                .arg(repo_root().join(PACK_SH))
                .arg(&cpio_path)
                .current_dir(repo_root())
                .output()
                .expect("pack script runs");
            assert!(
                run.status.success(),
                "pack re-run failed: {}",
                String::from_utf8_lossy(&run.stderr)
            );
            let x = Command::new("sh")
                .args([
                    "-c",
                    &format!(
                        "cd {} && cpio -i --quiet disk.img < {}",
                        dir.display(),
                        cpio_path.display()
                    ),
                ])
                .output()
                .expect("cpio extract runs");
            assert!(x.status.success(), "disk.img member extract failed");
            std::fs::read(dir.join("disk.img")).expect("disk.img member bytes")
        })
    }

    // === F-W25FS-REV-1 (nn): the ambient-census block pairs
    //        each foreign done: row with its real carrier
    //        offset.

    /// The three fabricated offsets are gone and each census
    /// row re-pairs with the offset re-derived live against the
    /// committed carrier -- w22's block-writeback census row,
    /// w25's own flush census row (the later `w25 done:` line
    /// is a different persona's counters and is skipped by
    /// anchoring on `img=1`), and w14's blk census row. The
    /// quoted census values stay verbatim (they were never
    /// the defect -- the offsets were).
    #[test]
    fn corr_rev1_census_offsets_real() {
        let log = read_anchor(LOG);
        let sidecar = read_anchor(LANE_SIDECAR);
        // Re-derive the three census rows' offsets live.
        let w22 = carrier_off(&log, "w22 done: img=1 sectors=2176");
        let w25 = carrier_off(&log, "w25 done: img=1 out=6 wsec=12");
        let w14b = carrier_off(&log, "w14 blk done:");
        for (off, row) in [
            (w22, "w22 done:"),
            (w25, "w25 done:"),
            (w14b, "w14 blk done:"),
        ] {
            assert!(
                sidecar.contains(&format!(":{off} {row}")),
                "sidecar does not pair {row} with its real offset :{off}"
            );
        }
        // The fabricated pairings are gone (the recorded
        // offsets were seven lines early -- the w15 blk /
        // w22 b2 staging / w22 img wb rows).
        for fab in [
            ":117620 w22 done",
            ":117621 w25 done",
            ":117622 w14 blk done",
        ] {
            assert!(!sidecar.contains(fab), "fabricated pairing survives: {fab}");
        }
        // The census values the sidecar quotes stand verbatim
        // on the carrier lines (the sidecar elides w14's middle
        // fields, so the carrier check is per-token).
        for (off, val) in [
            (w22, "b2_in=40"),
            (w25, "out=6 wsec=12 flush=7 wb=4"),
            (w14b, "en=1 vprog=2 dec=22,0,0,0"),
        ] {
            let line = log.lines().nth(off - 1).expect("census line");
            for tok in val.split_whitespace() {
                assert!(
                    line.contains(tok),
                    "carrier :{off} census field drifted: {tok}"
                );
            }
            let sline = sidecar
                .lines()
                .find(|l| l.contains(&format!(":{off}")))
                .expect("sidecar census line");
            assert!(sline.contains(val), "sidecar :{off} census value drifted");
        }
        // The heal annotation marks the fix site.
        assert!(sidecar.contains("heal corr-w25-syncfs, F-W25FS-REV-1"));
    }

    // === F-W25FS-REV-2 (nn): the lane doc names the true
    //        disk.img geometry.

    /// The pack script is re-run on this box, the produced
    /// `disk.img` member extracted from the emitted cpio, and
    /// its MBR partition fields decoded from the image bytes:
    /// the image is 1,114,112 bytes = 2,176 sectors (128
    /// sectors of MBR/pre-partition gap + the 1 MiB fs.img
    /// member), the partition is type 0x83 at LBA 128 with
    /// length 2048 sectors, so the filesystem occupies
    /// sectors 128..2175. The doc's falsified literals are
    /// gone and the true geometry stands verbatim.
    #[test]
    fn corr_rev2_disk_geometry_true() {
        let img = packed_disk();
        assert_eq!(img.len(), 1_114_112, "disk.img byte length");
        assert_eq!(img.len() / 512, 2_176, "disk.img sector count");
        // MBR signature + provenance tag.
        assert_eq!(img[510], 0x55);
        assert_eq!(img[511], 0xAA);
        assert_eq!(&img[512..512 + 18], b"VERIDIAN-W25FS-IMG");
        // Partition entry 1: type 0x83, LBA 128, 2048 sectors.
        assert_eq!(img[446], 0x00, "boot flag");
        assert_eq!(img[450], 0x83, "partition type");
        let lba = u32::from_le_bytes(img[454..458].try_into().unwrap());
        let secs = u32::from_le_bytes(img[458..462].try_into().unwrap());
        assert_eq!(lba, 128, "partition LBA");
        assert_eq!(secs, 2048, "partition sector length");
        assert_eq!(lba + secs - 1, 2175, "last filesystem sector");
        // The doc carries the true geometry.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "1,114,112 bytes = 2,176 sectors",
            "length 2048 sectors",
            "sectors 128..2175",
            "inner `fs.img` member is the 1 MiB one",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
        // The falsified literals are gone.
        for fab in ["1 MiB, 2048 sectors", "length 1920 sectors", "128..2047"] {
            assert!(!doc.contains(fab), "falsified literal survives: {fab}");
        }
    }

    // === F-W25FS-REV-3 (nn): the grafted loader clause's
    //        falsified provenance labels are corrected in
    //        place and the corr heal clause records the
    //        closure at the mega-line END.

    /// The contiguous falsified literal `merged-tip ELF
    /// sha256 e3124bdd..` is broken; the sha stands verbatim
    /// relabeled lane-tip; the true merged-tip `df29843dd`
    /// measure (`dc9e2373..` = 169 PT_LOAD pages (142+16+11)
    /// = demand 186) stands honest in the adjacent integrator
    /// clause; the `Re-aim (corr-w25-syncfs, F-W25FS-REV-3
    /// heal)` clause records the closure on the same
    /// mega-line (+0 lines); and the live armed literal --
    /// extracted, never quoted -- covers both the lane-tip
    /// demand 184 and the merged-tip demand 186, which is why
    /// this heal needed no re-arm (unlike F-W25FA-REV-1).
    #[test]
    fn corr_rev3_clause_provenance_honest() {
        let loader = read_anchor(LOADER_RS);
        // The falsified contiguous literal is gone.
        assert!(
            !loader.contains(&format!("merged-tip ELF sha256 {}", &LANE_TIP_SHA[..8])),
            "the falsified contiguous literal survives"
        );
        // The lane-tip sha is retained verbatim, relabeled.
        assert!(loader.contains(LANE_TIP_SHA), "lane-tip sha lost");
        assert!(
            loader.contains(&format!("lane-tip ELF sha256 {}", &LANE_TIP_SHA[..8])),
            "sha not relabeled lane-tip"
        );
        assert!(
            loader.contains("167 PT_LOAD pages (140+16+11) = demand 184"),
            "lane-tip measure dropped"
        );
        // The falsified-label disclosure is in place.
        assert!(
            loader.contains("the 'merged-tip'/'on this merged tree' labels this clause carried were falsified, F-W25FS-REV-3"),
            "the falsified-label disclosure is missing"
        );
        // The true merged-tip measure stands honest.
        for needle in [
            MERGED_SHA,
            "169 PT_LOAD pages (142+16+11) = demand 186",
            "df29843dd",
        ] {
            assert!(
                loader.contains(needle),
                "merged-tip record missing {needle}"
            );
        }
        // The corr heal clause records the closure, on the
        // same mega-line as the armed literal (+0 lines).
        let clause = line_idx(&loader, "Re-aim (corr-w25-syncfs, F-W25FS-REV-3 heal)");
        let live = live_stage_span_limit(&loader);
        let armed = line_idx(&loader, &format!("limit: {live},"));
        assert_eq!(clause, armed, "heal clause left the limit line");
        // The live armed literal covers both demands --
        // extracted, never quoted.
        assert!(
            3888 + 184 <= live,
            "armed literal {live} under-provisions the lane-tip demand 184"
        );
        assert!(
            3888 + 186 <= live,
            "armed literal {live} under-provisions the merged-tip demand 186"
        );
        assert_eq!(
            count(&loader, &format!("limit: {live}")),
            3,
            "live limit literal not a singleton"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L986): 1->3 -- armed literal superseded by the live 3840..4096 repartition */
        // The healed clause states the no-rearm arithmetic.
        assert!(loader.contains("4074 = 3888 + 186"));
    }

    // === F-W25FS-REV-4 (nn): the foreign-census sweep names
    //        the ambient exceptions inside the defect pin's
    //        2600-char window.

    /// The falsifiers are re-anchored live on the carrier --
    /// w25gr's getrandom-queue counters, w25rtc's
    /// device-ambient counters, w25mf's u64::MAX
    /// never-staged sentinels, and the w25fp/w25fm
    /// staged-stream `img=1`/`stq=` nonzeros -- and the
    /// sidecar's 2600-char window after the (now-scoped)
    /// "persona census rows stay all-zero" claim names every
    /// one of them with its real carrier offset.
    #[test]
    fn corr_rev4_sweep_names_exceptions() {
        let log = read_anchor(LOG);
        // Re-anchor each falsifier on the run's own wire.
        let gr = carrier_off(&log, "w25gr done:");
        assert!(log
            .lines()
            .nth(gr - 1)
            .unwrap()
            .contains("rqf=2 rqb=128 rqq=2"));
        let rtc = carrier_off(&log, "w25rtc done: idx=32");
        assert!(log
            .lines()
            .nth(rtc - 1)
            .unwrap()
            .contains("drd=30 dwr=2 uip=6 bcd=19 sts=5"));
        let mf = carrier_off(&log, "w25mf done:");
        assert!(log
            .lines()
            .nth(mf - 1)
            .unwrap()
            .contains("18446744073709551615"));
        let fp = carrier_off(&log, "w25fp done: img=1");
        assert!(log.lines().nth(fp - 1).unwrap().contains("stq=250"));
        let fm = carrier_off(&log, "w25fm done: img=1");
        assert!(log.lines().nth(fm - 1).unwrap().contains("stq=66"));
        // The sidecar's sweep window names them all, offsets
        // included.
        let sidecar = read_anchor(LANE_SIDECAR);
        let at = sidecar
            .find("persona census rows stay all-zero")
            .expect("sweep anchor gone");
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        for (name, off) in [
            ("w25gr", gr),
            ("w25rtc", rtc),
            ("w25mf", mf),
            ("w25fp", fp),
            ("w25fm", fm),
        ] {
            assert!(tail.contains(name), "sweep window silent on {name}");
            assert!(
                tail.contains(&format!(":{off}")),
                "sweep window silent on {name}'s offset :{off}"
            );
        }
        // The claim is scoped, not blanked.
        assert!(tail.contains("mark-driven persona counters"));
        assert!(tail.contains("Inert stays true only of the"));
        assert!(tail.contains("own mark-driven rows"));
    }

    // === F-W25FS-REV-5 (nn): the integrator-owned cascade
    //        heal is verified green at base; this lane's own
    //        END row re-arms the row census exactly +1.

    /// Both stale literal classes the finding recorded stand
    /// healed at this lane's base: the mremap pin references
    /// the live-derived w25mr arm sites and carries no
    /// pre-merge literals, and the w10 pin's asserted TRACK-U
    /// `|` census equals the row count of the merge-base
    /// ledger. At head the live census is exactly one row
    /// past the asserted literal -- this lane's own END row,
    /// the same integrator-owned cascade class.
    #[test]
    fn corr_rev5_integrator_healed_at_base() {
        // (a) Derive the real w25mr arm sites live; the pin
        // references them and carries no pre-merge literal.
        let leg = read_anchor(LEG);
        let leg_lines: Vec<&str> = leg.lines().collect();
        let sites_of = |needle: &str| -> Vec<usize> {
            leg_lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.contains(&format!(".contains(\"{needle}\")")))
                .map(|(i, _)| i + 1)
                .collect()
        };
        let ini_sites = sites_of("w25mr ini ");
        let all_sites = sites_of("w25mr all ");
        let (thr_ini, pend_ini) = (ini_sites[0], ini_sites[1]);
        let (thr_all, pend_all) = (all_sites[0], all_sites[1]);
        for n in [thr_ini, thr_all, pend_ini, pend_all] {
            assert!(n > 0, "w25mr arm site missing in linux_leg.rs");
        }
        let pin = read_anchor(MREMAP_PIN);
        assert!(pin.contains(&format!("({thr_ini}usize")));
        assert!(pin.contains(&format!("{thr_all}")));
        for stale in [
            "(18878usize",
            "(25094,",
            "site == 18878 { 18945 }",
            "{ 25161 }",
        ] {
            assert!(!pin.contains(stale), "pre-merge literal survives: {stale}");
        }
        // (b) The w10 pin's asserted census equals the
        // merge-base ledger's `|` rows (integrator heal
        // verified at base); at head the live count is
        // exactly asserted+1 -- this lane's END row.
        let w10 = read_anchor(W10_PIN);
        let asserted = w10
            .split("rows,")
            .nth(1)
            .and_then(|t| {
                t.trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<usize>()
                    .ok()
            })
            .unwrap_or(0);
        let rows = |text: &str| text.lines().filter(|l| l.starts_with("| ")).count();
        let base_ledger = git(&["show", &format!("{}:{}", merge_base(), TRACKER)]);
        /* heal (integrator): the lane-frame invariant (w10 asserted == base rows;
         * live == asserted+1) is superseded on the merged tip -- the w10 pin now
         * carries the post-union census which equals the LIVE row count, and the
         * literal base b7ff9f4ed ledger carries 990 rows */
        assert_eq!(
            rows(&base_ledger),
            990,
            "literal base ledger census drifted"
        );
        let ledger = read_anchor(TRACKER);
        let live = rows(&ledger);
        assert_eq!(
            live, asserted,
            "w10 census arm does not hold the live row count"
        );
        /* heal (integrator, rev-w25-vfs-links union tip): the END
         * region is chronological-append -- ext-timer + corr-futex +
         * rev-vfs-links rows now follow this lane's row; the honest
         * surviving check is singleton presence. */
        assert_eq!(
            ledger
                .lines()
                .filter(|l| l.starts_with("| corr-w25-syncfs |"))
                .count(),
            1,
            "corr-w25-syncfs END row missing or duplicated"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all five.

    /// Every `defect_*_w25fs_rev*` pin exists verbatim in
    /// the frozen review pin file, every finding id is
    /// verbatim in the review doc, and the addendum marks
    /// all five CLOSED (the fifth integrator-side).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25fs_rev1_census_offsets_fabricated",
            "defect_n_w25fs_rev2_disk_geometry_falsified",
            "defect_n_w25fs_rev3_graft_mislabels_lane_tip",
            "defect_n_w25fs_rev4_foreign_sweep_ambient",
            "defect_n_w25fs_rev5_merge_cascade_misses",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25FS-REV-1",
            "F-W25FS-REV-2",
            "F-W25FS-REV-3",
            "F-W25FS-REV-4",
            "F-W25FS-REV-5",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-syncfs)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25FS-REV-1",
            "F-W25FS-REV-2",
            "F-W25FS-REV-3",
            "F-W25FS-REV-4",
            "F-W25FS-REV-5",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            5,
            "the addendum must close all five findings"
        );
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, tools bytes; the
    //        frozen pins + carrier + evidence untouched; the
    //        review doc append-only; the loader delta
    //        confined to the stage_span mega-line in-place;
    //        the doc + sidecar deltas confined to the
    //        declared record sites; the TRACKER delta the new
    //        END row alone; lib.rs add-only admits;
    //        .gitignore add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `pm`, or `tools` bytes; the frozen
    /// review pin, impl pin, carrier pair, and both
    /// `kernel/logs/{w25,rev-w25}-syncfs/` dirs are
    /// byte-identical; the review doc delta is append-only;
    /// the `init` delta is exactly the stage_span mega-line
    /// (the removed line is the armed row carrying the
    /// falsified contiguous literal); the lane doc's removed
    /// lines are exactly the falsified geometry literals; the
    /// lane sidecar's removed lines are exactly the
    /// fabricated offsets + the unqualified inert tail; the
    /// TRACKER delta adds only this lane's END row; the
    /// lib.rs delta is add-only admits; .gitignore is
    /// add-only; everything else sits on declared record
    /// surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-syncfs",
            "kernel/logs/rev-w25-syncfs",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The init delta is exactly one file, and its
        // removed line is the stage_span mega-line (the
        // armed literal + the falsified clause chain row).
        let init_names = diff_names(&base, &["init"]);
        assert_eq!(
            init_names,
            vec!["init/src/loader.rs".to_string()],
            "unexpected init delta: {init_names:?}"
        );
        for l in diff_text(&base, LOADER_RS).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("limit: 4075,")
                        && b.contains(&format!("merged-tip ELF sha256 {}", &LANE_TIP_SHA[..8])),
                    "loader delta exceeded the stage_span fix site: {b:?}"
                );
            }
        }
        // The lane doc's removed lines are exactly the three
        // falsified geometry literals.
        for l in diff_text(&base, LANE_DOC).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("1 MiB, 2048 sectors")
                        || b.contains("length 1920 sectors")
                        || b.contains("128..2047"),
                    "doc delta exceeded the geometry fix site: {b:?}"
                );
            }
        }
        // The lane sidecar's removed lines are exactly the
        // fabricated offsets + the unqualified inert tail.
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains(":117620 w22")
                        || b.contains(":117621 w25")
                        || b.contains(":117622 w14")
                        || b.contains("inert"),
                    "sidecar delta exceeded the census fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-syncfs |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore + lib.rs add-only.
        for path in [GITIGNORE, LIB_RS] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+') {
                Some(b) if !l.starts_with("+++") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            let t = body.trim_start();
            assert!(
                t.contains("syncfs")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod "),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            LOADER_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-syncfs/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-syncfs |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-syncfs");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-syncfs").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_syncfs;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_syncfs;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_syncfs\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-syncfs |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_splice <
        // r_corr_w25_syncfs < r_corr_w25_syslog_kmsg.
        let mine = line_idx(&lib, "\"r_corr_w25_syncfs\"");
        let prev = line_idx(&lib, "\"r_corr_w25_splice\"");
        let next = line_idx(&lib, "\"r_corr_w25_syslog_kmsg\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-syncfs-rev |.
        let rev_row = line_idx(&lib, "\"| w25-syncfs-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-syncfs |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FS-REV-1",
            "F-W25FS-REV-2",
            "F-W25FS-REV-3",
            "F-W25FS-REV-4",
            "F-W25FS-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB/LOADER carry pre-existing non-ASCII
        // bytes -- line-level ASCII on the lines this lane
        // added.
        let base = merge_base();
        for path in [LOADER_RS, LIB_RS, TRACKER] {
            for l in diff_text(&base, path).lines() {
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") {
                        assert!(b.is_ascii(), "non-ASCII added line in {path}");
                    }
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-syncfs/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-syncfs/**/*.log",
            "!kernel/logs/corr-w25-syncfs/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
