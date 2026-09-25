//! r_iommu_r1_corr — iommu-r1-corr lane pins (corr/iommu-r1): post-fix
//! truth for the REV-IOMMU-1 discharge (docs/reviews/REV-IOMMU-1.md →
//! docs/corr/IOMMU-REV-1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly: the
//! `GateIrteLease` provenance now reaches the dominant unwind arm —
//! `unwind_attached_device` derives `preserve_irte` and passes it through
//! `unprogram_device_context`, whose internal `unprogram_device_irte`
//! leg runs only under `!preserve_irte` (a preserved-for-lease IRTE is
//! never cleared by a leg that bypasses the consult); the corrective's
//! f_1_8 pin binds at the real fn close (`top_fn_body`) and every
//! column-0 free-fn slice in r_iommu_corr.rs does likewise; the
//! corrective-introduced silent arms are typed serial residues (`aw
//! resolve` in the `!recorded` belt; `alloc-block` logs on the buddy-free
//! and record-push arms); plus the re-aimed `r_iommu_rev1`/`r_iommu_corr`
//! pins, the lane artifacts (corrective report, sidecar, `| iommu-r1-corr
//! |` ledger row at END), and the merged recount cells.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const MODRS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_iommu_corr.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_iommu_rev1.rs";
    const R27_7_PINS: &str = "kernel/tests/r01a-host/src/r27_7.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/IOMMU-REV-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/iommu-r1-corr.cmd.txt";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    /// Indent-4 (impl) fn body: signature needle -> next `\n    fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Column-0 free fns close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in. THIS is
    /// the F-IOMMU-REV-1-2 fix's own binding: every free-fn needle in
    /// this file resolves inside its real body.
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..]
            .find("\n}")
            .map(|i| 1 + i)
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── F-IOMMU-REV-1-1: the lease consult reaches the dominant arm ──

    /// FIXED: `unwind_attached_device` derives `preserve_irte` from the
    /// `GateIrteLease` BEFORE the context leg and passes it into
    /// `unprogram_device_context` — whose internal `unprogram_device_irte`
    /// runs only under `!preserve_irte`. The trailing
    /// `unprogram_irte_under_lease` stays the belt for a partial context
    /// teardown (an IEC refusal leaves the sid recorded); on the
    /// `attach_device` Err arm it is the sole teardown. The detach tail
    /// passes `false` — a real detach always drops the IRTE.
    #[test]
    fn f_iommu_rev_1_1_lease_reaches_the_context_leg() {
        let modrs = read_anchor(MODRS);
        let intel_vtd = read_anchor(INTEL_VTD);

        // The unwind derives the flag from the captured lease and the
        // ordering is lease → context → blocked re-point → belt.
        let unwind = top_fn_body(&modrs, "fn unwind_attached_device(");
        let derive = unwind
            .find("let preserve_irte = lease.map_or(false, GateIrteLease::slot_preexisted)")
            .expect("unwind lost the lease-derived preserve_irte");
        let ctx = unwind
            .find("unprogram_device_context(manager, domain, bdf, preserve_irte)")
            .expect("unwind lost the provenance-carrying context leg");
        let repoint = unwind
            .find("set_blocked_domain")
            .expect("unwind lost the re-point leg");
        let belt = unwind
            .find("unprogram_irte_under_lease")
            .expect("unwind lost the trailing lease belt");
        assert!(
            derive < ctx && ctx < repoint && repoint < belt,
            "lease → context → re-point → belt ordering moved"
        );
        assert!(
            !unwind.contains("unprogram_device_irte"),
            "unwind gained a direct IRTE teardown outside the gated leg"
        );
        // Every residue class stays serial-logged.
        assert!(unwind.contains("attach unwind residue: context clear"));
        assert!(unwind.contains("attach unwind residue: blocked re-point"));

        // The context leg owns the drop under the same consult:
        // `preserve_irte` parameter + `if !preserve_irte` gate.
        let unprogram_ctx = top_fn_body(&intel_vtd, "pub fn unprogram_device_context(");
        assert!(
            unprogram_ctx.contains("preserve_irte: bool"),
            "unprogram_device_context lost the provenance param"
        );
        let quarantine = unprogram_ctx
            .find("quarantine_device_context")
            .expect("quarantine leg moved");
        let gate = unprogram_ctx
            .find("if !preserve_irte")
            .expect("the IRTE leg lost the lease gate");
        let irte_leg = unprogram_ctx
            .find("unprogram_device_irte")
            .expect("internal IRTE teardown removed");
        assert!(
            quarantine < gate && gate < irte_leg,
            "quarantine → lease-gate → IRTE ordering moved"
        );
        // Its doc (above the signature slice) names which callers
        // preserve vs clear and why.
        assert!(
            intel_vtd.contains("UNLESS `preserve_irte`"),
            "context doc no longer names the preserve arm"
        );

        // The detach tail keeps the unconditional drop (`false`).
        let detach = fn_body(&modrs, "fn detach_and_deprogram(");
        assert!(
            detach.contains("unprogram_device_context(&mut *self, domain, bdf, false)"),
            "detach lost the unconditional IRTE drop"
        );

        // The attach doc claim is honest on every arm now — it names
        // the mechanism (`preserve_irte` through the context leg), not
        // a bare "preserved byte-identical" that fails on the dominant arm.
        let attach = top_fn_body(&modrs, "pub fn attach_and_program_device(");
        assert!(
            attach.contains("preserve_irte") && attach.contains("byte-identical"),
            "attach doc dropped the preserved-under-lease claim or the mechanism"
        );
        // The attach-device Err arm's sole teardown stays the lease consult.
        assert!(attach.contains("unprogram_irte_under_lease"));
        // The lease consult helper keeps its gated shape.
        let under_lease = top_fn_body(&modrs, "fn unprogram_irte_under_lease(");
        assert!(under_lease.contains("slot_preexisted"));
        assert!(under_lease.contains("unprogram_device_irte"));
        assert!(under_lease.contains("attach unwind residue: IRTE teardown"));
        // The gate's own teardown path is unchanged.
        let for_attach = top_fn_body(&modrs, "pub fn unprogram_irte_for_attach(");
        assert!(for_attach.contains("IRTE preserved"));
        let gate_fn = top_fn_body(&modrs, "pub fn attach_gate_program_irte(");
        assert!(gate_fn.contains("lease.slot_preexisted()"));
    }

    // ── F-IOMMU-REV-1-2: the over-extension class is out ─────────────

    /// FIXED: the corrective's f_1_8 pin binds `unwind_attached_device`
    /// at its real column-0 close (`top_fn_body`), and every column-0
    /// free-fn slice in r_iommu_corr.rs does the same — the file names
    /// no `fn_body(` call on a column-0 signature. Indent-4 impl methods
    /// keep `fn_body`/`nth_fn_body` (their terminator is correct there).
    #[test]
    fn f_iommu_rev_1_2_corr_pins_bound_at_real_close() {
        let corr = read_anchor(CORR_PINS);
        // The filed site is converted.
        assert!(
            corr.contains("top_fn_body(&modrs, \"fn unwind_attached_device(\")"),
            "f_1_8 still slices via fn_body"
        );
        // `= fn_body(` is the honest absence needle — bare `fn_body(`
        // substring-matches inside `top_fn_body(`.
        assert!(
            !corr.contains("= fn_body(&modrs, \"fn unwind_attached_device(\")"),
            "the vacuous f_1_8 slice survived"
        );
        // Every other column-0 free-fn target in the file also binds at
        // top_fn_body — the sibling census: every `"sig")` call-site
        // close in the file is preceded by a top_fn_body( opener.
        for sig in [
            "pub fn map_domain_range(",
            "pub fn flush_domain(",
            "pub fn unmap_domain_range(",
            "pub fn attach_and_program_device(",
            "fn unwind_attached_device(",
            "fn qi_submit_sync(",
            "fn parse_ivhd_device_entries(",
            "fn ivhd_entry_len(",
            "fn parse_rmrr(",
            "fn parse_drhd(",
            "pub fn quiesce_msi_route(",
            "pub const fn slpt_index(",
            "fn run_roundtrip(",
        ] {
            let close = format!("\"{sig}\")");
            let mut pos = 0usize;
            let mut sites = 0usize;
            while let Some(rel) = corr[pos..].find(&close) {
                let abs = pos + rel;
                let window = &corr[abs.saturating_sub(90)..abs];
                assert!(
                    window.contains("top_fn_body("),
                    "non-top slicer binds column-0 sig {sig}"
                );
                sites += 1;
                pos = abs + close.len();
            }
            assert!(sites > 0, "no pin binds column-0 sig {sig}");
        }
    }

    // ── F-IOMMU-REV-1-3: no silent arm survives ──────────────────────

    /// FIXED: the `!recorded` belt's Intel arm handles the aw-resolution
    /// Err as a typed `map_iova unwind residue: aw resolve` line — the
    /// `if let Ok(aw)` silent skip is gone. `allocate_table_block` carries
    /// no `let _ =`: the buddy-free arm and the record-push arm both log
    /// typed `alloc-block` residues.
    #[test]
    fn f_iommu_rev_1_3_silent_arms_are_typed_residues() {
        let modrs = read_anchor(MODRS);
        let map_iova = {
            // occurrence 1 = the iommu-program arm (0 is the dry-run).
            let first = modrs.find("pub fn map_iova(").expect("map_iova 0");
            let second = modrs[first + 4..]
                .find("pub fn map_iova(")
                .map(|i| first + 4 + i)
                .expect("map_iova 1");
            &modrs[second..]
        };
        let belt = &map_iova[map_iova.find("if !recorded").expect("belt")..];
        assert!(
            belt.contains("match self.domain_intel_aw"),
            "the aw resolve lost its handled match"
        );
        assert!(
            belt.contains("map_iova unwind residue: aw resolve"),
            "the aw-Err arm is unlogged again"
        );
        assert!(
            !belt.contains("if let Ok(aw)"),
            "the silent aw-skip arm survived"
        );
        let block = fn_body(&modrs, "pub(crate) fn allocate_table_block(");
        assert!(
            block.contains("alloc-block unwind residue: buddy free"),
            "the buddy-free arm lost its residue log"
        );
        assert!(
            block.contains("alloc-block residue: record push full"),
            "the record-push arm lost its residue log"
        );
        assert!(
            !block.contains("let _ ="),
            "allocate_table_block regained a swallow"
        );
        // The capacity pre-check still precedes the buddy allocate —
        // the residue arms stay unreachable-but-honest.
        let cap = block.find("capacity()").expect("capacity pre-check");
        let alloc = block.find("pmm.allocate(order)").expect("buddy alloc");
        assert!(cap < alloc, "capacity check no longer precedes allocate");
    }

    // ── re-aim census: prior lanes assert FIXED truth ────────────────

    /// The review lane's own pins were re-aimed at equal-or-greater
    /// strength — the frozen buggy-truth needles are gone, the
    /// post-fix shapes are asserted, and `r27_7`'s detach needle
    /// carries the `false` provenance opt-out.
    #[test]
    fn rev1_and_sibling_pins_re_aimed() {
        let rev1 = read_anchor(REV1_PINS);
        // Stale = the assertion forms that froze buggy truth. The
        // re-aimed file still names `if let Ok(aw)` /
        // `fn unwind_attached_device(` inside `!contains` /
        // `top_fn_body` guards, so bind each stale check to the exact
        // assert-text or assert-message that asserted the old truth.
        for stale in [
            "\"belt aw-skip arm moved — re-aim F-IOMMU-REV-1-3\"",
            "block.contains(\"let _ = PMM.lock().free(phys, order)\")",
            "block.contains(\"let _ = self.table_pages.push(page)\")",
            "corr.contains(\"fn_body(&modrs, \\\"fn unwind_attached_device(\\\")\")",
            "\"f_1_8 pin slicing changed — re-aim F-IOMMU-REV-1-2\"",
            "\"internal IRTE teardown removed — re-aim F-IOMMU-REV-1-1\"",
            "\"146_422\"",
        ] {
            assert!(
                !rev1.contains(stale),
                "stale frozen-truth needle survived in r_iommu_rev1: {stale}"
            );
        }
        for aimed in [
            "preserve_irte",
            "map_iova unwind residue: aw resolve",
            "alloc-block unwind residue: buddy free",
            "alloc-block residue: record push full",
            "unprogram_device_context(&mut *self, domain, bdf, false)",
            "146_500",
            "F-IOMMU-REV-1-1 FIXED",
            "F-IOMMU-REV-1-2 FIXED",
            "F-IOMMU-REV-1-3 FIXED",
        ] {
            assert!(rev1.contains(aimed), "re-aimed needle missing: {aimed}");
        }
        // r_iommu_corr's own f_1_8 asserts the lease-gated shape now.
        let corr = read_anchor(CORR_PINS);
        assert!(corr.contains("GateIrteLease::slot_preexisted"));
        assert!(corr.contains("preserve_irte"));
        // r27_7's detach needle carries the explicit opt-out.
        let r27 = read_anchor(R27_7_PINS);
        assert!(
            r27.contains("unprogram_device_context(&mut *self, domain, bdf, false)"),
            "r27_7 detach needle not re-aimed"
        );
        // lib.rs registers this module LAST (after r_iommu_rev1).
        let lib = read_anchor(LIB_RS);
        let rev1_pos = lib.find("pub mod r_iommu_rev1;").expect("rev1 mod");
        let mine = lib.find("pub mod r_iommu_r1_corr;").expect("my mod");
        assert!(rev1_pos < mine, "r_iommu_r1_corr not after r_iommu_rev1");
        // Successor-whitelist (architect merge): lanes landed after
        // this one append their mods; only whitelisted successors.
        // Re-aim (u21-pipes): r_u21 appended at lib.rs END.
        // Re-aim (u25): unioned merge fallout collapsed — one array
        // carries every landed successor; `pub mod r_u25;` admitted
        // at lib.rs END.
                // Re-aim (u26): the rc lane lands at END — its mod is
        // admitted to the whitelist.
        // Re-aim (a-llm-corr): +1 — the corr lane lands at END.
        const SUCCESSORS: [&str; 70] = [
            "pub mod r_urt_corr;",
            "pub mod r_lo_corr;",
            "pub mod r_u20;",
            "pub mod r_urt_rev1;",
            "pub mod r_urt_r1_corr;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            "pub mod r_plat_audit1;",
            "pub mod r_lo_rev1;",
            "pub mod r_pci_audit1;",
            "pub mod r_pci_rev1;",
            "pub mod r_plat_rev1;",
            "pub mod r_pci_corr;",
            "pub mod r_plat_corr;",
            "pub mod r_pci_rev1_corr;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
        // Re-aim (audit-shell-1): successor admitted at END.
// Re-aim (llm-rev-1): successor admitted at END.
// Re-aim (g18-rev-1): successor admitted at END.
// Re-aim (llm-r1-corr): successor admitted at END.
// Re-aim (u27): successor admitted at END.
// Re-aim (g18-r1-corr): successor admitted at END.
// Re-aim (llm-r1-rev): successor admitted at END.
// Re-aim (u28): successor admitted at END.
// Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;",                // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                "pub mod r_evid1;",
                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                "pub mod r_evid_corr;",
                // Re-aim (audit-fp-1): the audit lane successor admitted at END.
                "pub mod r_fp1;",
                // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
                "pub mod r_fp1_corr;",
                // Re-aim (fp-rev-1): the review lane lands at END.
                "pub mod r_fp_rev1;",
                // Re-aim (shell-rev-1): successor admitted at END.
                "pub mod r_shell_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
    "pub mod r_init_corr1;",
    // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
    "pub mod r_vfs3_rev1;",
    // Re-aim (init-rev-1): the init review mod lands at END.
    "pub mod r_init_rev1;",
    // Re-aim (u31): the eval lane's mod lands at END.
    "pub mod r_u31;",
    // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
    "pub mod r_init_r1_corr;",
    // Re-aim (g22): the script lane mod lands at END.
    "pub mod r_g22;",
    // Re-aim (u30): the case lane lands at END.
    "pub mod r_u30;",
        // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;",
    // Re-aim (g21): member restored — union dropped it.
    "pub mod r_g21;",
    // Re-aim (g22-rev-1): the script review lands at END.
    "pub mod r_g22_rev1;",
    // Re-aim (g22-r1-corr): the script corrective lands at END.
    "pub mod r_g22_r1_corr;",
];
        for m in lib.match_indices("\npub mod ").map(|(i, _)| i + 1).filter(|&i| i > mine) {
            let line_end = lib[m..].find('\n').map(|e| m + e).unwrap_or(lib.len());
            assert!(
                SUCCESSORS.iter().any(|w| lib[m..line_end].trim() == *w),
                "unexpected mod after r_iommu_r1_corr: {}",
                &lib[m..line_end]
            );
        }
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The corrective report exists and names every review finding id;
    /// the `| iommu-r1-corr |` row is the LAST table row in `## U-ledger`
    /// (successor rows must be a whitelisted family); the sidecar
    /// carries the convention fields.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for fid in [
            "F-IOMMU-REV-1-1",
            "F-IOMMU-REV-1-2",
            "F-IOMMU-REV-1-3",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for needle in [
            "preserve_irte",
            "aw resolve",
            "alloc-block",
            "top_fn_body",
            // report's own merge truth (a-lo-corr landed after).
            "146,488",
            "iommu-r1-corr.cmd.txt",
            "TCG-only",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // the ledger row is the LAST table row of ## U-ledger;
        // successors are positional-whitelisted families.
        let ledger = u_ledger();
        let row_start = ledger
            .find("| iommu-r1-corr |")
            .expect("| iommu-r1-corr | row");
        let tail = &ledger[row_start..];
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('|') && line.len() > 2 {
                assert!(
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    line.starts_with("| llm-") ||
                    line.starts_with("| audit-") ||
                    line.starts_with("| a-") ||
                    line.starts_with("| plat-") ||
                    line.starts_with("| pci-") ||
                    line.starts_with("| lo-") ||
                    line.starts_with("| tcb-") ||
                    line.starts_with("| cnode-") ||
                    line.starts_with("| vmm-") ||
                    line.starts_with("| U") ||
                    line.starts_with("| sys") ||
                    line.starts_with("| virt-") ||
                    line.starts_with("| arch-") ||
                    line.starts_with("| boot-") ||
                    line.starts_with("| comp-") ||
                    line.starts_with("| ulib-") ||
                    line.starts_with("| ipc-") ||
                    line.starts_with("| mem-") ||
                    line.starts_with("| sch-") ||
                    line.starts_with("| cap-") ||
                    line.starts_with("| contrib") ||
                    line.starts_with("| G") ||
                    line.starts_with("| i") ||
                    line.starts_with("| u") ||
                    line.starts_with("| corr") ||
                    line.starts_with("| iommu-") ||
                    // Re-aim (shared-rev-1): the shared review row lands at END.
                    line.starts_with("| shared-") ||
                    // Re-aim (vfs-rev-1): the vfs review row lands at END.
                    line.starts_with("| vfs-") ||
                    line.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || line.starts_with("| fp-rev-1 |") || line.starts_with("| shell-rev-1 |") /* Re-aim (shell-rev-1) */
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || line.starts_with("| a-fp-corr |")
                    // Re-aim (evid-r1-corr): the corrective lane row lands at END.
                    || line.starts_with("| evid-r1-corr |")
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || line.starts_with("| a-shell-corr |")
                    || line.starts_with("| evid-rev-1 |")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || line.starts_with("| a-vfs2-corr |")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || line.starts_with("| vfs2-rev-1 |")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || line.starts_with("| audit-init-1 |")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || line.starts_with("| a-init-corr |")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || line.starts_with("| vfs3-rev-1 |")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-r1-corr |"),
                    "ledger row after | iommu-r1-corr | not whitelisted: {line}"
    );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "corr/iommu-r1",
            "corr iommu-r1-corr:",
            "IOMMU-REV-1-CORRECTIVE.md",
            "r_iommu_r1_corr",
            "iommu-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "METHOD",
            "GATES",
            "VERDICT",
            "corr iommu-r1-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Mechanical recount pinned at merged truth: 248 .rs /
    /// 146,500 LoC / 570 lexical unsafe / 135 `asm!` — and the three
    /// inventory doc tails carry the iommu-r1-corr recount row; R0_14's
    /// §2 table + §3 iommu/ row carry the re-derived figures.
    #[test]
    fn mechanical_recount_cells() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut uns = 0usize;
        let mut asm = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| {
                            line.windows(needle.len()).any(|w| w == needle)
                        };
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            uns += 1;
                        }
                        if has(b"asm!") {
                            asm += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, uns, asm),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (246, 147_854, 570, 135),  // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,824 -> 147,854
            "kernel/src recount drifted"
        );
        for doc in [UNSAFE_INV, COMP_INV, INVARIANTS] {
            let d = read_anchor(doc);
            assert!(
                d.contains("iommu-r1-corr recount row"),
                "{doc} missing the lane recount row"
            );
            assert!(d.contains("146,500"), "{doc} recount figure drifted");
        }
        let r0 = read_anchor(R0_14);
        assert!(r0.contains("146,500"), "R0_14 headline drifted");
        assert!(r0.contains("8,443"), "R0_14 iommu/ cluster row drifted");
        assert!(
            r0.contains("(xxxi) +66"),
            "R0_14 missing hop (xxxi) — the iommu-r1-corr carry"
        );
        let md = read_anchor(CORR_MD);
        // Report cites its own merge truth (146,488/248) — per-merge-row
        // convention, living cells track 246/146,500.
        for needle in ["248", "146,488", "570", "135"] {
            assert!(md.contains(needle), "report recount cell missing {needle}");
        }
    }
}
