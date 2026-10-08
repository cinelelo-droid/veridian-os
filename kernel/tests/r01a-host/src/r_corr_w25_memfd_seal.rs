//! CORRECTIVE leg -- lane `corr-w25-memfd-seal` closing the
//! five findings of the hostile review `rev-w25-memfd-seal`
//! (verdict REVISE -- 0c/0M/2m/3n, report
//! `docs/reviews/REVIEW-W25-MEMFD-SEAL.md`, merged at
//! `744e8ff14`). The `defect_{m,n}_w25md_rev{1..5}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs`
//! assert the corrected states. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-memfd-seal)`
//! section closes the report).
//!
//! Findings + closures:
//!  F-W25MD-REV-1 (m) -- `w25md ini` emitted unconditionally
//!      with a literal ` ok=1` BEFORE `if (pid != 1) park()`
//!      -- emit-before-check plus a fabricated ok field
//!      against the six emit-after-check claims surfaces.
//!      CLOSED by real fix in `w25-memfd-init.c`: the
//!      `pid != 1` bound now runs FIRST (park before the
//!      counted emit can post) and the ok field is derived
//!      (`ini_ok = pid == 1` -> ` ok=` + u32) -- the
//!      happy-path wire bytes `w25md ini pid=1 ppid=0 ok=1`
//!      stay byte-identical, so the frozen carrier log stays
//!      the evidence and the claims surfaces are TRUE again
//!      kept verbatim. The review's dispositions name this
//!      fix the prescribed remedy and require no carrier
//!      re-run.
//!  F-W25MD-REV-2 (m) -- the seal scope was misdescribed on
//!      six surfaces as memfd-only (an `FMODE_MEMFD` flag
//!      that does not exist; a '/'-tmpfs file as
//!      `self-sealed` answering -EPERM). CLOSED: all six
//!      surfaces now name the real scope -- the kernel's
//!      seals pointer covers ANY shmem inode (every tmpfs
//!      regular file included) plus hugetlbfs; a '/'-tmpfs
//!      file is born seals=0 and a writable fd ACCEPTS
//!      F_ADD_SEALS rc=0, so the '/'-file bound is
//!      unreachable because sealing succeeds there; and
//!      run-1's `w25md fail reg rc=-1` is attributed to the
//!      `!(f_mode & FMODE_WRITE)` door, not a seal-state
//!      answer.
//!  F-W25MD-REV-3 (n) -- the lane sidecar recorded the
//!      persona at 11624 bytes; the real init is 11608 (the
//!      co-cited sha256 `ecdf2672..` disproved the figure).
//!      CLOSED: the sidecar records 11608 and the corr doc
//!      records the gcc re-derivation (11608 B, sha
//!      `ecdf2672..` byte-identical on the base persona).
//!  F-W25MD-REV-4 (n) -- "every foreign w25 census printed
//!      all-zero fields" was over-broad: `w25mf done:`
//!      prints -1 sentinel fills and w25rtc/w25fp/w25fm
//!      print platform counters. CLOSED: the sidecar's two
//!      census claims are scoped to the persona-mark census
//!      list (w25sp/w25sf/w25ef/w25km/w25se/w25sm/w25pt/
//!      w25ac/w25tm) with the exceptions named.
//!  F-W25MD-REV-5 (n) -- the unexercised seal surface was
//!      named nowhere. CLOSED: the lane doc's "Unexercised
//!      surface" section names MFD_HUGETLB, the born-sealed
//!      negative bound itself, F_SEAL_FUTURE_WRITE,
//!      F_SEAL_EXEC, the writable-map-then-seal -EBUSY
//!      bound, MAP_SHARED semantics, and dup/fork seal
//!      sharing.
//!
//! Corr doc `docs/tracku/CORR_W25_MEMFD_SEAL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-memfd-seal.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-memfd-seal/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_memfd_seal.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_memfd_seal.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MEMFD-SEAL.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MEMFD_SEAL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-memfd-seal.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MEMFD_SEAL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-memfd-seal.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-memfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-memfd-uart.h";
    const MARK: &str = "corr-w25-memfd-seal";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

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

    /// `git` output helper for rev lookups.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === F-W25MD-REV-1: `w25md ini` emits only after the
    //        pid==1 check with ok derived -- the happy-path
    //        wire bytes stay byte-identical and the claims
    //        surfaces stand verbatim (now true).

    /// Re-derived by real fix: the `if (pid != 1) park()`
    /// bound precedes the ini emit, `ok=` is derived from
    /// `ini_ok = pid == 1` (a u32 emit, never a literal), and
    /// the emit order is ini < cre. The emit-discipline
    /// claims on init.c, the lane doc, the lane sidecar, the
    /// impl pin header, and the TRACK-U row are retained
    /// verbatim -- they are now true of ini as well. The
    /// frozen carrier stays the evidence: the recorded ini
    /// line `w25md ini pid=1 ppid=0 ok=1` is exactly what the
    /// fixed emit produces on the happy path.
    #[test]
    fn corr_rev1_ini_emits_after_check() {
        let c = read_anchor(INIT_C);
        assert!(
            line_idx(&c, "if (pid != 1)") < line_idx(&c, "w25md ini pid="),
            "ini still emits before the pid==1 check"
        );
        assert!(
            line_idx(&c, "if (pid != 1)") < line_idx(&c, "w25md ini pid=")
                && line_idx(&c, "w25md ini pid=") < line_idx(&c, "w25md cre fd="),
            "emit order ini < cre broken"
        );
        assert!(c.contains("park();"), "the honest bound is gone");
        assert!(c.contains("ini_ok = pid == 1"), "ok is not derived");
        assert!(
            c.contains("w25_ln_str(&ln, \" ok=\");")
                && c.contains("w25_ln_u32(&ln, (unsigned long)ini_ok)"),
            "the ini ok field is not an emitted value"
        );
        // The emit-discipline claims stand verbatim -- now
        // true of ini as well.
        assert!(c.contains("only after the stage's rc check passed"));
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("emits AFTER its own rc check"));
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("emits AFTER its own rc check"));
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("mark emits ONLY after its"));
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-memfd-seal");
        assert!(row.contains("Emit-after-check on every counted stage"));
        // The frozen carrier is still the evidence: the
        // recorded happy-path bytes match the fixed emit.
        let log = read_anchor(LOG);
        assert!(log.contains("w25md ini pid=1 ppid=0 ok=1"));
        assert_eq!(log.matches("w25md fail").count(), 0);
    }

    // === F-W25MD-REV-2: the six surfaces name the real
    //        shmem/hugetlbfs seal scope.

    /// Re-derived: none of the six surfaces carries
    /// "FMODE_MEMFD" / "self-sealed" / "memfd-only"; the
    /// shmem/hugetlbfs scope is named, the '/'-tmpfs bound's
    /// true reachability rule is recorded (born seals=0, a
    /// writable fd ACCEPTS F_ADD_SEALS -- unreachable because
    /// sealing succeeds), and run-1's -EPERM is attributed to
    /// the FMODE_WRITE door.
    #[test]
    fn corr_rev2_seal_scope_corrected() {
        let c = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        let pin = read_anchor(IMPL_PIN);
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-memfd-seal");
        for (name, src) in [
            ("uart", uart.as_str()),
            ("init.c", c.as_str()),
            ("doc", doc.as_str()),
            ("sidecar", sc.as_str()),
            ("pin", pin.as_str()),
            ("row", row),
        ] {
            for lit in ["FMODE_MEMFD", "self-sealed", "memfd-only"] {
                assert!(!src.contains(lit), "{name} still carries {lit}");
            }
        }
        assert!(uart.contains("hugetlb"), "uart omits hugetlbfs");
        assert!(doc.contains("hugetlbfs"), "doc omits hugetlbfs");
        assert!(sc.contains("hugetlbfs"), "sidecar omits hugetlbfs");
        assert!(row.contains("hugetlbfs"), "row omits hugetlbfs");
        // The true '/'-tmpfs bound: born seals=0, a writable fd
        // ACCEPTS F_ADD_SEALS -- unreachable because sealing
        // succeeds there.
        assert!(c.contains("ACCEPTS F_ADD_SEALS"));
        assert!(doc.contains("ACCEPTS F_ADD_SEALS"));
        // run-1's -EPERM attributed to the FMODE_WRITE door.
        assert!(sc.contains("!(f_mode & FMODE_WRITE)"));
        // The pinned anchors still stand.
        assert!(c.contains("/proc/sys/kernel/printk"));
        assert!(sc.contains("DEVIATIONS"));
        assert!(row.contains("w25md"));
        // The frozen log keeps the real run-2 answer verbatim.
        let log = read_anchor(LOG);
        assert!(log.contains("w25md reg rc=-22 ok=1"));
    }

    // === F-W25MD-REV-3: the sidecar records the real 11608.

    /// Re-derived: the lane sidecar drops the stale 11624
    /// figure, records 11608, and keeps the co-cited init
    /// sha256 `ecdf2672..` -- the corr doc records the gcc
    /// re-derivation that produced the figure byte-identical
    /// on the base persona (post-fix init rebuilds to the
    /// same 11608 B under a different sha -- disclosed).
    #[test]
    fn corr_rev3_sidecar_init_size_corrected() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(!sc.contains("11624"), "sidecar still says 11624");
        assert!(sc.contains("11608"), "sidecar omits 11608");
        assert!(sc.contains("ecdf2672"), "sidecar lost the sha");
        let corr = read_anchor(CORR_DOC);
        assert!(corr.contains("11608"), "corr doc omits 11608");
        assert!(corr.contains("ecdf2672"), "corr doc omits the sha");
    }

    // === F-W25MD-REV-4: the foreign-census claim is scoped
    //        to the persona-mark list with the exceptions
    //        named.

    /// Re-derived: the over-broad literal is gone, the
    /// all-zero list is scoped to persona-mark censuses, and
    /// the exceptions (`w25mf done:` -1 sentinels at the
    /// frozen log's :123886 + w25rtc/w25fp/w25fm platform
    /// counters) are named.
    #[test]
    fn corr_rev4_foreign_census_scoped() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("every foreign w25 census printed all-zero fields"),
            "over-broad literal still present"
        );
        assert!(sc.contains("foreign"), "sidecar lost 'foreign'");
        assert!(sc.contains("persona-mark census"));
        assert!(sc.contains("w25mf done:"));
        assert!(sc.contains("-1 sentinel"));
        // The re-anchor in the frozen log: `w25mf done:` at
        // :123886 does carry -1 sentinel fills (u64::MAX ==
        // 18446744073709551615 printed unsigned).
        let log = read_anchor(LOG);
        let l = log
            .lines()
            .nth(123885)
            .expect("frozen log shorter than 123886 lines");
        assert!(l.contains("w25mf done:"), ":123886 not w25mf done:");
        assert!(
            l.contains("18446744073709551615"),
            ":123886 carries no -1 sentinel"
        );
    }

    // === F-W25MD-REV-5: the lane doc names the unexercised
    //        seal surface verbatim.

    /// Re-derived: the doc carries an "Unexercised surface"
    /// section naming every item the review listed.
    #[test]
    fn corr_rev5_unexercised_surface_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("Unexercised surface"));
        for op in [
            "MFD_HUGETLB",
            "born-sealed",
            "F_SEAL_FUTURE_WRITE",
            "F_SEAL_EXEC",
            "-EBUSY",
            "MAP_SHARED",
            "dup",
            "fork",
        ] {
            assert!(doc.contains(op), "doc omits unexercised {op}");
        }
    }

    // === The five defect pins + finding ids are intact; the
    //        addendum closes exactly the five findings
    //        append-only.

    /// The five `defect_{m,n}_w25md_revN` pin names exist
    /// verbatim in the frozen review pin file, the five
    /// finding ids exist in the review doc, the append-only
    /// corrective addendum marks every finding CLOSED with
    /// the "Defect pins:" paragraph present, and the doc's
    /// pre-addendum text is byte-identical to the
    /// merge-base's (zero edits to the findings).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25md_rev1_ini_emits_before_check",
            "defect_m_w25md_rev2_seal_scope_misdescribed",
            "defect_n_w25md_rev3_sidecar_init_size_wrong",
            "defect_n_w25md_rev4_foreign_census_claim_overbroad",
            "defect_n_w25md_rev5_unexercised_surface_unnamed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MD-REV-1",
            "F-W25MD-REV-2",
            "F-W25MD-REV-3",
            "F-W25MD-REV-4",
            "F-W25MD-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-memfd-seal)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
        assert!(addendum.contains("Defect pins:"));
        // Append-only: the pre-addendum text is identical to
        // the merge-base's whole doc.
        let base = "10ef2adecad45b5da179620e0eef7cef5f08ff11"; /* heal (w25-heal-mechanical, AMBIENT_RED L957): merge_base() -> 10ef2adec -- frozen base: live merge-base moved past the lane cut */
        let orig = git_out(&["show", &format!("{base}:{REVIEW_DOC}")]);
        let prefix = doc
            .split("## Corrective addendum (corr-w25-memfd-seal)")
            .next()
            .unwrap();
        assert_eq!(
            orig.trim_end(),
            prefix.trim_end(),
            "the review doc's findings text was edited"
        );
    }

    // === Scope guard: the lane delta carries exactly the
    //        declared surfaces.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`/`shared`/`libveridian` bytes and no
    /// `init`/`vmm_smoke` bytes (the fix lives entirely in
    /// the persona + record surfaces -- the frozen carrier's
    /// happy-path wire bytes stay byte-identical so no
    /// FEATURED union ELF re-measure is owed); `tools` is
    /// exactly the F-1/F-2 sites `w25-memfd-init.c` +
    /// `w25-memfd-uart.h`; the frozen review pin file is
    /// byte-identical; the review doc carries only the
    /// append-only addendum; every other touched path is a
    /// declared record surface.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "libveridian", "init", "vmm_smoke"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![INIT_C.to_string(), UART_H.to_string()],
            "tools delta must be exactly the F-1/F-2 sites"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-MEMFD-SEAL.md",
            "docs/tracku/CORR_W25_MEMFD_SEAL.md",
            "docs/tracku/W25_MEMFD_SEAL.md",
            "kernel/logs/solo-integration/corr-w25-memfd-seal.cmd.txt",
            "kernel/logs/solo-integration/w25-memfd-seal.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            IMPL_PIN,
            SELF_RS,
            INIT_C,
            UART_H,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-memfd-seal/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, US-ASCII on every authored file,
    /// the review addendum marked, and the `.gitignore`
    /// negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-memfd-seal |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-memfd-seal |"));
        assert!(
            tracker_row(&ledger, "w25-memfd-seal").is_ascii()
                && tracker_row(&ledger, "corr-w25-memfd-seal").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_memfd_seal;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_memfd_seal;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_memfd_seal\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-memfd-seal |\""), "ROWS admit");
        // Sorted MODS insert between the inotify and
        // mmap-fault corr mods.
        let prev = line_idx(&lib, "\"r_corr_w25_inotify\"");
        let mine = line_idx(&lib, "\"r_corr_w25_memfd_seal\"");
        let next = line_idx(&lib, "\"r_corr_w25_mmap_fault\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: after the rev row, before the
        // next impl row.
        let rev_row = line_idx(&lib, "\"| w25-memfd-seal-rev |\"");
        let corr_row = line_idx(&lib, "\"| corr-w25-memfd-seal |\"");
        let mf_row = line_idx(&lib, "\"| w25-mmap-fault |\"");
        assert!(
            rev_row < corr_row && corr_row < mf_row,
            "ROWS insert not pair-adjacent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MD-REV-1",
            "F-W25MD-REV-2",
            "F-W25MD-REV-3",
            "F-W25MD-REV-4",
            "F-W25MD-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on the surfaces this lane authors
        // end-to-end (TRACKER/LIB carry pre-existing
        // non-ASCII elsewhere; the row-level asserts above
        // cover this lane's authored rows).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
            UART_H,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-memfd-seal/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-memfd-seal/**/*.log",
            "!kernel/logs/corr-w25-memfd-seal/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
