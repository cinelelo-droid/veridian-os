//! r_audit_space_doors -- lane w25-audit-space-doors
//! (lane/w25-audit-space-doors): the record-only deep static audit of
//! the door-facing interior of kernel/src/cap/space.rs pinned at the
//! branch's own base `d298fd2956fd2bb12763ed02c943ca9441116636` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: the create_*/derive_*/grant_*/mint/copy/move door-arm
//!     interiors (vm_create, dma_domain_*, vcpu_create, vm_derive_gmem,
//!     sharedframe_*, ioport_*, irq_*, provisioning arms), the cap
//!     lookup/decode/guard predicate chain feeding them
//!     (lookup_slot_cap_coords, resolve_dest_cnode, cap_edge_valid*,
//!     cap_names_live_object, cspace_reaches_cnode + nested-DFS
//!     cousins, caller_has_tcb_write_cap_for_vspace), the registry
//!     object alloc/commit windows, dma_ref_count pairing, and the
//!     error-unwind paths between preflight and commit -- 1 file,
//!     17,913 lines deep-walked; syscall/mod.rs door wrappers,
//!     dma_domain.rs + virtio/handoff.rs bound constants consulted.
//!   * Verdicts: 0c / 0M / 3m / 3n -- F-SD-1 (m) pre-insert refusal
//!     arms inside vcpu_create + sharedframe_derive leak the stamped
//!     CDT node (RegistryFull/provision/alloc Err arms between derive
//!     and insert; adjacent unhealed cousins of the five named
//!     F-CLR-REV-1 insert sites); F-SD-2 (m) sharedframe_map's
//!     claim-commit refuse arms drain SLPT/FL hardware twins with
//!     `let _ =` discards -- a failed drain leaves a live translation
//!     beside an absent ledger row (the F-DMA-4 class on a different
//!     door); F-SD-3 (m) sharedframe_dma_widen +
//!     narrow_shared_dma_claim drains+replants discard/absorb errors
//!     while `replanted` counts the ledger hit -- silent
//!     ledger/hardware divergence reported as Ok (over-grant on the
//!     narrow arm); n-class F-SD-4..6 (device_claim's anchor re-read
//!     ok_or arm skips the anchor rollback; create_root_cspace's
//!     mid-door `?` orphans earlier untyped/PMM allocations; irq/msi
//!     unwind legs discard RTE-revert + route-release results).
//!   * Findings F-SD-1..6 in `docs/tracku/AUDIT_SPACE_DOORS.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-space-doors`;
//!     `| audit-space-doors |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-space-doors.cmd.txt`
//!     rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_SPACE_DOORS.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_space_doors.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const BASE: &str = "d298fd2956fd2bb12763ed02c943ca9441116636";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "1f0c95a3a93f1690a46d1ac6262a060e47bb54ea";

    /// The deep-walk census set (1 file) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &["kernel/src/cap/space.rs"];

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
            "w25-audit-space-doors",
            "d298fd295",
            "0c / 0M / 3m / 3n",
            "F-SD-1",
            "F-SD-6",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "17,913",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_SPACE_DOORS.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all six rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-space-doors"),
            "AUDIT_FINDINGS missing ### w25-audit-space-doors"
        );
        let sec = f.find("### w25-audit-space-doors").expect("section");
        let tail = &f[sec..];
        for n in 1..=6 {
            let row = format!("| F-SD-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            let want = "| MERGED |"; /* Re-aim (merge-corr-w25-space-doors): integrator flip landed */
            assert!(line.ends_with(want), "F-SD-{n} row not {want}: {line}"); /* Re-aim (merge-corr-w25-space-doors): integrator flip landed */
        }
    }

    /// Lexical recount over the 1-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 1, "scope file count drifted");
        /* Re-aim (merge-audit-space-doors): 17,913->17,979 (+66 lines landed
        by the corr-w25-fix-cap-lifecycle-rev / corr-w25-lsr-doccell heals
        after this lane's base). */
        assert_eq!(total, 19_343 /* Re-aim (orch4-smprace): 19_335 -> 19_343 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 19_323 -> 19_335 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 19_296 -> 19_323 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 19_244 -> 19_296 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 19_225 -> 19_244 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 19_122 -> 19_225 */ /* Re-aim (lane8): 18_717 -> 19_122 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 18_698 -> 18_717 (+19) */ "scope line census drifted"); /* Re-aim (merge-corr-w25-space-doors): 17_979 -> 18_698 (+719 space.rs heals) */
    }

    /// F-SD-1 (m): `vcpu_create` and `sharedframe_derive` run
    /// `derive_cdt_node` BEFORE their remaining fallible arms --
    /// `RegistryFull`/`provision_vcpu_state`/`alloc_*` `Err` returns
    /// between the derive and `insert_cap_slot` leave the stamped
    /// CDT node minted and unreferenced (the F-CLR-REV-1 mechanism on
    /// adjacent arms; the five named insert sites are healing
    /// elsewhere). Healed shape: the derive runs after the last
    /// fallible pre-insert arm, or a `revoke` sits in the window.
    #[test]
    fn defect_sd1_pre_insert_arms_leak_stamped_edge() {
        let s = read_anchor(SPACE);
        for (door, guard) in [
            ("pub(crate) fn vcpu_create", "provision_vcpu_state"),
            ("pub(crate) fn sharedframe_derive", "alloc_sharedframe"),
        ] {
            let f = s.find(door).expect("door drifted");
            let w = &s[f..s.len().min(f + 5_000)];
            let derive = w.find("Self::derive_cdt_node").expect("derive drifted");
            let insert = w[derive..].find("insert_cap_slot").expect("insert drifted") + derive;
            let window = &w[derive..insert];
            assert!(
                window.contains("revoke") || w.find(guard).map(|g| g < derive).unwrap_or(false),
                "F-SD-1 healed: {door}'s post-derive Err arms no longer leak the stamped edge"
            );
        }
    }

    /// F-SD-2 (m): `sharedframe_map`'s claim-commit refuse arms drain
    /// the SLPT/FL twins with `let _ =` discards -- a failed drain
    /// leaves a live DMA translation keyed to a tuple the ledger
    /// never recorded (the F-DMA-4 zombie class on the map door).
    /// Healed shape: drain results propagate (or a pending marker
    /// keeps the row retryable), like drop_shared_dma_record.
    #[test]
    fn defect_sd2_map_refuse_drains_discard() {
        let s = read_anchor(SPACE);
        let f = s
            .find("pub(crate) fn sharedframe_map")
            .expect("map drifted");
        let e = s
            .find("pub(crate) fn sharedframe_unmap")
            .expect("unmap drifted");
        let w = &s[f..e.min(s.len())];
        assert!(
            !w.contains("let _ = crate::iommu::unmap_domain_iova")
                && !w.contains("let _ = crate::iommu::unmap_domain_fl"),
            "F-SD-2 healed: sharedframe_map's refuse arms propagate drain errors"
        );
    }

    /// F-SD-3 (m): `sharedframe_dma_widen` and `narrow_shared_dma_claim`
    /// restamp the ledger first, then drain+replant each live
    /// install's hardware twin -- `let _ =` on the unmaps and
    /// `Err(_) => break` on the replants absorb every failure while
    /// `replanted += 1` counts the ledger hit, not the hardware
    /// result. Healed shape: drains and replants propagate.
    #[test]
    fn defect_sd3_widen_narrow_drains_absorb() {
        let s = read_anchor(SPACE);
        for door in [
            "pub(crate) fn sharedframe_dma_widen",
            "fn narrow_shared_dma_claim",
        ] {
            let f = s.find(door).expect("door drifted");
            let w = &s[f..s.len().min(f + 16_000)];
            assert!(
                !w.contains("let _ = crate::iommu::unmap_domain_iova")
                    && !w.contains("let _ = crate::iommu::unmap_domain_fl")
                    && !w.contains("Err(_) => break"),
                "F-SD-3 healed: drain/replant failures propagate in {door}"
            );
        }
    }

    /// F-SD-4 (n): `device_claim`'s post-install anchor re-read
    /// `.ok_or` arm returns `Err` with the installed anchor cap still
    /// in the caller's root slot -- asymmetric with every other
    /// post-anchor arm, which unwinds the anchor subtree. Healed
    /// shape: the arm revokes the anchor (or cannot fail).
    #[test]
    fn defect_sd4_anchor_get_arm_skips_rollback() {
        let s = read_anchor(SPACE);
        let f = s
            .find("claim anchor slot lost after install")
            .expect("anchor arm drifted");
        let w = &s[f..s.len().min(f + 500)];
        assert!(
            w.contains("revoke_cap_in_slot"),
            "F-SD-4 healed: the anchor re-read arm unwinds the anchor subtree"
        );
    }

    /// F-SD-5 (n): `create_root_cspace` installs its sequence of
    /// bootstrap caps with `insert_cap_slot(..)?` -- a mid-door `?`
    /// leaves earlier allocated untyped/PMM objects named by no cap
    /// and freed by nothing. Healed shape: a rollback arm frees the
    /// earlier allocations (or installs happen in one terminal pass).
    #[test]
    fn defect_sd5_root_cspace_orphans_earlier_allocs() {
        let s = read_anchor(SPACE);
        let f = s
            .find("fn create_root_cspace")
            .expect("root cspace drifted");
        let w = &s[f..s.len().min(f + 9_000)];
        assert!(
            w.contains("revoke_cap_in_slot") || w.contains("rollback"),
            "F-SD-5 healed: mid-door failures free earlier allocations"
        );
    }

    /// F-SD-6 (n): post-commit unwind legs discard hardware-revert
    /// results -- `unwind_irq_control_binding`'s RTE revert, the
    /// `interrupt_msi_bind` unwind arms' `release_msi_route`, and
    /// `dma_domain_attach_device`'s `detach_and_deprogram_device`
    /// backstops: a failed revert leaves armed hardware residue
    /// beside a removed/absent ledger record. Healed shape: the
    /// results propagate or are logged.
    #[test]
    fn defect_sd6_unwind_legs_discard_reverts() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("let _ = crate::arch::x86_64::ioapic::configure_irq_shaped"),
            "F-SD-6 healed: the RTE revert result is propagated or logged"
        );
        assert!(
            !s.contains("let _ = crate::iommu::release_msi_route"),
            "F-SD-6 healed: route release propagates or logs"
        );
        assert!(
            !s.contains("let _ = crate::iommu::detach_and_deprogram_device"),
            "F-SD-6 healed: attach unwind deprogram propagates or logs"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let s = read_anchor(SPACE);
        assert!(s.contains("Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)"));
        assert!(s.contains("return Err(VmmError::RegistryFull(\"vcpu table\"));"));
        assert!(s.contains("vm::provision_vcpu_state(vm)?"));
        assert!(s.contains("self.alloc_sharedframe(SharedFrameObject::new("));
        assert!(s.contains("match crate::iommu::unmap_domain_iova(")); /* Re-aim (merge-corr-w25-space-doors): F-SD-2 healed -- drains classify results */
        assert!(s.contains("match crate::iommu::unmap_domain_fl(")); /* Re-aim (merge-corr-w25-space-doors): F-SD-2 healed -- drains classify results */
        assert!(s.contains("Err(_) => break,"));
        assert!(s.contains("replanted += 1;"));
        assert!(s.contains("\"claim anchor slot lost after install\""));
        assert!(s.contains("fn create_root_cspace"));
        assert!(s.contains("if !crate::iommu::release_msi_route(&route) {")); /* Re-aim (merge-corr-w25-space-doors): F-SD-6 healed -- release miss recorded */
        assert!(s.contains("if let Err(err) = crate::arch::x86_64::ioapic::configure_irq_shaped(")); /* Re-aim (merge-corr-w25-space-doors): F-SD-6 healed -- revert result recorded */
        // Re-aim (merge-corr-w25-space-doors): F-SD-6 healed -- detach result recorded
        assert!(s.contains("crate::iommu::detach_and_deprogram_device(iommu_did, bdf)")); /* Re-aim (merge-corr-w25-space-doors): detach needle re-pointed at healed literal */
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let s = read_anchor(SPACE);
        for n in [
            "\"registry capability names no live object at the stamped generation\"",
            "cap_edge_valid",
            "cap_names_live_object",
            "Self::ensure_root_cdt_node(&mut cap)?;",
            "if minted_edge {",
            "fn insert_derived_cap(",
            "frames[(handle.id - 1) as usize].object = None;",
            "fn drop_shared_dma_record",
            "map_iommu_error",
            "MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES",
            "mark_orphan_work",
            "fn unwind_irq_control_binding",
            "fn unwind_msi_route",
            "fn unwind_issuance",
            "detach_and_deprogram_device(",
            "unprogram_irte_for_attach",
            "MAX_CSPACE_WALK_DEPTH",
            "fn slot_matches_handle",
            "dma_domain_map_retain_unwind",
            "device_set.len() > MAX_DMA_PROGRAMMED_DEVICES",
        ] {
            assert!(s.contains(n), "honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        /* Re-aim (merge-audit-space-doors): rows 1,218->1,224 (+5 rev/corr
        merges +1 this lane), decls 1,432->1,438, sites base 1,420->1,442,
        kernel/src 173,581->173,804 -- live recount at integration tip. */
        /* Re-aim (merge-corr-w25-ipc-pairing): rows->1,225, decls->1,439,
        kernel/src->173,897 (+93 ipc-pairing heals). */
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_248 -> 1_307 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_236 -> 1_248 (+12 newer rows) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */
            /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_462 -> 1_530 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_450 -> 1_462 (+12 newer decls) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */
            /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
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
        assert_eq!(mine, 8, "6 defect pins + 2 self-referential needles");
        assert_eq!(
            sites,
            1_561 + mine /* Re-aim (merge-corr-w25-ld2-bootinfo): base 1_489 -> 1_561 (+72) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_484 -> 1_489 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_479 -> 1_484 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_471 -> 1_479 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_465 -> 1_471 (+6 r_rev_corr_ipc_pairing pin occurrences) */, /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_460 -> 1_465 (+5 r_rev_corr_cap_lifecycle_rev pin occurrences) */
            /* Re-aim (merge-corr-w25-space-doors): base 1_458 -> 1_460 (+2 r_corr_w25_space_doors pin occurrences) */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_454 -> 1_458 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_450 -> 1_454 */ /* Re-aim (merge-audit-vm-runloop): base 1_442 -> 1_450 */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_805 (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src total loc"); /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */
        /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */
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
                    || line.starts_with("kernel/logs/audit-space-doors/")
                    || line == "kernel/logs/solo-integration/audit-space-doors.cmd.txt",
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
            track.contains("| audit-space-doors |"),
            "TRACK-U missing | audit-space-doors | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_space_doors\""),
            "lib.rs MODS missing r_audit_space_doors"
        );
        assert!(
            lib.contains("| audit-space-doors |"),
            "lib.rs ROWS missing | audit-space-doors |"
        );
        assert!(
            lib.contains("pub mod r_audit_space_doors;"),
            "lib.rs missing END decl pub mod r_audit_space_doors;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-space-doors |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_space_doors;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-space-doors/**/*.log",
            "!kernel/logs/audit-space-doors/**/*.txt",
            "!kernel/logs/solo-integration/audit-space-doors.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-space-doors");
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
            "kernel/logs/audit-space-doors/sites.txt",
            "kernel/logs/audit-space-doors/census.txt",
            "kernel/logs/audit-space-doors/suite.log",
            "kernel/logs/solo-integration/audit-space-doors.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
