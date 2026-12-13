//! r_audit_loader2 -- lane audit-w25-loader
//! (audit-w25-loader): the record-only hostile SECOND-WAVE audit of
//! kernel/src/loader/ pinned at the branch's own base
//! `a8940050c` (the wave1-integration tip the lane rides on; the
//! audited SHA is the pinned base itself, the window above it is
//! records-only). Naming deviation, disclosed: `r_audit_loader` /
//! `w25-loader` doc / `## w25-audit-loader findings` are occupied by
//! the first loader audit (PR #733); this wave lands `r_audit_loader2`
//! / `docs/tracku/reviews/w25-audit-loader.md` / `### audit-w25-loader
//! findings` / TRACK-U row `| audit-w25-loader |` /
//! `kernel/logs/audit-loader/`.
//!
//!   * Scope: kernel/src/loader/{elf,mod,inventory,inventory_fill}.rs
//!     (1,190 lines primary) + the consumer spawn interior
//!     (unwind_spawn / spawn_component / consume_{,collection_}and_spawn
//!     / install_booted_components / teardown_booted_component /
//!     rollback_spawned) + component/{ustar,collection}.rs parse walks
//!     -- 7 files, 3,402 lines deep-walked; main.rs spawn legs,
//!     scheduler.rs create_user_thread, vmm.rs map_page/unmap_page and
//!     telemetry.rs init consulted at the call boundary.
//!   * Verdicts: 0c / 0M / 2m / 3n -- F-LD2-1 (m) initramfs phys
//!     window has no provenance/ownership check (only `phys_end <=
//!     (1u64<<52)` guards it before `PRESENT|USER|NO_EXECUTE` install);
//!     F-LD2-2 (n) no user-VA lower bound -- PT_LOAD at `p_vaddr = 0`
//!     maps the NULL page and `e_entry = 0` passes every gate; F-LD2-3
//!     (m) both spawn call boundaries trust BootInfo geometry
//!     (`.expect`/`panic!` on `start + DIRECT_MAP_OFFSET` + unvalidated
//!     `from_raw_parts(start, size)`); F-LD2-4 (n)
//!     `install_booted_components` refusal drops the armed BootSet --
//!     live+armed+orphaned components; F-LD2-5 (n) `find_file` ustar
//!     prefix-blind name compare.
//!   * Findings F-LD2-1..5 in `docs/tracku/reviews/w25-audit-loader.md`
//!     + `docs/tracku/AUDIT_FINDINGS.md` `### audit-w25-loader
//!     findings`; `| audit-w25-loader |` is the TRACK-U END row; the
//!     contract sidecar `kernel/logs/solo-integration/
//!     audit-loader.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/w25-audit-loader.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_loader2.rs";
    const ELF: &str = "kernel/src/loader/elf.rs";
    const LMOD: &str = "kernel/src/loader/mod.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const BASE: &str = "a8940050c";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "9fa03ddacac1fb88003f44371883530ff98c4ea0";

    /// The deep-walk census set (7 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/loader/elf.rs",
        "kernel/src/loader/mod.rs",
        "kernel/src/loader/inventory.rs",
        "kernel/src/loader/inventory_fill.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/collection.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-loader",
            "a8940050c",
            "0c / 0M / 2m / 3n",
            "F-LD2-1",
            "F-LD2-5",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "1,190",
            "## Gates",
        ] {
            assert!(d.contains(needle), "w25-audit-loader.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all five rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### audit-w25-loader findings"),
            "AUDIT_FINDINGS missing ### audit-w25-loader findings"
        );
        let sec = f.find("### audit-w25-loader findings").expect("section");
        let tail = &f[sec..];
        for n in 1..=5 {
            let row = format!("| F-LD2-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(
                line.ends_with("| OPEN |") || line.ends_with("| MERGED |"), /* Re-aim (merge-corr-w25-ld2-bootinfo): healed rows stamp MERGED */
                "F-LD2-{n} row not OPEN-or-MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 7-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 7, "scope file count drifted");
        assert_eq!(total, 3_765 /* Re-aim (lane8): 3_490 -> 3_765 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 3_402 -> 3_490 (+88 loader heals) */ "scope line census drifted");
    }

    /// F-LD2-1 (m): `honest_len` bounds the initramfs phys window by
    /// the architected width only -- `phys_end <= (1u64 << 52) &&
    /// va_end <= window_top` -- with no provenance/ownership consult
    /// before the `PRESENT|USER|NO_EXECUTE` install. Expected-red
    /// until the fix lane; healed shape: a PMM/memory-map reservation
    /// predicate joins the gate (the literal below changes).
    #[test]
    fn defect_ld2_1_initramfs_phys_no_provenance() {
        let s = read_anchor(LMOD);
        let f = s.find("let honest_len = (||").expect("honest_len drifted");
        let w = &s[f..s.len().min(f + 2_500)];
        assert!(
            w.contains("PMM")
                || w.contains("reserved")
                || !s.contains("if phys_end <= (1u64 << 52) && va_end <= window_top"),
            "F-LD2-1 healed: the phys-window gate consults a provenance/ownership source"
        );
    }

    /// F-LD2-2 (n): every `load_elf` vaddr gate is upper-only -- a
    /// PT_LOAD at `p_vaddr = 0` maps the user NULL page and
    /// `e_entry = 0` inside a PF_X byte range passes both gates.
    /// Expected-red until the fix lane; healed shape: a minimum
    /// user-VA bound joins the segment gate or the entry gate.
    #[test]
    fn defect_ld2_2_no_user_va_lower_bound() {
        let s = read_anchor(ELF);
        assert!(
            s.contains("MIN_USER_VA") || s.contains("start_vaddr < "),
            "F-LD2-2 healed: a minimum user-VA bound is present"
        );
    }

    /// F-LD2-3 (m): both spawn call boundaries trust BootInfo
    /// initramfs geometry -- `.expect`/`panic!` on `start +
    /// DIRECT_MAP_OFFSET` and `from_raw_parts(base, size)` with `size`
    /// unvalidated. Expected-red until the fix lane; healed shape:
    /// an honest_len-style validated window replaces the raw slice
    /// and the panic legs go typed.
    #[test]
    fn defect_ld2_3_spawn_bounds_trust_bootinfo() {
        let s = read_anchor(MAIN);
        assert!(
            !s.contains(".expect(\"[CM] initramfs physical address overflow\")"),
            "F-LD2-3 healed: CM leg panic-on-bootinfo is gone"
        );
        assert!(
            !s.contains(
                "panic!(\"[KERN] initrd physical address overflow with direct map offset\")"
            ),
            "F-LD2-3 healed: legacy leg panic-on-bootinfo is gone"
        );
        assert!(
            !s.contains("unsafe { core::slice::from_raw_parts(direct_ptr, initrd_size as usize) }"),
            "F-LD2-3 healed: the legacy initrd slice is now bounded"
        );
    }

    /// F-LD2-4 (n): the `install_booted_components` refusal arm prints
    /// and drops the returned BootSet -- the spawned components stay
    /// scheduled+armed but orphaned from the registry (no teardown).
    /// Expected-red until the fix lane; healed shape: the refusal arm
    /// unwinds the set (or the caller treats it fatal).
    #[test]
    fn defect_ld2_4_registry_refusal_orphans_armed() {
        let s = read_anchor(MAIN);
        let f = s
            .find("component registry install refused")
            .expect("install-refused arm drifted");
        let w = &s[f.saturating_sub(500)..s.len().min(f + 200)];
        assert!(
            w.contains("teardown") || w.contains("rollback") || !w.contains("Err(_) =>"),
            "F-LD2-4 healed: the refusal arm now unwinds the armed set"
        );
    }

    /// F-LD2-5 (n): `find_file` compares only the ustar name field
    /// `header[0..100]` and never consults the prefix field
    /// `header[345..500]` -- a `sub/manifest.vcmf` member matches a
    /// top-level lookup. Expected-red until the fix lane; healed
    /// shape: the compare covers prefix+name (or prefix-bearing
    /// members are rejected).
    #[test]
    fn defect_ld2_5_ustar_prefix_blind() {
        let s = read_anchor(USTAR);
        assert!(
            s.contains("header[345")
                || !s.contains(
                    "let name_len = header[0..100].iter().position(|&b| b == 0).unwrap_or(100);"
                ),
            "F-LD2-5 healed: the prefix field is consulted"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let m = read_anchor(LMOD);
        assert!(m.contains("let honest_len = (|| {"));
        assert!(m.contains("phys_start % PAGE_SIZE != 0"));
        assert!(m.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"));
        let e = read_anchor(ELF);
        assert!(e.contains("let start_vaddr = phdr.p_vaddr;"));
        assert!(e.contains("if vaddr_overlaps_reserved(start_page, end_page, initramfs_size)"));
        assert!(e.contains("let mut entry_in_exec_segment = false;"));
        let mn = read_anchor(MAIN);
        assert!(mn.contains("core::slice::from_raw_parts(base as *const u8, size as usize)"));
        assert!(mn.contains("component registry install refused"));
        let c = read_anchor(CONSUMER);
        assert!(c.contains("if registry.is_some() {"));
        assert!(c.contains("return Err(set);"));
        let u = read_anchor(USTAR);
        assert!(u.contains("if &header[0..name_len] == name.as_bytes() {"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let e = read_anchor(ELF);
        for n in [
            "phdr.p_filesz > phdr.p_memsz",
            "phdr.p_memsz == 0",
            "phdr.p_flags == 0",
            "if (p_flags & PF_W) != 0 && (p_flags & PF_X) != 0 {",
            "writable && executable",
            "loaded_pages_count >= MAX_LOADED_PAGES",
            "header.e_entry < end_vaddr",
            "if !entry_in_exec_segment {",
        ] {
            assert!(e.contains(n), "honest-negative drifted: {n}");
        }
        let m = read_anchor(LMOD);
        for n in [
            "fn unwind_init_spawn",
            "delete_thread(idx, None)",
            "destroy_cspace_handle(handle)",
            "destroy_vspace(pml4_frame, vspace_generation)",
            "initramfs_size = size;",
            "stack_top.0 - 8",
        ] {
            assert!(m.contains(n), "honest-negative drifted: {n}");
        }
        let c = read_anchor(CONSUMER);
        for n in [
            "fn unwind_spawn",
            "fn teardown_booted_component",
            "fn rollback_spawned",
            "DeclaredPolicyUnimplementable",
            "create_minimal_root_cspace",
            "validate_root_task_uniqueness",
            "validate_name_uniqueness",
            "validate_acyclic",
        ] {
            assert!(c.contains(n), "honest-negative drifted: {n}");
        }
        let u = read_anchor(USTAR);
        for n in [
            "&header[257..263] != USTAR_MAGIC",
            "if found.is_some() {",
            "let padded = (size + 511) & !511;",
        ] {
            assert!(u.contains(n), "honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, /* Re-aim (merge-corr-w25-io-irte): +1 row */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */ /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */ /* Re-aim (merge-w25-audit-loader): 1_242 -> 1_244 (+2 rows incl. own) */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, /* Re-aim (merge-corr-w25-io-irte): +1 decl */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */ /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */ /* Re-aim (merge-w25-audit-loader): 1_456 -> 1_458 (+2 decls incl. own) */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 7, "5 defect pins + 2 self-referential needles");
        assert_eq!(
            sites,
            1_562 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_548 -> 1_562 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_539 -> 1_548 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_532 -> 1_539 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_524 -> 1_532 (+8 r_rev_corr_lsr_rev1 pin occurrences) */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc") /* Re-aim (integrator, PR #877 merge): +64 arch heals */;
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-loader/")
                    || line == "kernel/logs/solo-integration/audit-loader.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-w25-loader |"),
            "TRACK-U missing | audit-w25-loader | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_loader2\""),
            "lib.rs MODS missing r_audit_loader2"
        );
        assert!(
            lib.contains("| audit-w25-loader |"),
            "lib.rs ROWS missing | audit-w25-loader |"
        );
        assert!(
            lib.contains("pub mod r_audit_loader2;"),
            "lib.rs missing END decl pub mod r_audit_loader2;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-w25-loader |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_loader2;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-loader/**/*.log",
            "!kernel/logs/audit-loader/**/*.txt",
            "!kernel/logs/solo-integration/audit-loader.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-loader");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-loader/sites.txt",
            "kernel/logs/audit-loader/census.txt",
            "kernel/logs/audit-loader/suite.log",
            "kernel/logs/solo-integration/audit-loader.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
