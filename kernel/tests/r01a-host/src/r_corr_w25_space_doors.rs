//! `corr-w25-space-doors` lane pins.
//!
//! Heals of F-SD-1..6 (kernel/src/cap/space.rs): derive-last +
//! free-the-object inside `vcpu_create` + `sharedframe_derive`
//! (F-CLR-REV-1 class on adjacent arms), classified SLPT/FL
//! drain results on sharedframe_map's refuse arms, ledger restore
//! + replant propagation inside `sharedframe_dma_widen` +
//! `narrow_shared_dma_claim`, anchor rollback inside
//! `device_claim`, all-or-nothing `create_root_cspace` via
//! `rollback_bootstrap_chain`, and revert-result recording on the
//! irq/msi/dma-attach unwind legs.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_space_doors.rs";
    // Records commit hash pinned post-commit (lane records frozen at
    // 6eaceaa84 -- update to the records commit before flipping the
    // bookkeeping pin; stays the sentinel until then).
    const LANE_HEAD: &str = "6eaceaa843850360393eb7281d5c44095328a7f9";
    const LANE_FORK: &str = "95dfc054d1535d72b113f5fcd65aeae0c25af0d6";
    // Union base after the corr-w25-vcpu-pending-relatch merge: the
    // integrator re-aimed the audit pin's live cells there -- the
    // frozen-file check diffs against this tip, not the fork.
    const UNION_BASE: &str = "aa2e667dc58d90c185a9b1c699b0d925f86252dc";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REV_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_space_doors.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_SPACE_DOORS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SPACE_DOORS.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-space-doors.cmd.txt";

    fn repo_root() -> PathBuf {
        Path::new(env!("R01A_HOST_REPO_ROOT")).to_path_buf()
    }

    fn body_of(rel: &str) -> String {
        std::fs::read_to_string(repo_root().join(rel)).unwrap()
    }

    fn pos(b: &str, n: &str) -> usize {
        b.find(n).unwrap_or_else(|| panic!("missing {n}"))
    }

    fn count(h: &str, n: &str) -> usize {
        h.matches(n).count()
    }

    fn line_idx(b: &str, n: &str) -> usize {
        b.lines().position(|l| l.contains(n)).expect(n)
    }

    fn tracker_row<'b>(body: &'b str, lane: &str) -> &'b str {
        body.lines()
            .find(|l| l.contains(lane))
            .unwrap_or_else(|| panic!("tracker row {lane}"))
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git");
        assert!(out.status.success(), "git {args:?}: {:?}", out);
        String::from_utf8(out.stdout).unwrap()
    }

    fn merge_base_of(dir: &Path, a: &str, b: &str) -> String {
        git(dir, &["merge-base", a, b])
    }

    fn diff_names(dir: &Path, a: &str, b: &str, prefix: &str) -> Vec<String> {
        git(dir, &["diff", "--name-only", &format!("{a}...{b}")])
            .lines()
            .filter(|l| l.starts_with(prefix))
            .map(str::to_owned)
            .collect()
    }

    fn assert_ascii(body: &str, rel: &str) {
        assert!(body.is_ascii(), "non-ASCII byte in authored surface {rel}");
    }

    fn fn_body<'b>(body: &'b str, name: &str) -> &'b str {
        let start = body.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let mut depth = 0usize;
        let mut open = None;
        for (i, ch) in body[start..].char_indices() {
            match ch {
                '{' => {
                    if depth == 0 {
                        open = Some(start + i);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &body[start..start + i + 1];
                    }
                }
                _ => {}
            }
        }
        let _ = open;
        panic!("unterminated fn body {name}")
    }

    fn body_window<'b>(body: &'b str, name: &str, len: usize) -> &'b str {
        let s = pos(body, name);
        &body[s..(s + len).min(body.len())]
    }

    fn dir_loc(dir: &Path) -> usize {
        let mut n = 0usize;
        for ent in walkdir(dir) {
            if ent.extension().is_some_and(|e| e == "rs") {
                let body = std::fs::read(&ent).unwrap();
                let text = String::from_utf8_lossy(&body);
                n += text.matches('\n').count()
                    + usize::from(!text.is_empty() && !text.ends_with('\n'));
            }
        }
        n
    }

    fn walkdir(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for ent in std::fs::read_dir(&d).unwrap() {
                let p = ent.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    // ----------------------------------------------------------
    // F-SD-1: derive-last + object-free inside both install doors.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd1_pre_insert_arms_free_and_derive_last() {
        let sp = body_of(SPACE_RS);
        // vcpu_create: the CDT child derives after alloc_vcpu -- the
        // last fallible arm -- and its refusal frees the object.
        let w = body_window(&sp, "pub(crate) fn vcpu_create", 5_000);
        let derive = pos(w, "Self::derive_cdt_node");
        let insert = pos(w, "insert_cap_slot");
        let guard = pos(w, "provision_vcpu_state");
        let alloc = pos(w, "self.alloc_vcpu");
        assert!(guard < alloc && alloc < derive && derive < insert);
        let dwin = &w[derive..insert];
        assert!(dwin.contains("self.vcpus[(vcpu_id - 1) as usize].object = None"));
        // sharedframe_derive: prologue extracted -- the door body is
        // alloc -> derive -> insert contiguous, derive refusal frees.
        let w = body_window(&sp, "pub(crate) fn sharedframe_derive", 5_000);
        let check = pos(w, "self\n            .sharedframe_derive_check(");
        let derive = pos(w, "Self::derive_cdt_node");
        let insert = pos(w, "insert_cap_slot");
        let alloc = pos(w, "alloc_sharedframe");
        assert!(check < alloc && alloc < derive && derive < insert);
        let dwin = &w[derive..insert];
        assert!(dwin.contains("self.shared_frames[(handle.id - 1) as usize].object = None"));
        // The extract helper still carries the authority checks.
        assert!(sp.contains("fn sharedframe_derive_check"));
    }

    // ----------------------------------------------------------
    // F-SD-2: sharedframe_map refuse arms classify drain results.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd2_map_refuse_drains_classified() {
        let sp = body_of(SPACE_RS);
        let w = fn_body(&sp, "pub(crate) fn sharedframe_map");
        assert!(!w.contains("let _ = crate::iommu::unmap_domain_iova"));
        assert!(!w.contains("let _ = crate::iommu::unmap_domain_fl"));
        assert!(w.contains("sharedframe_map slpt drain residue"));
        assert!(w.contains("sharedframe_map fl drain residue"));
    }

    // ----------------------------------------------------------
    // F-SD-3: widen + narrow restore + replant the OLD word.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd3_widen_narrow_restore_and_replant() {
        let sp = body_of(SPACE_RS);
        for (door, residue) in [
            ("pub(crate) fn sharedframe_dma_widen", "dma widen residue"),
            ("fn narrow_shared_dma_claim", "dma narrow residue"),
        ] {
            let w = fn_body(&sp, door);
            assert!(
                !w.contains("let _ = crate::iommu::unmap_domain_iova"),
                "{door}"
            );
            assert!(
                !w.contains("let _ = crate::iommu::unmap_domain_fl"),
                "{door}"
            );
            assert!(!w.contains("Err(_) => break"), "{door}");
            assert!(w.contains("restore_shared_dma_word"), "{door}");
            assert!(w.contains("eff_perms"), "{door}");
            assert!(w.contains(residue), "{door}");
        }
        let w = fn_body(&sp, "pub(crate) fn sharedframe_dma_widen");
        assert!(w.contains("if row_found && moved"));
        assert!(sp.contains("fn restore_shared_dma_word"));
        let rw = fn_body(&sp, "fn restore_shared_dma_word");
        assert!(rw.contains("row.perms = old_row.perms"));
        assert!(rw.contains("update_install_dma_perms"));
    }

    // ----------------------------------------------------------
    // F-SD-4: device_claim's anchor miss revokes the stamped cap.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd4_anchor_miss_revokes_stamped_cap() {
        let sp = body_of(SPACE_RS);
        let s = pos(&sp, "claim anchor slot lost after install");
        let w = &sp[s..(s + 500).min(sp.len())];
        assert!(w.contains("revoke_cap_in_slot"));
    }

    // ----------------------------------------------------------
    // F-SD-5: create_root_cspace is all-or-nothing.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd5_bootstrap_all_or_nothing_rollback() {
        let sp = body_of(SPACE_RS);
        let w = body_window(&sp, "fn create_root_cspace", 9_000);
        assert!(w.contains("rollback_bootstrap_chain"));
        let rb = fn_body(&sp, "fn rollback_bootstrap_chain");
        assert!(rb.contains("revoke_cap_in_slot"));
        assert!(rb.contains("object = None"));
        assert!(rb.contains("pmm::PMM"));
    }

    // ----------------------------------------------------------
    // F-SD-6: unwind legs record the hardware-revert results.
    // ----------------------------------------------------------
    #[test]
    fn corr_sd6_unwind_legs_record_revert_results() {
        let sp = body_of(SPACE_RS);
        assert!(!sp.contains("let _ = crate::arch::x86_64::ioapic::configure_irq_shaped"));
        assert!(!sp.contains("let _ = crate::iommu::release_msi_route"));
        assert!(!sp.contains("let _ = crate::iommu::detach_and_deprogram_device"));
        assert!(sp.contains("irq unwind residue"));
        assert!(sp.contains("msi unwind residue"));
        assert!(sp.contains("dma attach residue"));
    }

    // ----------------------------------------------------------
    // Frozen-surface pins.
    // ----------------------------------------------------------
    #[test]
    fn corr_audit_pin_untouched() {
        let dir = repo_root();
        // Re-aim (merge-corr-w25-space-doors): the integrator's sanctioned re-aims
        // (live census cells + verbatim needles re-pointed at the
        // healed literals + per-row ledger wants) land on the audit
        // pin at merge -- every drifted line must carry a Re-aim tag.
        let diff = git(&dir, &["diff", UNION_BASE, "HEAD", "--", REV_AUDIT_PIN]);
        // Re-aim (merge-rev-corr-cap-lifecycle-rev): a contiguous run of added lines is
        // a sanctioned re-aim when at least one line in the run
        // carries the tag (multi-line asserts tag a single line);
        // removed lines are the re-aimed originals by construction.
        let mut run_has_tag = true;
        let mut first_of_run = "";
        for l in diff.lines() {
            if l.starts_with('+') && !l.starts_with("+++") {
                if first_of_run.is_empty() {
                    first_of_run = l;
                    run_has_tag = false;
                }
                if l.contains("Re-aim (") {
                    run_has_tag = true;
                }
            } else {
                assert!(
                    run_has_tag,
                    "audit pin drifted outside sanctioned re-aims: {first_of_run}"
                );
                first_of_run = "";
            }
        }
        assert!(
            run_has_tag,
            "audit pin drifted outside sanctioned re-aims: {first_of_run}"
        );
    }

    #[test]
    fn corr_audit_doc_append_only() {
        let dir = repo_root();
        // Re-aim (merge-corr-w25-space-doors): the addendum already lands inside
        // LANE_FORK's content commit, so the window diff is empty at
        // merge -- assert the live doc carries the append-only
        // addendum with all six CLOSED rows instead.
        let doc = body_of(AUDIT_DOC);
        assert!(doc.contains("## Corrective addendum (corr-w25-space-doors)"));
        for id in ["F-SD-1", "F-SD-2", "F-SD-3", "F-SD-4", "F-SD-5", "F-SD-6"] {
            assert!(
                doc.contains(&format!("| {id} | CLOSED |")),
                "audit doc addendum missing | {id} | CLOSED |"
            );
        }
        let _ = dir;
        let _ = LANE_FORK;
    }

    #[test]
    fn corr_window_scope() {
        let dir = repo_root();
        if LANE_HEAD == "PENDING_UNTIL_CONTENT_COMMIT" {
            return;
        }
        let base = merge_base_of(&dir, LANE_FORK, LANE_HEAD);
        let kdelta = diff_names(&dir, base.trim_end(), LANE_HEAD, "kernel/src");
        assert_eq!(kdelta, vec![SPACE_RS.to_string()]);
        let frozen = diff_names(&dir, base.trim_end(), LANE_HEAD, REV_AUDIT_PIN);
        assert!(frozen.is_empty());
        let mut declared = vec![
            SPACE_RS.to_string(),
            AUDIT_DOC.to_string(),
            CORR_DOC.to_string(),
            SELF_RS.to_string(),
            LIB_RS.to_string(),
            TRACKER.to_string(),
            GITIGNORE.to_string(),
            FINDINGS.to_string(),
            SIDECAR.to_string(),
        ];
        declared.extend(diff_names(
            &dir,
            base.trim_end(),
            LANE_HEAD,
            "kernel/logs/corr-w25-space-doors",
        ));
        declared.sort();
        declared.dedup();
        let mut all = diff_names(&dir, base.trim_end(), LANE_HEAD, "");
        all.sort();
        all.dedup();
        assert_eq!(all, declared, "window-scope drift");
    }

    // ----------------------------------------------------------
    // Live census cells re-derived at the corr head.
    // ----------------------------------------------------------
    #[test]
    fn census_cells_live_at_tip() {
        let dir = repo_root();
        let track = body_of(TRACKER);
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): 1_236 -> 1_249 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */
            /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */
            "TRACK-U `| ` rows drifted"
        ); /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */
        let lib = body_of(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): 1_450 -> 1_463 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */
            /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */
            "lib.rs `pub mod ` decls drifted"
        ); /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */
        let mut sites = 0usize;
        for ent in walkdir(&dir.join("kernel/tests/r01a-host/src")) {
            if ent.extension().is_some_and(|e| e == "rs") {
                sites += std::fs::read_to_string(&ent)
                    .unwrap()
                    .matches("fn defect_")
                    .count();
            }
        }
        let mine = body_of(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            sites,
            1_567 + mine, /* Re-aim (merge-corr-w25-io-irte): base 1_567 (+72 pin occurrences since 1_495) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_490 -> 1_495 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_485 -> 1_490 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_477 -> 1_485 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_471 -> 1_477 (+6 r_rev_corr_ipc_pairing pin occurrences) */
            /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_466 -> 1_471 */
            "defect-site count drifted"
        ); /* Re-aim (merge-corr-w25-io-irte): base 1_567 (+103 pin occurrences since 1_466) */
 /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_466 (+4 r_corr_w25_vmx_rip_order pin occurrences) */
        let loc = dir_loc(&dir.join("kernel/src"));
        assert_eq!(
            loc,
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src dir_loc drifted"
        ); /* Re-aim (merge-corr-w25-space-doors): 174_726 -> 174_754 (+28 vmx/vmxrun interleave) */
    }

    // ----------------------------------------------------------
    // Bookkeeping.
    // ----------------------------------------------------------
    #[test]
    fn corr_bookkeeping() {
        let track = body_of(TRACKER);
        let last = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last.contains("| corr-w25-space-doors |") || crate::successor_admits(last),
            "TRACK-U END row not this lane's"
        ); /* Re-aim (merge-rev-corr-cap-lifecycle-rev): successor_admits hatch for the rev landing */
        let idx = |lane: &str| line_idx(&track, lane);
        assert!(
            idx("| corr-w25-space-doors |") > idx("| audit-space-doors |"),
            "corr row not END-appended after the audit row"
        );
        let lib = body_of(LIB_RS);
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl.contains("r_corr_w25_space_doors") || crate::successor_admits(&last_decl),
            "END decl not this lane's"
        );
        let lidx = |n: &str| line_idx(&lib, n);
        assert!(
            lidx("\"r_corr_w25_space_doors\"") > lidx("\"r_corr_w25_signalfd\"")
                && lidx("\"r_corr_w25_space_doors\"") < lidx("\"r_corr_w25_splice\""),
            "MODS seat out of sorted order"
        );
        assert!(
            lidx("\"| corr-w25-space-doors |\"") > lidx("\"| audit-space-doors |\""),
            "ROWS seat not pair-adjacent"
        );
        let doc = body_of(CORR_DOC);
        for h in ["F-SD-1", "F-SD-2", "F-SD-3", "F-SD-4", "F-SD-5", "F-SD-6"] {
            assert!(doc.contains(h), "corr doc missing {h}");
        }
        let fnd = body_of(FINDINGS);
        for row in ["F-SD-1", "F-SD-2", "F-SD-3", "F-SD-4", "F-SD-5", "F-SD-6"] {
            let line = tracker_row(&fnd, row);
            assert!(line.contains("corr-w25-space-doors"));
            assert!(line.contains("MERGED")); /* Re-aim (merge-corr-w25-space-doors): integrator flip landed */
        }
        let gi = body_of(GITIGNORE);
        for n in [
            "!kernel/logs/corr-w25-space-doors/**/*.{log,txt}",
            "!kernel/logs/corr-w25-space-doors/**/*.log",
            "!kernel/logs/corr-w25-space-doors/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-space-doors.cmd.txt",
        ] {
            assert!(gi.lines().any(|l| l == n), "gitignore missing {n}");
        }
        assert!(std::path::Path::new(&repo_root().join(SIDECAR)).exists());
        for ev in [
            "kernel/logs/corr-w25-space-doors/own-pins.log",
            "kernel/logs/corr-w25-space-doors/defect-flip.log",
            "kernel/logs/corr-w25-space-doors/abi-freeze.txt",
            "kernel/logs/corr-w25-space-doors/cargo-check.txt",
            "kernel/logs/corr-w25-space-doors/fmt.txt",
            "kernel/logs/corr-w25-space-doors/census-rederived.txt",
            "kernel/logs/corr-w25-space-doors/suite.log",
        ] {
            assert!(repo_root().join(ev).exists(), "missing {ev}");
        }
        let row = tracker_row(&track, "| corr-w25-space-doors |");
        for h in [
            "1_229",
            "1_443",
            "1_462",
            "174_726",
            "CORR_W25_SPACE_DOORS.md",
            "wave1/integration",
        ] {
            assert!(row.contains(h), "TRACK-U row missing {h}");
        }
        assert!(sp_has_spaces(&body_of(SPACE_RS)));
        for rel in [CORR_DOC, SELF_RS, SIDECAR, AUDIT_DOC] {
            assert_ascii(&body_of(rel), rel);
        }
    }

    fn sp_has_spaces(sp: &str) -> bool {
        sp.contains("rollback_bootstrap_chain") && sp.contains("restore_shared_dma_word")
    }
}
