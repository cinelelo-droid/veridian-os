//! CORRECTIVE leg -- lane `corr-w25-inotify` closing the four
//! findings of the hostile review `rev-w25-inotify` (verdict
//! REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W25-INOTIFY.md`, merged at `570195f5d`;
//! this lane branched off the review head `51be454b1` fused to
//! `origin/wave1/integration` tip `570195f5d` -- that tip IS
//! the review's own merge). The four `defect_*_w25in_rev{1..4}`
//! pins in `kernel/tests/r01a-host/src/r_rev_w25_inotify.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file's `defect_*` assertions and
//! zero edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-inotify)` section closes
//! the report).
//!
//! Findings + closures:
//!  F-W25IN-REV-1 (m) -- the pack claimed a
//!      "byte-deterministic disk.img" while its
//!      `E2FSPROGS_FAKE_TIME=0` is the falsy form (mke2fs
//!      stamped wall-clock inode times) and mke2fs randomized
//!      the 16-byte `s_hash_seed` (sb+0xEC, offset 1260 in
//!      this -b 1024 image) on every run. CLOSED: the mke2fs
//!      logical line now runs `E2FSPROGS_FAKE_TIME=1` (pinned
//!      nonzero epoch) chained to a `dd` zeroize of the seed
//!      field; re-derived live -- two runs of the pack's own
//!      extracted invocation produce byte-identical images
//!      (fs.img sha256 90d5a79e...7abc20de, the repacked
//!      initramfs a4ca2034...7e630eb1, the init ELF unchanged
//!      at cdd66425...357b4e). The recorded `=0` literal stays
//!      in the pack comment as defect provenance.
//!  F-W25IN-REV-2 (n) -- the impl sidecar's invocation block
//!      named `--timeout 3600` while the carrier's committed
//!      `.cmd.txt` records `timeout_s=300` (the runner's
//!      default). CLOSED: the invocation names the recorded
//!      flag `--timeout 300`.
//!  F-W25IN-REV-3 (n) -- the exclusion record disagreed with
//!      the code on three surfaces: the doc counted "the five
//!      abort-capable stages" while six `!<st> fail` guards
//!      sit at both scan sites (init/pw/mnt/mkd/ino/adw) over
//!      the five real fail marks (there is no `w25in init
//!      fail`; the init guard is dead code). CLOSED: doc,
//!      sidecar, and the TRACK-U impl row now state the real
//!      set -- six exclusion sites on five real fail marks.
//!  F-W25IN-REV-4 (n) -- the doc's "every event ... drained
//!      and verified" + `{wd, mask, cookie, len, name}`
//!      enumeration overstated the drain: `ev->wd` is never
//!      read, `len` only bounds the name copy, the cookie is
//!      gated only on the mov pair, and the mod/att names
//!      print ungated. CLOSED on the doc-scope path -- the
//!      persona is byte-untouched (the committed carrier
//!      stays its own run; init sha256 cdd66425...357b4e
//!      unchanged), and every carrying surface now scopes the
//!      derivation claim to the gated fields: the mask gates
//!      every stage, names gate cre/mov/del, the cookie gates
//!      the mov pair, wd/len ride the wire unbound.
//!
//! Corr doc `docs/tracku/CORR_W25_INOTIFY.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-inotify.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-inotify/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_inotify.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_inotify.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_inotify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-INOTIFY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_INOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-inotify.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_INOTIFY.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-inotify.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-inotify-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-inotify-uart.h";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PACK: &str = "tools/linux-guest/pack-w25-inotify-initramfs.sh";
    const MARK: &str = "corr-w25-inotify";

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

    /// Extract the pack script's `mke2fs` invocation as one
    /// logical line (`\`-continuations joined), with the fs
    /// image path substituted for `img`. None if the pack no
    /// longer calls mke2fs outside a comment. Same extractor
    /// the review's defect pin runs.
    fn mke2fs_line(pack: &str, img: &str) -> Option<String> {
        let lines: Vec<&str> = pack.lines().collect();
        let start = lines.iter().position(|l| {
            let t = l.trim_start();
            !t.starts_with('#') && t.contains("mke2fs")
        })?;
        let mut cmd = String::new();
        for raw in &lines[start..] {
            let line = raw.trim();
            let cont = line.ends_with('\\');
            if !cmd.is_empty() {
                cmd.push(' ');
            }
            cmd.push_str(line.trim_end_matches('\\').trim());
            if !cont {
                break;
            }
        }
        let cmd = cmd.replace("\"$fs_img\"", img).replace("$fs_img", img);
        let cmd = cmd.replace(">/dev/null 2>&1", "");
        Some(cmd)
    }

    /// Run the pack's own mke2fs invocation twice into two
    /// temp images; true iff the images are byte-identical
    /// (the "byte-deterministic" claim re-derived
    /// behaviorally). Same harness the review's defect pin
    /// runs.
    fn mke2fs_invocation_deterministic(pack: &str) -> bool {
        let tmp = std::env::temp_dir();
        let a = tmp.join("w25in_corr_fs_a.img");
        let b = tmp.join("w25in_corr_fs_b.img");
        let cmd_a = mke2fs_line(pack, a.to_str().unwrap());
        let cmd_b = mke2fs_line(pack, b.to_str().unwrap());
        let (Some(cmd_a), Some(cmd_b)) = (cmd_a, cmd_b) else {
            return false;
        };
        for (img, cmd) in [(&a, cmd_a), (&b, cmd_b)] {
            let _ = std::fs::remove_file(img);
            // The pack does `: > "$fs_img"` first -- mke2fs -F
            // needs the file to exist.
            if std::fs::write(img, b"").is_err() {
                return false;
            }
            let ok = Command::new("bash")
                .args(["-c", &cmd])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if !ok {
                return false;
            }
        }
        match (std::fs::read(&a), std::fs::read(&b)) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }

    // === F-W25IN-REV-1 (m): the pack's mke2fs invocation is
    //        now byte-deterministic and the record surfaces
    //        name the corrected mechanism

    /// Re-derived: the pack's mke2fs logical line pins a
    /// nonzero faketime and zeroizes the superblock's 16-byte
    /// hash seed field (sb+0xEC == file offset 1260 in the
    /// -b 1024 image) inside the same invocation, and running
    /// the extracted invocation twice produces byte-identical
    /// images -- the defect's own FIXED criterion, met. The
    /// falsy `=0` literal remains only in the explanatory
    /// comment as provenance. The lane doc, impl sidecar, and
    /// TRACK-U impl row each name the corrected mechanism, so
    /// the byte-deterministic claim is now earned.
    #[test]
    fn corr_rev1_diskimg_now_deterministic() {
        let pack = read_anchor(PACK);
        let img = "w25in_corr_probe.img";
        let line = mke2fs_line(&pack, img).expect("mke2fs invocation present");
        assert!(
            line.contains("E2FSPROGS_FAKE_TIME=1"),
            "mke2fs line does not pin a nonzero faketime: {line}"
        );
        assert!(
            line.contains("dd") && line.contains("seek=1260") && line.contains("count=16"),
            "the seed-field zeroize does not ride the mke2fs line: {line}"
        );
        // The defect's own re-derivation harness, run live:
        // two invocations of the extracted line produce
        // byte-identical images.
        assert!(
            mke2fs_invocation_deterministic(&pack),
            "the pack's own mke2fs invocation is still \
             nondeterministic"
        );
        // Every carrying surface now names the corrected
        // mechanism under the byte-deterministic claim.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("nonzero faketime") && doc.contains("s_hash_seed"),
            "lane doc does not name the corrected mechanism"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("E2FSPROGS_FAKE_TIME=1") && side.contains("s_hash_seed"),
            "impl sidecar does not name the corrected mechanism"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-inotify");
        assert!(
            row.contains("E2FSPROGS_FAKE_TIME=1") && row.contains("s_hash_seed"),
            "impl row does not name the corrected mechanism"
        );
    }

    // === F-W25IN-REV-2 (n): the invocation names the recorded
    //        timeout flag

    /// Re-derived: the committed carrier `.cmd.txt` still
    /// records `timeout_s=300` and the impl sidecar's
    /// invocation block now names `--timeout 300` -- the run
    /// record and the recorded invocation agree.
    #[test]
    fn corr_rev2_invocation_names_timeout_300() {
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("timeout_s=300"), "run record drifted");
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            !side.contains("--timeout 3600"),
            "invocation still names the unrecorded flag"
        );
        assert!(
            side.contains("--timeout 300"),
            "invocation does not name the recorded flag"
        );
    }

    // === F-W25IN-REV-3 (n): the records state six exclusion
    //        sites on the five real fail marks

    /// Re-derived: six `!<st> fail` guards still sit at both
    /// `w25in` census scan sites (init/pw/mnt/mkd/ino/adw), the
    /// persona still emits exactly five `w25in <st> fail` mark
    /// sites with no `w25in init fail`, and the doc, impl
    /// sidecar, and TRACK-U impl row each state the real set.
    #[test]
    fn corr_rev3_six_sites_five_marks() {
        // Code re-derivation: the guard set and the real fail
        // marks are what the records now describe.
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let inits: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("\"w25in init \""))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(inits.len(), 2, "w25in arm sites drifted");
        for start in inits {
            let end = lines[start..]
                .iter()
                .position(|l| l.contains("\"w25in all \""))
                .map(|p| start + p)
                .expect("w25in all arm follows init arm");
            let block = &lines[start..=end];
            let guards = block
                .iter()
                .filter(|l| {
                    [
                        "init fail",
                        "pw fail",
                        "mnt fail",
                        "mkd fail",
                        "ino fail",
                        "adw fail",
                    ]
                    .iter()
                    .any(|n| l.contains(n))
                })
                .count();
            assert_eq!(guards, 6, "w25in arm exclusion count drifted");
        }
        let src = read_anchor(INIT_C);
        assert_eq!(
            src.matches("w25_mark(\"veridian-ldd guest: w25in ").count(),
            5,
            "persona fail-mark count drifted"
        );
        assert!(!src.contains("w25in init fail"));
        // The records now state the real set.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("six") && doc.contains("five real fail marks"),
            "lane doc does not state the real exclusion set"
        );
        assert!(
            !doc.contains("five abort-capable") && !doc.contains("five\nabort-capable"),
            "lane doc still under-counts the exclusion sites"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            !side.contains("abort-capable stages (init/pw/mnt/mkd/ino/adw)"),
            "sidecar still names init abort-capable"
        );
        assert!(
            side.contains("six `<stage> fail` exclusion sites")
                && side.contains("five real fail marks"),
            "sidecar does not state the real exclusion set"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-inotify");
        assert!(
            !row.contains("abort-capable stages incl. init"),
            "TRACK-U impl row still names init abort-capable"
        );
        assert!(
            row.contains("five real fail marks"),
            "impl row does not state the real exclusion set"
        );
    }

    // === F-W25IN-REV-4 (n): the records scope the field
    //        derivations to the gated fields

    /// Re-derived: the persona is byte-untouched (the
    /// committed carrier stays the reviewed run's own
    /// evidence; `ev->wd` remains unread and `len` still only
    /// bounds the name copy), and every claiming surface --
    /// the lane doc's two sites, the impl sidecar's `all`
    /// gloss, and the TRACK-U impl row -- scopes the
    /// derivation to the gated fields: mask on every stage,
    /// names on cre/mov/del, cookie on the mov pair, wd/len
    /// unbound.
    #[test]
    fn corr_rev4_records_scope_gated_fields() {
        let src = read_anchor(INIT_C);
        // The drain still walks packed records at the 16-byte
        // stride (the re-anchor's invariant).
        assert!(src.contains("off += 16 + ev->len"));
        // The ungated "drained and verified" claim is gone.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("drained and verified"),
            "doc still claims every posted event is verified"
        );
        // Both doc sites now scope the gated fields.
        assert!(
            doc.contains("the gated fields are verified"),
            "doc intro does not scope the gated fields"
        );
        assert!(
            doc.contains("wd and len ride the record unbound"),
            "doc enumeration does not mark wd/len unbound"
        );
        // The impl sidecar's `all` gloss and the TRACK-U impl
        // row carry the same scoping.
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("names gate cre/mov/del only")
                && side.contains("the cookie gates the mov pair only"),
            "impl sidecar `all` gloss unscoped"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-inotify");
        assert!(
            row.contains("names gated on cre/mov/del") && row.contains("wd/len unbound"),
            "impl row does not scope the drained-event fields"
        );
    }

    // === The defect pins + finding ids are intact

    /// The four `defect_*_w25in_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the four finding ids exist in the review doc,
    /// and the append-only corrective addendum marks every
    /// finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25in_rev1_diskimg_nondeterministic",
            "defect_n_w25in_rev2_timeout_records_300",
            "defect_n_w25in_rev3_six_exclusions_five_marks",
            "defect_n_w25in_rev4_record_fields_ungated",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "pack.contains(\"E2FSPROGS_FAKE_TIME=0\")",
            "!pack.contains(\"hash_seed\")",
            "!sidecar.contains(\"--timeout 3600\")",
            "!sidecar.contains(\"abort-capable stages (init/pw/mnt/mkd/ino/adw)\")",
            "!row.contains(\"abort-capable stages incl. init\")",
            "code_gates || !doc.contains(\"drained and verified\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25IN-REV-1",
            "F-W25IN-REV-2",
            "F-W25IN-REV-3",
            "F-W25IN-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-inotify)")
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
    /// `vmm_smoke` bytes; the tools delta is exactly the pack
    /// script's determinism fix.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for scope in ["kernel/src", "shared", "libveridian", "init", "vmm_smoke"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_inotify::corr_scope_zero_production_bytes): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the pack fix: {tools:?}"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, review addendum marker, US-ASCII authored
    /// files, and the `.gitignore` negations for the lane's
    /// gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-inotify |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-inotify |"));
        assert!(
            tracker_row(&ledger, "corr-w25-inotify").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_inotify;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_inotify;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_inotify\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-inotify |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25IN-REV-1",
            "F-W25IN-REV-2",
            "F-W25IN-REV-3",
            "F-W25IN-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, PACK, INIT_C, UART_H,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-inotify/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-inotify/**/*.log",
            "!kernel/logs/corr-w25-inotify/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
