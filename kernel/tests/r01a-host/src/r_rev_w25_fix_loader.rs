//! Lane `rev-w25-fix-loader` -- HOSTILE REVIEW of the merged
//! fix-w25-loader chain (merge `1e6bee0e8` = PR #735 + integrator
//! re-aim `0f28ff9fa`), which healed audit `w25-audit-loader`'s
//! F-LD-1..5 (PR #733). Nothing was trusted: every heal site was
//! re-read at the review tip and every union/recount claim was
//! re-derived from live text.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- fix doc, audit pin, ledger
//!   MERGED rows, sidecars and this lane's own records exist.
//! - `heal_ld1_initramfs_window_checked_bounded_rollback` --
//!   loader/mod.rs validates the initramfs window once under
//!   checked arithmetic (page-rounded extent, aligned phys
//!   base, phys end inside the 52-bit architected width, VA
//!   end <= the user-stack floor); a refused window exports
//!   the absent shape (0/0 via the up-front defaults) and a
//!   mid-loop map Err rolls the partial window back via
//!   `unmap_page`. No panic-on-map leg remains.
//! - `heal_ld2_user_data_maps_nx` -- tar_flags + the
//!   inventory.rs publish map both carry
//!   `PageFlags::NO_EXECUTE`, matching the telemetry arm
//!   convention.
//! - `heal_ld3_spawn_rsp_minus8` -- consumer.rs spawn_component
//!   hands `STACK_TOP - 8` to create_user_thread (the roottask
//!   arm's ABI fix).
//! - `heal_ld4_exec_entry_gate_and_flags0` -- elf.rs: e_entry
//!   must land inside the byte range of a PT_LOAD declaring
//!   PF_X (entry_in_exec_segment armed per gated segment,
//!   consulted post-loop); p_flags == 0 segments are skipped
//!   before any flags are minted.
//! - `heal_ld5_honest_error_returns` -- the three load_elf
//!   `.expect` panic sites are honest `return None` refusals
//!   keeping the serial message; the alloc-then-map-fail arm
//!   frees the frame before returning; the file carries zero
//!   `.expect(`.
//! - `merge_union_byte_honest` -- merge `1e6bee0e8` vs parent1
//!   `62d4475e9`: every file it touched is byte-identical to
//!   the lane tip `9f8291d5b` or a pure line-set union of both
//!   parents (zero foreign lines, zero parent1 lines lost);
//!   kernel/src drift is confined to the declared four files.
//! - `reaim_fidelity_honest` -- integrator re-aim `0f28ff9fa`:
//!   audit-pin defect asserts carry healed-state needles; the
//!   62-file lexical recount (19,080 lines + the needle table);
//!   census anchors 1,150/1,363/1,123/167,319/20,180/6,804/209/
//!   657 all live-true; the R0_14 total cell is honest.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the
//!   content commit; the BASE..LANE_HEAD window is
//!   records-only; TRACK-U row + lib.rs x3 + .gitignore
//!   negations admitted; every authored surface is US-ASCII.
//!
//! Expected-red pins (findings; a corr leg flips them):
//! - `defect_n_ldrrev1_r014_cluster_cells_stale` (F-LDR-1 n) --
//!   asserts R0_14's `loader/` + `component/` LoC cells equal
//!   live recounts; at tip they read 931/18,050 vs live
//!   1,027/18,053 -- the +99 the total row's own re-aim comment
//!   claims was applied only to the total. Ambient staleness
//!   in sibling cells (acpi/cap/ipc/pci/platform/virtio) is
//!   disclosed in the doc as residual, not charged here.
//! - `defect_n_ldrrev2_ledger_elf_path` (F-LDR-2 n) -- asserts
//!   the F-LD-4/F-LD-5 ledger site cells name the real path
//!   `kernel/src/loader/elf.rs`; at tip they name
//!   `component/elf.rs`, a path that never existed
//!   (F-VR-2/F-M26-1 class).
//!
//! Own pins: 9 green re-derivation/bookkeeping pins + 2
//! expected-red defect_* pins asserting the corrected shapes
//! (flip green when a corr lane heals the records).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::collections::BTreeSet;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs";

    /// Review cut: the wave1/integration tip this lane branched
    /// from -- the integrator's post-#735 re-aim commit.
    const BASE: &str = "0f28ff9fa0868c290316813493047f001a712ac0";
    /// The merged chain under review: fix merge (PR #735), its
    /// integration parent1, and the fix lane tip (parent2).
    const FIX_MERGE: &str = "1e6bee0e8dd33b90441b9c3678679d8fe346afc9";
    const FIX_MERGE_P1: &str = "62d4475e9e464b96cd4eabbba30767b1a013bd2f";
    const FIX_LANE_TIP: &str = "9f8291d5b9ce11d591bac4832b5c57c2d57a1380";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + the evidence files.
    /// The records-pin commit that fills this constant rides above
    /// it and is not counted as the lane's authored surface
    /// (mega2 convention).
    const LANE_HEAD: &str = "54c349eff8400177506c0e14c449f3a856e4f83b";

    const LANE_DOC: &str = "docs/tracku/reviews/rev-w25-fix-loader.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_LOADER.md";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-loader.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-loader.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-loader.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_loader.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const MOD_RS: &str = "kernel/src/loader/mod.rs";
    const INVENTORY_RS: &str = "kernel/src/loader/inventory.rs";
    const ELF_RS: &str = "kernel/src/loader/elf.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";

    /// The audited scope's 62 files (this lane's own copy -- the
    /// recount is re-derived, not trusted from the audit pin's
    /// SCOPE).
    const SCOPE: &[&str] = &[
        "kernel/src/component/canonical/binary.rs",
        "kernel/src/component/canonical/binary_v2.rs",
        "kernel/src/component/canonical/binary_v3.rs",
        "kernel/src/component/canonical/fingerprint.rs",
        "kernel/src/component/canonical/fingerprint_v2.rs",
        "kernel/src/component/canonical/fingerprint_v3.rs",
        "kernel/src/component/canonical/mod.rs",
        "kernel/src/component/canonical/tests.rs",
        "kernel/src/component/canonical/v2.rs",
        "kernel/src/component/canonical/v2_writer.rs",
        "kernel/src/component/canonical/v3.rs",
        "kernel/src/component/canonical/v3_writer.rs",
        "kernel/src/component/collection.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/component/lifecycle/mod.rs",
        "kernel/src/component/lifecycle/revision_delta.rs",
        "kernel/src/component/mod.rs",
        "kernel/src/component/parse/error.rs",
        "kernel/src/component/parse/limits.rs",
        "kernel/src/component/parse/mod.rs",
        "kernel/src/component/parse/parser.rs",
        "kernel/src/component/policy/mod.rs",
        "kernel/src/component/types/architecture.rs",
        "kernel/src/component/types/backend.rs",
        "kernel/src/component/types/capability.rs",
        "kernel/src/component/types/capability_request.rs",
        "kernel/src/component/types/capability_request/tests.rs",
        "kernel/src/component/types/component_model.rs",
        "kernel/src/component/types/dependency.rs",
        "kernel/src/component/types/display_name.rs",
        "kernel/src/component/types/entrypoint.rs",
        "kernel/src/component/types/error.rs",
        "kernel/src/component/types/id.rs",
        "kernel/src/component/types/limits.rs",
        "kernel/src/component/types/mod.rs",
        "kernel/src/component/types/service_dependency.rs",
        "kernel/src/component/types/service_dependency/tests.rs",
        "kernel/src/component/types/source_manifest.rs",
        "kernel/src/component/types/source_manifest_v2.rs",
        "kernel/src/component/types/source_manifest_v2/tests.rs",
        "kernel/src/component/types/source_manifest_v3.rs",
        "kernel/src/component/types/source_manifest_v3/tests.rs",
        "kernel/src/component/types/version.rs",
        "kernel/src/component/update_assessment/assessment.rs",
        "kernel/src/component/update_assessment/binary_v1.rs",
        "kernel/src/component/update_assessment/fingerprint_v1.rs",
        "kernel/src/component/update_assessment/mod.rs",
        "kernel/src/component/update_assessment/writer_v1.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/validate/capability_request.rs",
        "kernel/src/component/validate/capability_request/tests.rs",
        "kernel/src/component/validate/manifest_v2.rs",
        "kernel/src/component/validate/manifest_v3.rs",
        "kernel/src/component/validate/manifest_v3/tests.rs",
        "kernel/src/component/validate/mod.rs",
        "kernel/src/component/validate/service_dependency.rs",
        "kernel/src/component/validate/service_dependency/tests.rs",
        "kernel/src/component/validator.rs",
        "kernel/src/loader/elf.rs",
        "kernel/src/loader/inventory.rs",
        "kernel/src/loader/inventory_fill.rs",
        "kernel/src/loader/mod.rs",
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn git_show(rev: &str, path: &str) -> Option<String> {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show");
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            None
        }
    }

    fn non_ascii(path: &str) -> usize {
        read_anchor(path).bytes().filter(|b| !b.is_ascii()).count()
    }

    fn assert_ascii(path: &str) {
        assert_eq!(non_ascii(path), 0, "{path} carries non-ASCII bytes");
    }

    /// First line index containing `needle`; usize::MAX if absent.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// wc-style line count under the merge26 convention:
    /// lossy decode (kernel/src/test.rs is non-UTF-8),
    /// `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(anchor_path(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            FIX_DOC,
            AUDIT_DOC,
            FINDINGS,
            SIDECAR,
            FIX_SIDECAR,
            TRACKER,
            LIB_RS,
            AUDIT_PIN,
            FIX_PIN,
            R0_14,
        ] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-LDR-1",
            "F-LDR-2",
            "1e6bee0e8",
            "0f28ff9fa",
            "9f8291d5b",
            "CLEAN",
            "w25-loader-rev",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let ledger = read_anchor(FINDINGS);
        // The healed rows are MERGED; this lane's own findings
        // land OPEN, queued for corr-w25-loader-rev.
        for id in [
            "| F-LD-1 |",
            "| F-LD-2 |",
            "| F-LD-3 |",
            "| F-LD-4 |",
            "| F-LD-5 |",
        ] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("ledger missing {id}"));
            assert!(row.contains("MERGED"), "{id} not MERGED");
            assert!(row.contains("#735"), "{id} not tied to PR #735");
        }
        for id in ["| F-LDR-1 |", "| F-LDR-2 |"] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("ledger missing {id}"));
            assert!(row.contains("MERGED"), "{id} not MERGED");
            assert!(row.contains("healed inline post-#741"), "{id} wrong heal record");
        }
        // Fix lane's records are honest: own-pins tail + doc
        // carry the true count (12).
        let own = read_anchor("kernel/logs/fix-w25-loader/own-pins.log");
        assert!(own.contains("12 passed"), "fix own-pins log not 12");
        let fd = read_anchor(FIX_DOC);
        for n in ["F-LD-1", "F-LD-5", "STACK_TOP - 8", "NO_EXECUTE", "12"] {
            assert!(fd.contains(n), "fix doc missing {n}");
        }
        // TRACK-U carries the fix row and (post-records-commit)
        // this lane's row.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-loader |"), "fix row missing");
    }

    /// F-LD-1: the initramfs window is validated once under
    /// checked arithmetic; refused windows export the absent
    /// shape; a mid-loop map Err rolls the partial window back.
    /// Re-read at tip -- no panic-on-map leg remains.
    #[test]
    fn heal_ld1_initramfs_window_checked_bounded_rollback() {
        let m = read_anchor(MOD_RS);
        // Up-front absent-shape defaults.
        assert!(m.contains("let mut initramfs_user_va = 0;"));
        assert!(m.contains("let mut initramfs_size = 0;"));
        let w = line_idx(
            &m,
            "let window_top = USER_STACK_TOPS[0] - USER_STACK_PAGES * PAGE_SIZE;",
        );
        assert_ne!(w, usize::MAX, "window_top missing");
        // `w` is a line index -- slice by lines, bounded at the
        // refusal arm so later-function .expect arms stay out
        // of the leg.
        let lines: Vec<&str> = m.lines().collect();
        let end = line_idx(&m, "Refusing initramfs window");
        assert_ne!(end, usize::MAX, "refusal arm missing");
        let leg: String = lines[w..end + 6].join("\n");
        for needle in [
            "size == 0 || phys_start % PAGE_SIZE != 0",
            "let len = size.checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE;",
            "let phys_end = phys_start.checked_add(len)?;",
            "let va_end = INITRAMFS_USER_VA.checked_add(len)?;",
            "phys_end <= (1u64 << 52) && va_end <= window_top",
            "while mapped < pages",
            "if mapped == pages",
            "initramfs_user_va = INITRAMFS_USER_VA;",
            "initramfs_size = size;",
            ".unmap_page(VirtAddr(INITRAMFS_USER_VA + i * PAGE_SIZE))",
            "Refusing initramfs window",
        ] {
            assert!(leg.contains(needle), "F-LD-1 leg missing {needle}");
        }
        // Ordering: skip-check, checked extent, bound compare,
        // then the bounded map loop, then the export gate, then
        // the rollback -- and no `.expect`/`unwrap` on a
        // BootInfo-declared size anywhere in the leg.
        assert!(
            line_idx(&leg, "phys_start % PAGE_SIZE != 0")
                < line_idx(&leg, "checked_add(PAGE_SIZE - 1)"),
            "order: gate before extent"
        );
        assert!(
            line_idx(&leg, "while mapped < pages") < line_idx(&leg, "if mapped == pages"),
            "order: loop before export gate"
        );
        assert!(
            line_idx(&leg, "if mapped == pages") < line_idx(&leg, "unmap_page"),
            "order: export gate before rollback"
        );
        assert!(
            !leg.contains(".expect("),
            "panic-on-map leg remains in the initramfs window"
        );
    }

    /// F-LD-2: user-data publish maps are NX -- tar_flags in
    /// mod.rs and the inventory publish map in inventory.rs both
    /// carry NO_EXECUTE.
    #[test]
    fn heal_ld2_user_data_maps_nx() {
        let m = read_anchor(MOD_RS);
        let t = line_idx(&m, "let tar_flags =");
        assert_ne!(t, usize::MAX, "tar_flags missing");
        assert!(
            m.lines().nth(t + 1).is_some_and(
                |l| l.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE")
            ),
            "tar_flags lacks NO_EXECUTE"
        );
        // Telemetry arm convention (reference shape it matched).
        assert!(
            m.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE")
                && m.matches("NO_EXECUTE").count() >= 2,
            "telemetry/tar NX convention missing"
        );
        let inv = read_anchor(INVENTORY_RS);
        assert!(
            inv.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"),
            "inventory publish map lacks NO_EXECUTE"
        );
        // The publish map feeds INVENTORY_MAP_VADDR inside
        // the same map_page call that arms the NX triple.
        let call = line_idx(&inv, ".map_page(");
        assert_ne!(call, usize::MAX, "inventory publish map missing");
        let win: String = inv
            .lines()
            .skip(call)
            .take(10)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            win.contains("INVENTORY_MAP_VADDR"),
            "map not the publish VA"
        );
        assert!(
            win.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"),
            "publish map lacks NX triple"
        );
    }

    /// F-LD-3: spawn_component's create_user_thread call passes
    /// `STACK_TOP - 8`, matching the roottask arm's ABI fix.
    #[test]
    fn heal_ld3_spawn_rsp_minus8() {
        let c = read_anchor(CONSUMER_RS);
        let call = line_idx(&c, "create_user_thread(");
        assert_ne!(call, usize::MAX, "spawn call missing");
        let win: String = c.lines().skip(call).take(20).collect::<Vec<_>>().join("\n");
        assert!(win.contains("STACK_TOP - 8"), "spawn RSP lacks -8");
        assert!(
            !win.contains("STACK_TOP,"),
            "spawn still hands page-aligned STACK_TOP verbatim"
        );
        // Reference arm on the roottask path.
        let m = read_anchor(MOD_RS);
        assert!(m.contains("stack_top.0 - 8"), "roottask -8 arm vanished");
        // STACK_TOP itself is the page-aligned ceiling.
        assert!(c.contains("const STACK_TOP: u64 = 0x7FFF_FFFF_F000"));
    }

    /// F-LD-4: e_entry must land inside the byte range of a
    /// PT_LOAD that declares PF_X (entry_in_exec_segment armed
    /// per gated segment and consulted post-loop); p_flags == 0
    /// segments are skipped before flags are minted.
    #[test]
    fn heal_ld4_exec_entry_gate_and_flags0() {
        let e = read_anchor(ELF_RS);
        let decl = line_idx(&e, "let mut entry_in_exec_segment = false;");
        let skip = line_idx(&e, "if phdr.p_flags == 0");
        let mint = line_idx(&e, "segment_page_flags(phdr.p_flags)");
        let arm = line_idx(&e, "if (phdr.p_flags & PF_X) != 0");
        let consult = line_idx(&e, "if !entry_in_exec_segment");
        for (n, i) in [
            ("decl", decl),
            ("flags0 skip", skip),
            ("flags mint", mint),
            ("arm", arm),
            ("consult", consult),
        ] {
            assert_ne!(i, usize::MAX, "F-LD-4 {n} missing");
        }
        // Ordering: decl before the loop; the flags-0 skip
        // precedes the flag mint for the same segment; the arm
        // sits inside the loop; the consult fires post-loop.
        assert!(decl < skip && skip < mint && mint < arm && arm < consult);
        // The arm is a byte-range check gated to PF_X.
        let arm_win: String = e.lines().skip(arm).take(6).collect::<Vec<_>>().join("\n");
        for needle in [
            "header.e_entry >= phdr.p_vaddr",
            "header.e_entry < end_vaddr",
            "entry_in_exec_segment = true",
        ] {
            assert!(arm_win.contains(needle), "arm missing {needle}");
        }
        // The consult refuses honestly.
        let consult_win: String = e
            .lines()
            .skip(consult)
            .take(4)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            consult_win.contains("return None"),
            "unarmed entry not refused"
        );
    }

    /// F-LD-5: the three load_elf `.expect` panic sites are
    /// honest `return None` refusals keeping the serial message;
    /// safe alloc-then-map failures free the frame; the file
    /// carries zero `.expect(`.
    #[test]
    fn heal_ld5_honest_error_returns() {
        let e = read_anchor(ELF_RS);
        assert!(
            !e.contains(".expect("),
            "an .expect panic site survives in elf.rs"
        );
        for kept in [
            "serial_println!(\"[ELF] Failed to remap ELF segment page\");",
            "\"[ELF] Failed to allocate physical frame for ELF segment\"",
            "\"[ELF] Failed to map ELF segment page\"",
        ] {
            assert!(e.contains(kept), "honest refusal missing {kept}");
        }
        // Re-aim (w25-elf-map-retention): keep the honest refusal and
        // safe refund assertion, with the shared lifetime classifier.
        // A failed map can have published a leaf before rollback.
        let map_fail = e.find("if let Err(map_err) = vspace.map_page(vaddr, frame, seg_flags)")
            .expect("classified map-fail arm");
        let end = map_fail + e[map_fail..].find("loaded_pages[loaded_pages_count]")
            .expect("success record boundary");
        let win = &e[map_fail..end];
        assert!(
            win.contains("free(frame, 0)") && win.contains("return None"),
            "map-fail arm lost the safe refund or honest refusal"
        );
        assert!(win.find("map_page_error_allows_frame_reclaim(map_err)").unwrap()
            < win.find("free(frame, 0)").unwrap());
        // The surviving .unwrap() is a local invariant
        // (loaded_pages[idx] is Some by construction of
        // existing_idx), not a panic-on-untrusted-input leg.
        assert!(e.contains("loaded_pages[idx].as_mut().unwrap()"));
    }

    /// Union honesty of merge `1e6bee0e8`: every file it touched
    /// vs parent1 is byte-identical to the lane tip or a pure
    /// line-set union of the two parents; kernel/src drift is
    /// confined to the declared four files.
    #[test]
    fn merge_union_byte_honest() {
        let changed = git(&["diff", "--name-only", FIX_MERGE_P1, FIX_MERGE]);
        let mut unions = BTreeSet::new();
        let mut carried = 0usize;
        for f in changed.lines() {
            let m = git_show(FIX_MERGE, f).expect("merge blob missing");
            let p1 = git_show(FIX_MERGE_P1, f);
            let p2 = git_show(FIX_LANE_TIP, f);
            if p2.as_ref() == Some(&m) {
                carried += 1;
                continue; // lane content carried byte-honest
            }
            if p1.as_ref() == Some(&m) {
                continue; // parent1 content carried
            }
            let ms: BTreeSet<&str> = m.lines().collect();
            let mut have: BTreeSet<&str> = BTreeSet::new();
            if let Some(t) = &p1 {
                have.extend(t.lines());
            }
            if let Some(t) = &p2 {
                have.extend(t.lines());
            }
            let foreign: Vec<&str> = ms.iter().copied().filter(|l| !have.contains(l)).collect();
            assert!(foreign.is_empty(), "foreign lines in {f}: {foreign:?}");
            if let Some(t) = &p1 {
                let ml: BTreeSet<&str> = m.lines().collect();
                for l in t.lines() {
                    assert!(ml.contains(l), "parent1 line lost in {f}");
                }
            }
            unions.insert(f.to_string());
        }
        // The merge message declares exactly three junctions;
        // verify it told the truth about which ones, and that
        // every other touched file was a pure lane carry.
        assert!(carried >= 10, "too few lane carries ({carried})");
        assert_eq!(
            unions,
            [
                ".gitignore".to_string(),
                "TRACK-U-NATIVE-USERLAND.md".to_string(),
                "kernel/tests/r01a-host/src/lib.rs".to_string(),
            ]
            .into_iter()
            .collect::<BTreeSet<String>>()
        );
        // kernel/src drift parent1 -> merge confined to the
        // declared four files.
        let kdrift = git(&[
            "diff",
            "--name-only",
            FIX_MERGE_P1,
            FIX_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut names: Vec<&str> = kdrift.lines().collect();
        names.sort();
        assert_eq!(names, [CONSUMER_RS, ELF_RS, INVENTORY_RS, MOD_RS]);
        // Chronological union order: the fix row rides after the
        // review sibling's row in the merged TRACK-U.
        let t = git_show(FIX_MERGE, TRACKER).expect("tracker at merge");
        let w25 = t.rfind("| w25-loader |").expect("fix row");
        let vdrev = t.rfind("| w25-virtio-dev-rev |").expect("rev row");
        assert!(vdrev < w25, "union order not chronological");
    }

    /// The integrator re-aim `0f28ff9fa` is honest: the audit
    /// pin's defect asserts carry the healed shapes, its 62-file
    /// lexical recount is live-exact, and the merge26 census
    /// anchors are live-true.
    #[test]
    fn reaim_fidelity_honest() {
        let ap = read_anchor(AUDIT_PIN);
        for needle in [
            "Re-aim (fix-w25-loader merged @1e6bee0e8, integrator)",
            "entry_in_exec_segment",
            "STACK_TOP - 8",
            "NO_EXECUTE",
            "unmap_page",
            "checked_add",
        ] {
            assert!(
                ap.contains(needle),
                "audit pin missing healed needle {needle}"
            );
        }
        // Own recount over the same 62-file census (not the
        // audit pin's SCOPE const -- re-derived).
        let mut lines_total = 0u64;
        let mut text = String::new();
        for f in SCOPE {
            let t = read_anchor(f);
            lines_total +=
                t.matches('\n').count() as u64 + u64::from(!t.as_bytes().ends_with(b"\n"));
            text.push_str(&t);
            text.push('\n');
        }
        assert_eq!(lines_total, 19_080, "62-file scope line census");
        for (needle, want) in [
            (".expect(", 31usize),
            ("checked_add", 39),
            ("NO_EXECUTE", 10),
            ("map_page", 11),
            ("let _ =", 12),
            ("saturating_", 52),
            ("as u64", 24),
            ("as usize", 244),
        ] {
            assert_eq!(text.matches(needle).count(), want, "needle {needle}");
        }
        // merge26 census anchors, live-true counting this lane's
        // own admits (+1 TRACK-U row, +1 pub mod decl, +this
        // file's defect sites).
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_168,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_381,
            "pub mod decl census"
        );
        let src = std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(sites, 1_174 + mine, "defect-site census drifted");
        // kernel/src census anchors + the R0_14 total cell.
        assert_eq!(dir_loc("kernel/src"), 167_893, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 20_185, "arch loc");
        assert_eq!(dir_loc("kernel/src/mm"), 6_804, "mm loc");
        let ktext = {
            let mut s = String::new();
            let mut stack = vec![anchor_path("kernel/src")];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir") {
                    let p = e.expect("dirent").path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                        let b = std::fs::read(&p).expect("read");
                        s.push_str(&String::from_utf8_lossy(&b));
                        s.push('\n');
                    }
                }
            }
            s
        };
        assert_eq!(ktext.matches(".expect(").count(), 210, ".expect( census");
        assert_eq!(ktext.matches("unsafe {").count(), 658, "unsafe{{ census");
        let r0 = read_anchor(R0_14);
        for cell in ["167,893", "20,185", "6,804"] {
            assert!(r0.contains(cell), "R0_14 missing total cell {cell}");
        }
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the content
    /// commit, the authored window carries records only, the
    /// TRACK-U END row + lib.rs admits + .gitignore negations
    /// exist, and every authored surface is US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name.starts_with("kernel/logs/rev-w25-fix-loader/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-loader-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_loader;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_fix_loader;"));
        assert!(lib.contains("\"r_rev_w25_fix_loader\""), "MODS admit");
        assert!(lib.contains("\"| w25-loader-rev |\""), "ROWS admit");
        // Sorted MODS seat: "r_rev_w25_fileio_persist" <
        // "r_rev_w25_fix_loader" < "r_rev_w25_fix_vspace_ucv".
        let mine = line_idx(&lib, "\"r_rev_w25_fix_loader\"");
        let prev = line_idx(&lib, "\"r_rev_w25_fileio_persist\"");
        let next = line_idx(&lib, "\"r_rev_w25_fix_vspace_ucv\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-loader-harden |" <
        // "| w25-loader-rev |" < "| w25-madvise |".
        let my_row = line_idx(&lib, "\"| w25-loader-rev |\"");
        let prev_row = line_idx(&lib, "\"| w25-loader-harden |\"");
        let next_row = line_idx(&lib, "\"| w25-madvise |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        // .gitignore negations for the evidence dir + sidecar.
        let gi = read_anchor(".gitignore");
        assert!(gi.contains("!kernel/logs/rev-w25-fix-loader/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-fix-loader/**/*.txt"));
        assert!(gi.contains("!kernel/logs/solo-integration/rev-w25-fix-loader.cmd.txt"));
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_w25_fix_loader") || l.contains("rev-w25-fix-loader"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the
    // corrected state of one F-LDR finding; green only after a
    // corr lane heals the records. -----

    /// F-LDR-1 (n): R0_14's `loader/` and `component/` LoC
    /// cells were not re-aimed under this chain -- they read
    /// 931/18,050 while live recounts are 1,027/18,053 (the +99
    /// the total row's own re-aim comment claims, applied only
    /// to the total). Corrected state: both cells re-derived.
    #[test]
    fn defect_n_ldrrev1_r014_cluster_cells_stale() {
        let r0 = read_anchor(R0_14);
        let cell_loc = |dir: &str| -> u64 {
            let row = r0
                .lines()
                .find(|l| l.starts_with(&format!("| `{dir}/`")))
                .unwrap_or_else(|| panic!("R0_14 cluster row missing for {dir}"));
            row.split('|')
                .nth(3)
                .unwrap_or_else(|| panic!("loc cell missing for {dir}"))
                .trim()
                .replace(',', "")
                .parse::<u64>()
                .expect("loc cell not numeric")
        };
        assert_eq!(
            cell_loc("loader"),
            dir_loc("kernel/src/loader"),
            "loader/ cell stale vs live recount"
        );
        assert_eq!(
            cell_loc("component"),
            dir_loc("kernel/src/component"),
            "component/ cell stale vs live recount"
        );
    }

    /// F-LDR-2 (n): AUDIT_FINDINGS F-LD-4/F-LD-5 site cells name
    /// `component/elf.rs` -- a path that never existed in any
    /// revision (the real file is `kernel/src/loader/elf.rs`).
    /// Corrected state: the cells name the real path.
    #[test]
    fn defect_n_ldrrev2_ledger_elf_path() {
        let f = read_anchor(FINDINGS);
        for id in ["| F-LD-4 |", "| F-LD-5 |"] {
            let row = f
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                !row.contains("component/elf.rs"),
                "{id} still names the never-existent path"
            );
            assert!(
                row.contains("loader/elf.rs"),
                "{id} does not name the real loader/elf.rs"
            );
        }
    }
}
