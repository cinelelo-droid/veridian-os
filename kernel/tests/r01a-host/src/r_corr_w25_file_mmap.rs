//! CORRECTIVE leg -- lane `corr-w25-file-mmap` closing the
//! eight record/pin-strength findings of the hostile review
//! `rev-w25-file-mmap` (verdict REVISE -- 0c/0M/2m/6n, report
//! `docs/reviews/REVIEW-W25-FILE-MMAP.md`; this branch forked
//! off the `wave1/integration` tip `6eaf389cf`, which IS the
//! review's merge). The eight `defect_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs` assert
//! the corrected states; all eight flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-file-mmap)` section closes the report).
//!
//! Findings + closures:
//!  F-W25FM-REV-1 (m) -- the impl sidecar and the TRACK-U
//!      `| w25-file-mmap |` row narrated the MAP_PRIVATE leg
//!      riding `fbus.bin`; the helper maps MAP_PRIVATE on the
//!      SAME fd (`fmap.bin`) -- under the misattribution the
//!      COW non-persistence proof (`bkp=0`) was vacuous.
//!      CLOSED: both surfaces now read "MAP_PRIVATE leg on
//!      `fmap.bin` (the same fd)".
//!  F-W25FM-REV-2 (n) -- the impl row glossed `pchk=1` as
//!      the private view holding the tag; pchk re-reads the
//!      SHARED mapping. CLOSED: the row now reads "the
//!      shared view still reads the shared tag".
//!  F-W25FM-REV-3 (n) -- sidecar + row called `adlo` "the
//!      first byte past the 8 KiB file"; `fbus.bin` is 4 KiB
//!      (`FM_BUSSZ 4096`) mapped for 8192. CLOSED: both name
//!      the 4 KiB file's EOF.
//!  F-W25FM-REV-4 (n) -- helper comment + lane doc claimed
//!      "every tag byte sits below 0x40"; 10/16 tag bytes sit
//!      inside the 0x40..0x7f fill alphabet. The conclusion
//!      holds via the tag's <0x40 bytes. CLOSED: both now
//!      name the real reason ('2' at 0x32, '-' at 0x2d).
//!  F-W25FM-REV-5 (n) -- the doc said "twelve wire tallies"
//!      / "twelve tally arms" vs the declared 13 counters.
//!      CLOSED: thirteen.
//!  F-W25FM-REV-6 (m) -- the doc + the fm leg.rs comment
//!      narrated "eight commands" incl. `sync` and "`sync` is
//!      the durability point"; the committed gen-0 script is
//!      seven commands with no `sync` (durability lives
//!      inside the helper: file fsync + directory fsync).
//!      CLOSED: both surfaces name seven commands + the
//!      helper-internal sync point.
//!  F-W25FM-REV-7 (n) -- the sidecar claimed ordering
//!      wr < dsy < bus < reset < match < census "asserted in
//!      the pin suite"; the impl pin asserted only
//!      wr<reset<match<census. CLOSED by the stronger of the
//!      two sanctioned options: the impl pin now anchors dsy
//!      and bus and asserts the full chain, so the sidecar's
//!      claim stands verbatim.
//!  F-W25FM-REV-8 (n) -- the impl pin's mount-verdict check
//!      `!contains("mnt-rc=") || contains("mnt-rc=0")` passed
//!      whenever ANY `=0` verdict existed -- a mixed
//!      mnt-rc=1+mnt-rc=0 carrier satisfied it. CLOSED: the
//!      pin now checks every carried verdict line.
//!
//! Every fix is record-text (sidecar/tracker/doc/comments)
//! or a sanctioned impl-pin check strengthening -- the
//! emitted wire bytes on every exercised path are unchanged,
//! so no corrective carrier re-run is owed: the committed
//! carrier (`kernel/logs/w25-file-mmap/
//! carrier-release.host-smp1-m768.log`, 1,193,842 lines,
//! sha256 a13f9250b7608e72aca9b6d8f83f0922aa79eedc6e9d825f09
//! ad10e95e688880) stays the runtime evidence under the
//! frozen pins and each fix's obligation is re-derived
//! host-side below. The code-surface fixes are comment text
//! only (`vmm_smoke/src/linux_leg.rs` fm block comment;
//! `tools/linux-guest/src/w25-fmmap.c` tag comment); zero
//! `kernel/src`/`shared`/`init`/`libveridian` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_FILE_MMAP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-file-mmap.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-file-mmap/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_file_mmap.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_file_mmap.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FILE-MMAP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FILE_MMAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-file-mmap.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FILE_MMAP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-file-mmap.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const HELPER_C: &str = "tools/linux-guest/src/w25-fmmap.c";
    const MARK: &str = "corr-w25-file-mmap";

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

    /// The changed content lines of `git diff -U0 <base>..HEAD
    /// -- <file>`: every `+`/`-` payload line, without the
    /// `+++`/`---` headers.
    fn changed_lines(base: &str, file: &str) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let out = Command::new("git")
            .args(["diff", "-U0", range.as_str(), "--", file])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff -U0 failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| {
                (l.starts_with('+') || l.starts_with('-'))
                    && !l.starts_with("+++")
                    && !l.starts_with("---")
            })
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    // === F-W25FM-REV-1: both surfaces attribute the private leg
    //     to fmap.bin (the same fd)

    /// Re-derived: the helper maps MAP_PRIVATE on the SAME fd
    /// (`fmap.bin`) -- the code anchor is re-read first -- and
    /// BOTH record surfaces (the impl sidecar + the TRACK-U
    /// `| w25-file-mmap |` row) now attribute the private leg
    /// to `fmap.bin`/the same fd. The carrier is re-read: the
    /// private tag never reached the backing, so `bkp=0` is
    /// the real proof again, not a vacuous one.
    #[test]
    fn corr_rev1_private_leg_on_fmap() {
        // Code re-anchor: MAP_PRIVATE binds fd (fmap.bin),
        // ordered before the SIGBUS leg's MAP_SHARED bind of
        // bfd (fbus.bin).
        let c = read_anchor(HELPER_C);
        let priv_map = line_idx(&c, "W25_MAP_PRIVATE, (int)fd");
        let bus_map = line_idx(&c, "W25_MAP_SHARED, (int)bfd");
        assert!(priv_map < bus_map, "helper private leg drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-file-mmap");
        assert!(!row.is_empty(), "the impl row is gone");
        // FIXED on both surfaces: no fbus.bin attribution, and
        // each names fmap.bin/the same fd in its private-leg
        // clause.
        for (name, surface) in [("sidecar", sidecar.as_str()), ("row", row)] {
            let buggy = surface.contains("MAP_PRIVATE leg on fbus.bin")
                || surface.contains("MAP_PRIVATE leg on\n    fbus.bin")
                || surface.contains("MAP_PRIVATE leg on `fbus.bin`");
            let fixed = surface.contains("MAP_PRIVATE leg on fmap.bin")
                || surface.contains("MAP_PRIVATE leg on\n    fmap.bin")
                || surface.contains("MAP_PRIVATE leg on `fmap.bin`")
                || surface.contains("MAP_PRIVATE mapping of the same fd")
                || surface.contains("same fd");
            assert!(
                !buggy && fixed,
                "F-W25FM-REV-1: {name} still misattributes the \
                 MAP_PRIVATE leg to fbus.bin (the helper maps \
                 the same fd, fmap.bin)"
            );
        }
        // The committed carrier still carries the proof the
        // misattribution would have emptied: the private tag's
        // hex appears nowhere on the write-back stream and the
        // pchk mark landed.
        let log = read_anchor(LOG);
        let priv_hex = "573235464d2d5052495641542d623632"; // W25FM-PRIVAT-b62
        assert_eq!(
            log.matches(priv_hex).count(),
            0,
            "private tag leaked onto the backing"
        );
        assert!(log.contains("bksec=174 bkref=0 bkp=0"));
        assert!(log.contains("w25fm w prv wr=1 syn=0 unm=0 pchk=1"));
    }

    // === F-W25FM-REV-2: the impl row glosses pchk on the shared
    //     view

    /// Re-derived: pchk re-reads the SHARED mapping (the
    /// helper's own comment states it) and the TRACK-U impl
    /// row now glosses `pchk=1` as the shared view still
    /// reading the shared tag. The carrier's `pchk=1` is
    /// re-read verbatim.
    #[test]
    fn corr_rev2_pchk_gloss_names_shared_view() {
        // Code re-anchor: the helper states what pchk checks.
        let c = read_anchor(HELPER_C);
        assert!(
            c.contains("shared mapping must still read the shared tag"),
            "helper pchk comment drifted"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-file-mmap");
        assert!(!row.is_empty(), "the impl row is gone");
        let buggy = row.contains("the private view holds it");
        let fixed = row.contains("shared view") || row.contains("shared mapping");
        assert!(
            !buggy && fixed,
            "F-W25FM-REV-2: impl row still glosses pchk on the \
             private view; pchk verifies the shared view"
        );
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("w25fm w prv wr=1 syn=0 unm=0 pchk=1").count(),
            1,
            "carrier pchk mark drifted"
        );
    }

    // === F-W25FM-REV-3: both surfaces name the 4 KiB file's EOF

    /// Re-derived: `fbus.bin` is `FM_BUSSZ 4096` truncated to
    /// 4 KiB and mapped for `FM_LEN 8192`, so `adlo` is the
    /// first byte past the 4 KiB file's EOF -- the code anchor
    /// is re-read (ftruncate to FM_BUSSZ, mmap FM_LEN on bfd),
    /// both record surfaces name the 4 KiB EOF, and the
    /// `adlo=00007f89b405e000` landmark is still carried.
    #[test]
    fn corr_rev3_bus_probe_names_4kib_eof() {
        // Code re-anchor: ftruncate(bfd, 4096) then an 8192
        // MAP_SHARED mapping on bfd.
        let c = read_anchor(HELPER_C);
        assert!(c.contains("FM_BUSSZ 4096ul"), "FM_BUSSZ drifted");
        assert!(
            c.contains("fm_ftruncate((int)bfd, FM_BUSSZ)"),
            "the fbus.bin truncate drifted"
        );
        let mmap_at = c.find("W25_MAP_SHARED, (int)bfd").expect("bus mmap");
        assert!(
            c[mmap_at.saturating_sub(160)..mmap_at].contains("FM_LEN"),
            "the SIGBUS mapping lost its FM_LEN span"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-file-mmap");
        for (name, surface) in [("sidecar", sidecar.as_str()), ("row", row)] {
            assert!(
                !surface.contains("the 8 KiB file"),
                "F-W25FM-REV-3: {name} still calls the probed \
                 fbus.bin 'the 8 KiB file' -- it is 4 KiB \
                 (mapped for 8 KiB)"
            );
            assert!(
                surface.contains("4 KiB"),
                "F-W25FM-REV-3: {name} does not name the 4 KiB EOF"
            );
        }
        // The landmark itself must still be carried.
        assert!(sidecar.contains("adlo=00007f89b405e000"));
        assert!(row.contains("adlo=00007f89b405e000"));
        // Carrier re-read: the SIGBUS verdict is verbatim.
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("w25fm w bus sig=7 sno=7 code=2 adlo=00007f89b405e000")
                .count(),
            1,
            "carrier bus mark drifted"
        );
    }

    // === F-W25FM-REV-4: the tag-impossibility reason is the real
    //     one

    /// Re-derived: the arithmetic is recomputed from the tag
    /// itself -- `W25FM-SHARED-a51` carries 6 bytes below 0x40
    /// and 10 inside the 0x40..0x7f fill alphabet, so "every
    /// tag byte sits below 0x40" was false while the
    /// conclusion stands via the <0x40 bytes. Both surfaces
    /// (helper comment + lane doc) now name the real reason
    /// and keep the "never appear" conclusion.
    #[test]
    fn corr_rev4_tag_byte_reason_corrected() {
        // The arithmetic, independently recomputed off the
        // committed tag literal.
        const TAG: &[u8; 16] = b"W25FM-SHARED-a51";
        let below = TAG.iter().filter(|&&b| b < 0x40).count();
        let inside = TAG.iter().filter(|&&b| (0x40..=0x7f).contains(&b)).count();
        assert_eq!(below, 6, "tag <0x40 byte count drifted");
        assert_eq!(inside, 10, "tag in-fill byte count drifted");
        // The fill alphabet produces only 0x40..0x7f -- the
        // tag bytes below 0x40 are what make the tag
        // impossible inside the fill.
        let c = read_anchor(HELPER_C);
        assert!(c.contains("\"W25FM-SHARED-a51\""), "tag drifted");
        assert!(c.contains("0x40 + (i & 0x3f)"), "fill alphabet drifted");
        let doc = read_anchor(LANE_DOC);
        for (name, surface) in [("helper", c.as_str()), ("doc", doc.as_str())] {
            let buggy = surface.contains("every tag byte sits below 0x40");
            let conclusion_kept = surface.contains("never appear");
            assert!(
                !buggy && conclusion_kept,
                "F-W25FM-REV-4: {name} still claims every tag byte \
                 sits below 0x40 (10/16 sit inside 0x40..0x7f; the \
                 fill-proof bytes are the <0x40 tag bytes)"
            );
        }
    }

    // === F-W25FM-REV-5: the doc counts thirteen tallies

    /// Re-derived: the leg declares exactly 13 `w25fm_*` tally
    /// counters (the same list the doc enumerates) and the
    /// lane doc now says thirteen in both places.
    #[test]
    fn corr_rev5_thirteen_wire_tallies() {
        // Code re-anchor: the thirteen counter decls exist.
        let leg = read_anchor(LEG_RS);
        for field in [
            "mnt", "map", "wrt", "syn", "fsy", "dsy", "prv", "bus", "vrd", "ok", "mk", "wf", "vf",
        ] {
            let needle = format!("let mut w25fm_{field} = 0u64;");
            assert!(leg.contains(&needle), "tally missing: {field}");
        }
        let doc = read_anchor(LANE_DOC);
        let fixed = (doc.contains("hirteen wire tallies")
            || doc.contains("hirteen tally")
            || doc.contains("13 wire tallies")
            || doc.contains("13 tally"))
            && !doc.contains("welve wire tallies")
            && !doc.contains("welve tally");
        assert!(
            fixed,
            "F-W25FM-REV-5: doc still says 'twelve' for the \
             13-tally census"
        );
        // Carrier re-read: the census print carries all
        // thirteen tallied fields.
        let log = read_anchor(LOG);
        assert!(log.contains(
            "w25fm done: img=1 gen=3 stq=519 mnt=2 map=1 \
             wrt=1 syn=1 fsy=1 dsy=1 prv=1 bus=1 vrd=1 ok=1 mk=1 \
             wf=1 vf=1"
        ));
    }

    // === F-W25FM-REV-6: seven commands + the helper-internal
    //     sync point

    /// Re-derived: the committed gen-0 script is seven
    /// commands with no `sync` applet (re-anchored verbatim
    /// from leg.rs); durability rides inside the helper (file
    /// fsync + directory fsync emitting `w dsy rc=`); the lane
    /// doc narrates seven commands and the fm leg comment no
    /// longer carries the stale `sync` claim (the w25fp
    /// block's identical sentence stays -- its script does
    /// run `sync`).
    #[test]
    fn corr_rev6_seven_commands_helper_sync() {
        // Code re-anchor: the gen-0 script verbatim, byte
        // counted -- seven commands, no `sync`.
        let leg = read_anchor(LEG_RS);
        let g0 = concat!(
            "echo w25fm-g0-start\\nmkdir -p /mnt/fm\\n",
            "mount -t ext2 /dev/vda1 /mnt/fm || mount -t ext4 /dev/vda1 /mnt/fm || mount /dev/vda1 /mnt/fm\\n",
            "rc=$?\\n/usr/bin/w25fmmap w /mnt/fm/fmap.bin /mnt/fm/fbus.bin\\n",
            "brc=$?\\necho w25fm-mnt-rc=$rc w25fm-brc=$brc w25fm-w-fed > /dev/hvc0\\n"
        );
        assert!(leg.contains(g0), "gen-0 script drifted");
        let g0_lo = line_idx(&leg, "echo w25fm-g0-start");
        let g0_hi = line_idx(&leg, "w25fm-w-fed > /dev/hvc0");
        let g0_slice: String = leg.lines().skip(g0_lo).take(g0_hi - g0_lo + 1).collect();
        assert!(
            !g0_slice.contains("\\nsync\\n"),
            "gen-0 script carries a bare `sync`"
        );
        // FIXED surfaces: the doc drops "eight commands"; the
        // fm comment's stale `sync` claim is gone (<=1 = the
        // w25fp block's honest twin).
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("eight commands"),
            "F-W25FM-REV-6: doc still narrates eight commands \
             incl. sync; the wire is seven (no sync)"
        );
        assert!(
            doc.contains("seven commands") || doc.contains("Seven commands"),
            "F-W25FM-REV-6: doc does not name the seven-command path"
        );
        let fm_sync_claim = leg.matches("`sync` is the durability point").count();
        assert!(
            fm_sync_claim <= 1,
            "F-W25FM-REV-6: the fm leg comment still claims `sync` \
             is the durability point ({fm_sync_claim} occurrences; \
             only the w25fp block's is true)"
        );
        assert!(
            !leg.contains("Eight commands on the gen-0"),
            "F-W25FM-REV-6: leg comment still says Eight commands"
        );
        // The helper-internal durability point is re-anchored:
        // directory fsync on the O_DIRECTORY fd emitting
        // `w dsy rc=`.
        let c = read_anchor(HELPER_C);
        for needle in ["W25_O_DIRECTORY", "fm_fsync((int)dfd)", "w25fm w dsy rc="] {
            assert!(c.contains(needle), "helper missing {needle}");
        }
        // Carrier re-read: the dsy mark landed on the
        // committed run.
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25fm w dsy rc=0").count(), 1);
    }

    // === F-W25FM-REV-7: the impl pin asserts the full ordering
    //     chain the sidecar names

    /// Re-derived: the impl pin now anchors `dsy` and `bus`
    /// and asserts `wr < dsy`, `dsy < bus`, `bus < reset`
    /// alongside the original `wr < reset`, `reset < ok`,
    /// `ok < done` -- the sanctioned "extend the pin" option,
    /// so the sidecar's ordering claim stands verbatim. The
    /// full chain is re-derived on the committed carrier.
    #[test]
    fn corr_rev7_ordering_full_chain_pinned() {
        // The impl pin's re-anchors stay plus the two new
        // anchors and the three new links.
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "let wr = log.find(\"w25fm w wr n=\")",
            "let dsy = log.find(\"w25fm w dsy rc=\")",
            "let bus = log.find(\"w25fm w bus sig=\")",
            "wr < dsy",
            "dsy < bus",
            "bus < reset",
            "wr < reset",
            "reset < ok",
            "ok < done",
        ] {
            assert!(pin.contains(needle), "impl pin ordering drifted: {needle}");
        }
        // The chain the sidecar names is asserted on the
        // committed carrier: wr < dsy < bus < reset < match <
        // census.
        let log = read_anchor(LOG);
        let wr = line_idx(&log, "w25fm w wr n=8192");
        let dsy = line_idx(&log, "w25fm w dsy rc=0");
        let bus = line_idx(&log, "w25fm w bus sig=7");
        let reset = line_idx(&log, "SYS_VM_RESET gen=1");
        let vrd = line_idx(&log, "w25fm v rd n=8192");
        let census = line_idx(&log, "w25fm done: img=1");
        assert!(
            wr < dsy && dsy < bus && bus < reset && reset < vrd && vrd < census,
            "carrier ordering wr < dsy < bus < reset < match < census broken"
        );
    }

    // === F-W25FM-REV-8: the impl pin checks every carried
    //     mount verdict

    /// Re-derived: the impl pin's `||`-escape check is gone;
    /// it collects every `[VMM][hvc0] w25fm-mnt-rc=` line and
    /// asserts each carries `=0` -- a mixed carrier now fails.
    /// The committed carrier is re-read with the same
    /// per-line discipline: exactly two verdict lines, both
    /// rc=0.
    #[test]
    fn corr_rev8_mnt_verdicts_checked_per_line() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("[VMM][hvc0] w25fm-mnt-rc="),
            "impl pin mnt needle drifted"
        );
        let weak_escape = pin.contains("|| log.contains(\"[VMM][hvc0] w25fm-mnt-rc=0\")");
        let per_line = pin.contains("for line in carried")
            && pin.contains("line.contains(\"w25fm-mnt-rc=0\")");
        assert!(
            !weak_escape && per_line,
            "F-W25FM-REV-8: impl pin mount check is not the \
             per-line form"
        );
        // The same per-line check re-run on the committed
        // carrier: every carried verdict is rc=0.
        let log = read_anchor(LOG);
        let carried: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("[VMM][hvc0] w25fm-mnt-rc="))
            .collect();
        assert_eq!(carried.len(), 2, "carried verdict count drifted");
        for line in carried {
            assert!(
                line.contains("w25fm-mnt-rc=0"),
                "carried mount verdict is not rc=0: {line}"
            );
        }
    }

    // === The defect pins + finding ids are intact

    /// The eight `defect_*_w25fm_revN` pin names exist verbatim
    /// in the frozen review pin file, the eight finding ids
    /// exist in the review doc, and the append-only corrective
    /// addendum marks all eight CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25fm_rev1_priv_leg_file",
            "defect_n_w25fm_rev2_pchk_gloss",
            "defect_n_w25fm_rev3_bus_file_size",
            "defect_n_w25fm_rev4_tag_byte_below_40",
            "defect_n_w25fm_rev5_twelve_tallies",
            "defect_m_w25fm_rev6_stale_sync_eight",
            "defect_n_w25fm_rev7_ordering_overclaim",
            "defect_n_w25fm_rev8_mnt_check_unsound",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25FM-REV-1",
            "F-W25FM-REV-2",
            "F-W25FM-REV-3",
            "F-W25FM-REV-4",
            "F-W25FM-REV-5",
            "F-W25FM-REV-6",
            "F-W25FM-REV-7",
            "F-W25FM-REV-8",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-file-mmap)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            8,
            "the addendum must close exactly the eight findings"
        );
    }

    // === Scope guard: records + comment-text + the sanctioned
    //     impl-pin check -- zero production bytes

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, or `libveridian`
    /// bytes; the `vmm_smoke` delta is exactly the fm block
    /// comment and the `tools` delta is exactly the helper's
    /// tag comment -- both verified comment-only off the real
    /// diff; the frozen review pin file is byte-identical;
    /// every changed path is in the declared set.
    #[test]
    fn corr_scope_records_and_test_domain() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(&base, &["kernel/src", "shared", "init", "libveridian"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        // The two code-surface edits are comment text only --
        // proven off the real -U0 diffs: every changed line is
        // a comment.
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            smoke,
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly the leg: {smoke:?}"
        );
        for line in changed_lines(&base, LEG_RS) {
            assert!(
                line.trim_start().starts_with("//"),
                "vmm_smoke delta edits non-comment text: {line:?}"
            );
        }
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![HELPER_C.to_string()],
            "tools delta must be exactly the helper: {tools:?}"
        );
        for line in changed_lines(&base, HELPER_C) {
            let t = line.trim_start();
            assert!(
                t.starts_with('*'),
                "tools delta edits non-comment text: {line:?}"
            );
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        // Every changed path is declared -- records + pins +
        // lib admits + the lane's own deliverables.
        let all = diff_names(&base, &["."]);
        assert!(
            !all.is_empty(),
            "the lane delta is empty -- run on the committed tree"
        );
        for n in &all {
            let declared = [
                TRACKER,
                LANE_DOC,
                LANE_SIDECAR,
                REVIEW_DOC,
                CORR_DOC,
                SIDECAR,
                IMPL_PIN,
                SELF_RS,
                LIB,
                GITIGNORE,
                LEG_RS,
                HELPER_C,
            ]
            .contains(&n.as_str())
                || n.starts_with("kernel/logs/corr-w25-file-mmap/");
            assert!(declared, "lane delta touches undeclared {n}");
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, and `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-file-mmap |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-file-mmap |"));
        assert!(
            tracker_row(&ledger, "w25-file-mmap").is_ascii()
                && tracker_row(&ledger, "corr-w25-file-mmap").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_file_mmap;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_file_mmap;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_file_mmap\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-file-mmap |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FM-REV-1",
            "F-W25FM-REV-2",
            "F-W25FM-REV-3",
            "F-W25FM-REV-4",
            "F-W25FM-REV-5",
            "F-W25FM-REV-6",
            "F-W25FM-REV-7",
            "F-W25FM-REV-8",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            IMPL_PIN,
            HELPER_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        // leg.rs carries pre-existing non-ASCII outside this
        // lane's window -- the corrected fm comment block is
        // the window just above W25FM_GEN_SCRIPTS.
        let leg = read_anchor(LEG_RS);
        let fm_at = line_idx(&leg, "const W25FM_GEN_SCRIPTS");
        let fm_window: String = leg
            .lines()
            .skip(fm_at.saturating_sub(40))
            .take(40)
            .collect();
        assert!(
            fm_window.is_ascii(),
            "non-ASCII in the corrected fm comment block"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-file-mmap/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-file-mmap/**/*.log",
            "!kernel/logs/corr-w25-file-mmap/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
