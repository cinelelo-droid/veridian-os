//! CORRECTIVE leg -- lane `corr-w24-ap-bringup-bound` closing all
//! four findings of the hostile review `rev-w24-ap-bringup-bound`
//! (verdict REVISE -- 0c/0M/2m/2n, report
//! `docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md`). The
//! `defect_*_w24ap_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). F-W24AP-REV-1 and
//! F-W24AP-REV-2 are real machinery fixes in the lane's declared
//! test domain (`vmm_smoke/src/linux_leg/smp_entry.rs`, the
//! `w24_ept_diag` arm); F-W24AP-REV-3 corrects the TRACK-U row's
//! pin count; F-W24AP-REV-4 names the uncommitted source toggle in
//! the impl sidecar's companion-run recipe. Zero
//! kernel/src/shared/init/tools bytes.
//!
//! No corrective carrier re-run is owed: the diag arm is bound-side
//! machinery that fired zero times on both committed carriers --
//! the review itself verified that -- so the committed carrier
//! stays the runtime evidence under the frozen pins, and each
//! fix's obligation is re-derived host-side below (the corrected
//! match re-read against the door's real enum, the widened band
//! re-parsed and probed against the kernel-VA classes the
//! committed log itself records, the impl pin's test count
//! re-counted live, the sidecar's companion window re-read for
//! the named toggle).
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W24AP-REV-1 (m) -- `w24_ept_diag`'s access-class decode now
//!      matches the door's `MemAccess { Read=0, Write=1, Exec=2,
//!      ReadWrite=3 }` at `p1 = gva | access<<60` (vm.rs): 0=read,
//!      1=write, 2=exec, 3=read-write, and a nibble above 3 (a
//!      kernel-VA gva ORing its own bits 60-63 into the field)
//!      prints "?" rather than a wrong label. The invented `cond`
//!      and the mislabeled arms are gone.
//!  F-W24AP-REV-2 (m) -- the kptr scan's band is now
//!      `0xffff_8800_0000_0000..=0xffff_ffff_ffff_ffff`: the whole
//!      top half from the physmap base, covering the kernel-text
//!      class tr_start lands in (~0xffffffff81xxxxxx, the pointer
//!      the scan exists to find) and the physmap class below it
//!      (the committed exit-21 GS_BASE value 0xffff88808bc8c000).
//!  F-W24AP-REV-3 (n) -- the TRACK-U `| w24-ap-bringup-bound |`
//!      row's pin cell now reads "6 tests" (the committed pin
//!      file's real count, re-counted live).
//!  F-W24AP-REV-4 (n) -- the sidecar's COMPANION RUN section now
//!      names the toggle: run 2 ran with the three authored-page
//!      map sites (ZPAGE, GDT, ACPI) reverted from perms_rwx to
//!      perms_rw as an uncommitted source edit, restored after.
//!
//! Corr doc `docs/tracku/CORR_W24_AP_BRINGUP_BOUND.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-ap-bringup-bound.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_ap_bringup_bound.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-AP-BRINGUP-BOUND.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_AP_BRINGUP_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-ap-bringup-bound.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_AP_BRINGUP_BOUND.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_ap_bringup_bound.rs";
    const SMP_ENTRY: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CARRIER_LOG: &str = "kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-ap-bringup-bound";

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

    /// Parse `(LO..HI)` / `(LO..=HI)` off the one line carrying
    /// `needle` -- the kptr scan's VA band, exactly as the defect
    /// pin parses it.
    fn band_bounds(entry: &str, needle: &str) -> (u64, u64) {
        let line = entry
            .lines()
            .find(|l| l.contains(needle))
            .expect("kptr scan line lost");
        let open = line.find('(').expect("kptr predicate shape drifted");
        let dots = line.find("..").expect("kptr range drifted");
        let close = line.find(')').expect("kptr range drifted");
        let parse = |s: &str| -> u64 {
            u64::from_str_radix(
                &s.trim()
                    .trim_start_matches('=')
                    .trim()
                    .replace('_', "")
                    .replace("0x", ""),
                16,
            )
            .expect("kptr bound parse")
        };
        (parse(&line[open + 1..dots]), parse(&line[dots + 2..close]))
    }

    // === F-W24AP-REV-1: the access class decodes the real enum ===

    /// Re-derived: the door encodes `p1 = gva | ((access as u64)
    /// << 60)` over `MemAccess { Read=0, Write=1, Exec=2,
    /// ReadWrite=3 }` (vm.rs), and the fixed `match p1 >> 60` in
    /// `w24_ept_diag` names every class the enum emits --
    /// `0 => "read"`, `1 => "write"`, `2 => "exec"`,
    /// `3 => "read-write"`, `_ => "?"` for a nibble a kernel-VA
    /// gva corrupts. The mislabeled `1 => "read"` and the invented
    /// `3 => "cond"` are gone.
    #[test]
    fn corr_rev1_acc_decodes_real_classes() {
        // The door encoding, re-read off kernel/src/vm.rs.
        let vm = read_anchor(VM_RS);
        for (disc, variant) in [(0u8, "Read"), (1, "Write"), (2, "Exec"), (3, "ReadWrite")] {
            assert!(
                vm.contains(&format!("{variant} = {disc}")),
                "vm.rs lost MemAccess::{variant} = {disc}"
            );
        }
        assert!(
            vm.contains("(access as u64) << 60"),
            "the door's access<<60 encoding drifted"
        );
        // The corrected decode, re-read off the fixed arm: every
        // emitted class names its real label.
        let entry = read_anchor(SMP_ENTRY);
        let at = entry.find("match p1 >> 60").expect("acc match lost");
        let end = entry[at..].find("};").map(|i| at + i).expect("acc match");
        let block = &entry[at..end];
        for (disc, label) in [(0u8, "read"), (1, "write"), (2, "exec"), (3, "read-write")] {
            assert!(
                block.contains(&format!("{disc} => \"{label}\"")),
                "acc decode lost {disc} => {label:?} (MemAccess label)"
            );
        }
        assert!(
            block.contains("_ =>"),
            "the corrupt-field fallback arm is gone"
        );
        // The defects themselves: gone, anywhere in the file.
        assert!(
            !entry.contains("1 => \"read\""),
            "Write(1) still decodes as read"
        );
        assert!(
            !entry.contains("3 => \"cond\""),
            "ReadWrite(3) still decodes as the invented cond"
        );
        assert!(
            !entry.contains("\"cond\""),
            "the invented class name remains anywhere"
        );
    }

    // === F-W24AP-REV-2: the band covers the kernel-VA classes ===

    /// Re-derived live: parse the scan's `(LO..HI)` band off
    /// smp_entry.rs, then probe it with the kernel-VA classes the
    /// committed carrier itself records -- the exit-11 rip
    /// 0xffffffff812a058b (kernel text, the class tr_start lands
    /// in: the review's own bound ~0xffffffff81xxxxxx) and the
    /// exit-21 GS_BASE value 0xffff88808bc8c000 (physmap). The old
    /// band 0xffffff8000000000..0xffffffff00000000 excluded both;
    /// the fixed band must contain both, and the scan's stated
    /// purpose (the `trampoline_header->start` pointer inside
    /// blob window 0x98000..0xa0000) stays the comment's claim.
    #[test]
    fn corr_rev2_kptr_band_covers_kernel_vas() {
        let entry = read_anchor(SMP_ENTRY);
        let (lo, hi) = band_bounds(&entry, "contains(&v)");
        // The observed classes the scan exists to find, re-read
        // off the committed carrier -- not literals asserted blind.
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("rip=0xffffffff812a058b"),
            "carrier lost the kernel-text rip class"
        );
        assert!(
            log.contains("p1=0xffff88808bc8c000"),
            "carrier lost the physmap-class GS_BASE value"
        );
        for (name, v) in [
            ("kernel-text rip class", 0xffff_ffff_812a_058b_u64),
            ("kernel-text tr_start band", 0xffff_ffff_8100_0000),
            ("physmap GS_BASE class", 0xffff_8880_8bc8_c000),
            ("physmap base", 0xffff_8880_0000_0000),
        ] {
            assert!(
                lo <= v && v <= hi,
                "kptr band {lo:#x}..={hi:#x} still excludes {name} ({v:#x})"
            );
        }
        // The scan still walks the blob window holding
        // trampoline_header (0x9d000) and the header comment still
        // names tr_start -- the band fix did not hollow the scan.
        assert!(entry.contains("let mut g = 0x98000u64;"));
        assert!(entry.contains("while g < 0xa0000"));
        assert!(entry.contains("trampoline_header->start"));
        // The dead band is gone verbatim.
        assert!(
            !entry.contains("0xffff_ff80_0000_0000..0xffff_ffff_0000_0000"),
            "the dead VA-hole band remains"
        );
    }

    // === F-W24AP-REV-3: the TRACK-U row records the real count ===

    /// Re-derived: the committed impl pin file carries six
    /// `#[test]` fns (counted live) and the TRACK-U
    /// `| w24-ap-bringup-bound |` row's pin cell now says
    /// "6 tests" -- the sidecar's 6/6 already agreed.
    #[test]
    fn corr_rev3_tracku_row_recounted() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            6,
            "impl pin test count drifted"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-ap-bringup-bound");
        assert!(!row.is_empty(), "impl TRACK-U row lost");
        assert!(
            row.contains("6 tests"),
            "TRACK-U row does not record the real 6-test count"
        );
        assert!(
            !row.contains("5 tests"),
            "TRACK-U row still carries the stale 5-test count"
        );
    }

    // === F-W24AP-REV-4: the companion recipe names the toggle ===

    /// Re-derived: the impl sidecar's COMPANION RUN section now
    /// names what "Same command" elided -- run 2 ran with the
    /// three authored-page map sites reverted from perms_rwx to
    /// perms_rw as an uncommitted source toggle. The toggle's
    /// object is re-read off linux_leg.rs: the three sites carry
    /// perms_rwx at HEAD, so "reverted to perms_rw" names a real,
    /// reconstructible edit.
    #[test]
    fn corr_rev4_companion_recipe_names_toggle() {
        let side = read_anchor(LANE_SIDECAR);
        let at = side.find("COMPANION RUN").expect("companion section lost");
        let end = side[at..]
            .find("FORMAL REPRODUCTION")
            .map(|i| at + i)
            .unwrap_or(side.len());
        let section = &side[at..end];
        for needle in [
            "reverted",
            "uncommitted",
            "toggle",
            "perms_rwx",
            "perms_rw",
            "ZPAGE",
            "GDT",
            "ACPI",
        ] {
            assert!(
                section.contains(needle),
                "companion recipe does not name {needle}"
            );
        }
        // The toggle's object is real: the three authored-page map
        // sites carry perms_rwx at HEAD.
        let leg = read_anchor(LEG_RS);
        for gpa in ["ZPAGE_GPA", "GDT_GPA", "ACPI_GPA"] {
            assert!(
                leg.contains(&format!("{gpa} as u64, perms_rwx")),
                "the {gpa} map site no longer carries perms_rwx"
            );
        }
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w24ap_rev*` pin is present verbatim in the
    /// frozen review file, all four finding ids are named in the
    /// review doc, and the corrective addendum closes exactly the
    /// four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24ap_rev1_diag_acc_mislabels",
            "defect_m_w24ap_rev2_kptr_scan_dead_band",
            "defect_n_w24ap_rev3_tracku_test_count",
            "defect_n_w24ap_rev4_companion_recipe_omitted",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W24AP-REV-{n}")),
                "finding F-W24AP-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === scope ===

    /// The lane's only code touch is the mandated `w24_ept_diag`
    /// fix in `vmm_smoke/src/linux_leg/smp_entry.rs` (the declared
    /// test domain, the surface both machinery findings name):
    /// the lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`tools` bytes, the only
    /// `vmm_smoke/src` file it touches is smp_entry.rs, and the
    /// frozen review pin file carries zero bytes in the delta.
    #[test]
    fn corr_scope_is_test_domain() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(&base, &["kernel/src", "shared", "init", "tools"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let vmm = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            vmm,
            ["vmm_smoke/src/linux_leg/smp_entry.rs"],
            "unexpected vmm_smoke bytes in the lane delta: {vmm:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, the review doc, the corrected lane doc/sidecar, and
    /// this lane's sidecar. No .gitignore negation this lane --
    /// no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-ap-bringup-bound |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-ap-bringup-bound |"));
        assert!(
            tracker_row(&ledger, "w24-ap-bringup-bound").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_ap_bringup_bound;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_ap_bringup_bound;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w24_ap_bringup_bound\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w24-ap-bringup-bound |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W24AP-REV-{n}")),
                "corr doc missing F-W24AP-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
