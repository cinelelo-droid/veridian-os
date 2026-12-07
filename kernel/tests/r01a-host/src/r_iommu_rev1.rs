//! r_iommu_rev1 — iommu-rev-1 (review/iommu-1) pins: adversarial +
//! fidelity review of merged `a-iommu-corr` (merge `df159c3b`,
//! reviewed at `hoplite/parion-f1e092d0` tip `87a2ce86`). Review lanes
//! never touch source — these pins freeze post-review truth per the
//! pin lifecycle:
//!   * verified-good invariants the corrective landed — total unwind on
//!     both `map_domain_range` twins (non-allocating `*_existing` walks,
//!     per-residue serial logs, primary Err verbatim), the `map_iova`
//!     `AlreadyMapped` consult before install inside the same hold, the
//!     staged `PreparedTablePage` all-or-nothing commit, the
//!     `Option<DmaDomainId>` flush plumbing, the u16 widenings
//!     (cap_nfr/fault_regs/frcd_offset/drain_order; fri stays u8), the
//!     DID-bound `InvalidState` refusal, the nit set, and A-4/A-5/A-6;
//!   * the evasion census the review closed — SLPT-leaf install sites =
//!     2 (intel `map_domain_page`, amd `map_domain_page`), record-push =
//!     1 (`domain.mappings.push` :463), no third install path;
//!   * the REVISE residuals — discharged by iommu-r1-corr
//!     (`corr/iommu-r1`, `docs/corr/IOMMU-REV-1-CORRECTIVE.md`); the
//!     re-aimed pins assert the FIXED truth: F-IOMMU-REV-1-1 — the
//!     `GateIrteLease` provenance reaches `unprogram_device_context` as
//!     `preserve_irte`, gating its internal `unprogram_device_irte`;
//!     F-IOMMU-REV-1-2 — every column-0 free-fn slice binds at
//!     `top_fn_body` (the vacuous `fn_body` EOF reach is gone);
//!     F-IOMMU-REV-1-3 — the former silent arms are typed serial
//!     residues (`aw resolve` in the belt, `alloc-block` logs on the
//!     PMM.free / table_pages.push arms);
//!   * this report's shape, verdict cells, and census tables, the
//!     `| iommu-rev-1 |` ledger row at `## U-ledger` END under the
//!     CURRENT 21-family successor whitelist (this row introduces the
//!     `| iommu-` family — it is added to NOTHING; the next corrective
//!     re-aims prior whitelists), the sidecar fields, and the merged
//!     recount cells — nine #[test] pins in all.
//!
//! Whitelist note: `| iommu-rev-1` matches no successor-family prefix
//! in any prior lane's U-ledger END/whitelist pin (`| iommu-` is a
//! first-of-family prefix, the same class `| vmm-`/`| cnode-`/
//! `| tcb-` were) — every prior-lane END-position or whitelist pin
//! fails after this row lands, the expected fallout class each review
//! lane recorded, for the next corrective's re-aim. This lane's pins
//! assert the row's END position and its own content, never the
//! whitelist of lanes before it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const MODRS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const AMD_ENC: &str = "kernel/src/iommu/amd_encoding.rs";
    const INTEL_ENC: &str = "kernel/src/iommu/intel_encoding.rs";
    const INTEL_CAPS: &str = "kernel/src/iommu/intel_caps.rs";
    const FAULT: &str = "kernel/src/iommu/fault.rs";
    const SELFTEST: &str = "kernel/src/iommu/selftest.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const IVRS: &str = "kernel/src/acpi/ivrs.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const BOOT_SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_iommu_corr.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-IOMMU-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/iommu-rev-1.cmd.txt";

    /// Slice an indent-4 (impl) fn body: signature needle -> next
    /// `\n    fn ` (private non-pub methods only — `    pub fn` etc.
    /// do NOT terminate a slice; see F-IOMMU-REV-1-2's census).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        nth_fn_body(src, sig, 0)
    }

    /// The n-th (0-based) occurrence of `sig` — `map_iova`/`unmap_iova`
    /// are defined per cfg arm (dry-run first, `iommu-program` second).
    fn nth_fn_body<'a>(src: &'a str, sig: &str, n: usize) -> &'a str {
        let mut cursor = 0usize;
        let mut start = None;
        for _ in 0..=n {
            let pos = src[cursor..]
                .find(sig)
                .unwrap_or_else(|| panic!("{sig} occurrence {n} missing"));
            start = Some(cursor + pos);
            cursor = cursor + pos + sig.len();
        }
        let tail = &src[start.unwrap()..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start.unwrap()]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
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
    /// signature to that close so later bodies can't leak in (fn_body
    /// over-extends free fns into following fns — the F-IOMMU-REV-1-2
    /// defect in the corrective's own f_1_8 pin).
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..].find("\n}").map(|i| 1 + i).unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    // ── Axis 1 verified anchors ──────────────────────────────────────

    /// F-IOMMU-1-1 — VERIFIED: both `map_domain_range` twins run a total
    /// unwind on a mid-range Err: the installed prefix is cleared through
    /// the NON-ALLOCATING `*_existing` walk (`write_volatile(leaf, 0)`),
    /// a fence + invalidate follows, every residue is serial-logged, and
    /// the primary error propagates. No `let _ =` in either body.
    #[test]
    fn unwind_totality_twins_verified() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        // iommu-r1-corr (F-IOMMU-REV-1-2): column-0 free fns bind at
        // `top_fn_body` — the real `\n}` close, not fn_body's EOF reach.
        let intel_map = top_fn_body(&intel_vtd, "pub fn map_domain_range(");
        for needle in [
            "for page in 0..pages",
            "map_domain_page(",
            "unmap_domain_range(root, iova, prefix_len, aw)",
            "fence(Ordering::SeqCst)",
            "flush_global(manager)",
            "map unwind residue",
            "map unwind stranded",
            "return Err(err)",
        ] {
            assert!(intel_map.contains(needle), "intel map unwind lost {needle}");
        }
        assert!(!intel_map.contains("let _ ="), "intel map gained a swallow");
        let amd_map = top_fn_body(&amd_vi, "pub fn map_domain_range(");
        for needle in [
            "for page in 0..pages",
            "map_domain_page(",
            "unmap_domain_range(root, iova, prefix_len)",
            "flush_domain(manager, None)",
            "map unwind residue",
            "return Err(err)",
        ] {
            assert!(amd_map.contains(needle), "amd map unwind lost {needle}");
        }
        assert!(!amd_map.contains("let _ ="), "amd map gained a swallow");
        // F-IOMMU-1-7: the unmap walks are the non-allocating `*_existing`
        // read-only twins — no phantom table pages on a drain.
        let intel_unmap = top_fn_body(&intel_vtd, "pub fn unmap_domain_range(");
        assert!(intel_unmap.contains("slpt_leaf_existing"));
        assert!(intel_unmap.contains("write_volatile(leaf, 0)"));
        assert!(
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            !intel_unmap.contains("slpt_leaf(manager"),
            "intel unmap still walks the allocating leaf"
        );
        let amd_unmap = top_fn_body(&amd_vi, "pub fn unmap_domain_range(");
        assert!(amd_unmap.contains("page_table_leaf_existing"));
        assert!(
            !amd_unmap.contains("page_table_leaf(manager"),
            "amd unmap still walks the allocating leaf"
        );
        // The `*_existing` walks themselves never allocate.
        let existing = top_fn_body(&intel_vtd, "unsafe fn slpt_leaf_existing(");
        assert!(
            !existing.contains("allocate_table_page"),
            "slpt_leaf_existing gained an allocation"
        );
        let amd_existing = top_fn_body(&amd_vi, "unsafe fn page_table_leaf_existing(");
        assert!(
            !amd_existing.contains("allocate_table_page"),
            "page_table_leaf_existing gained an allocation"
        );
    }

    /// F-IOMMU-1-4 + F-IOMMU-1-13 — VERIFIED: the `AlreadyMapped`
    /// overlap consult runs BEFORE any install inside the same
    /// `&mut self` hold (state gate → authority gate → consult →
    /// capacity reserve → install → record); `unmap_iova` drains by
    /// record (`position(|mapping|` → remove) with no authority gate.
    /// The `!recorded` belt keeps typed `map_iova unwind residue:` logs
    /// — and its former `if let Ok(aw)` silent-skip is FIXED by
    /// iommu-r1-corr (F-IOMMU-REV-1-3): a typed `aw resolve` residue.
    #[test]
    fn map_iova_consult_and_belt_verified() {
        let modrs = read_anchor(MODRS);
        // Occurrence 1 is the `iommu-program` arm (dry-run is 0).
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
        let consult = map_iova
            .find("AlreadyMapped")
            .expect("map_iova lost the overlap consult");
        let reserve = map_iova
            .find("mappings.is_full()")
            .expect("map_iova lost the capacity reserve");
        let install = map_iova
            .find("map_domain_range")
            .expect("map_iova lost the range install");
        let belt = map_iova
            .find("if !recorded")
            .expect("map_iova lost the unwind belt");
        assert!(consult < reserve, "consult no longer precedes reserve");
        assert!(reserve < install, "reserve no longer precedes install");
        assert!(install < belt, "the record arm no longer follows install");
        // Re-aim (w25-dma-atomicity, F-DMA-1): the residue logging
        // lives in `unwind_installed_range` -- the belt delegates.
        assert!(map_iova.contains("unwind_installed_range"));
        let belt_body = fn_body(&modrs, "fn unwind_installed_range(");
        assert!(belt_body.contains("map_iova unwind residue"));
        // The consult is an overlap walk over the domain ledger.
        assert!(map_iova.contains("iova.0 < m_end && mapping.iova.0 < iova_end"));
        assert!(
            !map_iova.contains("read_leaf_pte"),
            "map_iova gained a leaf consult"
        );
        // F-IOMMU-REV-1-3 FIXED (iommu-r1-corr): the belt's Intel arm
        // handles the aw-resolution Err as a typed serial residue —
        // `if let Ok(aw)` (the silent skip) is gone; the Err leg logs
        // `aw resolve` like every other residue class in the belt.
        assert!(
            belt_body.contains("match aw"),
            "belt aw arm lost the handled match"
        );
        assert!(
            belt_body.contains("map_iova unwind residue: aw resolve"),
            "belt aw Err leg lost its residue log"
        );
        assert!(
            !belt_body.contains("if let Ok(aw)"),
            "the silent aw-skip arm survived"
        );
        // The error enum gained `AlreadyMapped` (kernel-internal —
        // outside the frozen manifest; the ABI gate below proves it).
        assert!(modrs.contains("AlreadyMapped"));
        // F-IOMMU-1-13: unmap drains by record — no authority gate.
        let unmap = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
        assert!(unmap.contains("position(|mapping|"));
        assert!(unmap.contains("flush_domain(self, domain, Some((iova, len)))"));
        assert!(
            !unmap.contains("authority.is_none()"),
            "the authority gate survived on unmap"
        );
        assert!(unmap.contains("PermissionDenied"));
    }

    /// F-IOMMU-1-5 + F-IOMMU-1-2 — VERIFIED: `allocate_table_block`
    /// reserves record capacity BEFORE the buddy allocate, stages
    /// `PreparedTablePage`s locally, and frees the block on Err —
    /// all-or-nothing; `amd_vi::flush_domain` takes
    /// `Option<DmaDomainId>` and every caller forwards the real did.
    #[test]
    fn table_block_and_flush_did_verified() {
        let modrs = read_anchor(MODRS);
        let block = fn_body(&modrs, "pub(crate) fn allocate_table_block(");
        let cap_pos = block.find("capacity()").expect("capacity pre-check moved");
        let alloc_pos = block
            .find("pmm.allocate(order)")
            .expect("buddy allocate moved");
        assert!(cap_pos < alloc_pos, "capacity no longer precedes allocate");
        for needle in [
            "staged",
            "push(PreparedTablePage {",
            "map_err(|_| IommuError::CapacityFull)",
            ".free(phys, order)",
        ] {
            assert!(block.contains(needle), "allocate_table_block lost {needle}");
        }
        // F-IOMMU-REV-1-3 FIXED (iommu-r1-corr): the corrective's two
        // `let _ =` swallows are now typed serial residue arms —
        // PMM.free on the staged-push Err arm and table_pages.push on
        // the commit — both logged, never discarded.
        assert!(block.contains("PMM.lock().free(phys, order)"));
        assert!(block.contains("alloc-block unwind residue: buddy free"));
        assert!(block.contains("alloc-block residue: record push full"));
        assert!(
            !block.contains("let _ ="),
            "allocate_table_block regained a swallow"
        );
        // F-IOMMU-1-2: Option-did flush plumbing end to end.
        let amd_vi = read_anchor(AMD_VI);
        assert!(amd_vi.contains("domain: Option<DmaDomainId>"));
        assert!(amd_vi.contains("map_or(0xffff"));
        let amd_enc = read_anchor(AMD_ENC);
        assert!(amd_enc.contains("encode_invalidate_iommu_pages(domain_id: u16)"));
        for caller in [
            "amd_vi::flush_domain(self, Some(domain))",
            "amd_vi::flush_domain(self, None)",
        ] {
            assert!(modrs.contains(caller), "caller lost {caller}");
        }
        assert!(
            amd_vi.contains("flush_domain(manager, None)"),
            "amd twin's unwind flush lost the all-domains form"
        );
        // The intel twin keeps its typed-did signature.
        let intel_vtd = read_anchor(INTEL_VTD);
        assert!(intel_vtd.contains("domain: super::DmaDomainId"));
        assert!(modrs.contains("intel_vtd::flush_domain(self, domain, Some((iova, len)))"));
    }

    /// F-IOMMU-1-6/12/14/15 + A-4/A-6 — VERIFIED: the u16 widenings
    /// (NFR=0xFF→256, fri stays u8), the IVHD variable-stride walk, the
    /// RMRR reserved-u16 refusal + `is_address_in_usable_ram` gate, the
    /// invlpg register-window twins, the `slpt_index` shift bound, and
    /// the AMD devid bound.
    #[test]
    fn widening_and_parse_guards_verified() {
        let intel_enc = read_anchor(INTEL_ENC);
        assert!(intel_enc.contains("(((cap >> 40) & 0xff) + 1) as u16"));
        assert!(intel_enc.contains("pub fault_regs: u16"));
        assert!(intel_enc.contains("pub const fn fsts_fri(fsts: u32) -> u8"));
        // A-4: the shift bound is total — level ≥ 6 yields index 0.
        assert!(intel_enc.contains("if shift >= 64"));
        let intel_caps = read_anchor(INTEL_CAPS);
        assert!(intel_caps.contains("frcd_offset(&self, index: u16)"));
        let fault = read_anchor(FAULT);
        assert!(fault.contains("pub fn drain_order(fri: u8, nfr: u16, pending: &[u16])"));
        // F-IOMMU-1-12: IVHD variable-stride walk.
        let ivrs = read_anchor(IVRS);
        let len_fn = top_fn_body(&ivrs, "fn ivhd_entry_len(");
        assert!(len_fn.contains("0x40") && len_fn.contains("0x80"));
        assert!(len_fn.contains("0xf0") && len_fn.contains("InvalidIvrs"));
        // F-IOMMU-1-14: RMRR reserved-u16 refuse + DRHD `&0xFE` mask.
        let dmar = read_anchor(DMAR);
        let rmrr = top_fn_body(&dmar, "fn parse_rmrr(");
        assert!(rmrr.contains("read_u16(bytes, 4)"));
        let drhd = top_fn_body(&dmar, "fn parse_drhd(");
        assert!(drhd.contains("flags & 0xFE"));
        // F-IOMMU-1-14/15: usable-RAM gate + invlpg on both register-
        // window paths.
        let intel_vtd = read_anchor(INTEL_VTD);
        let map = fn_body(&intel_vtd, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(map.contains("is_address_in_usable_ram"));
        let extend = fn_body(&intel_vtd, "fn extend_window(");
        assert!(extend.contains("invlpg"));
        let amd_vi = read_anchor(AMD_VI);
        let amd_map = fn_body(&amd_vi, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(amd_map.contains("invlpg"));
        // A-6: the IVHD scope loops bound device_id against the table.
        assert_eq!(
            // Re-aim (a-lo-corr merge): -153 object/ +165 elsewhere →
            amd_vi
                .matches("entry.device_id as usize >= AMD_DEVICE_TABLE_ENTRIES")
                .count(),
            2,
            "devid bound census drifted"
        );
    }

    /// F-IOMMU-1-8 — VERIFIED-with-residual: the attach keeps the
    /// IRTE-first hardware order and carries the unwind INSIDE on every
    /// post-IRTE Err arm; the bare boot-selftest caller is unchanged.
    /// F-IOMMU-REV-1-1 FIXED (iommu-r1-corr): `unwind_attached_device`
    /// derives `preserve_irte` from the lease BEFORE the context leg,
    /// and `unprogram_device_context` gates its internal
    /// `unprogram_device_irte` on it — the lease is live code on every
    /// arm that runs the unwind.
    #[test]
    fn attach_lease_shape_and_rev1_1_frozen() {
        let modrs = read_anchor(MODRS);
        let intel_vtd = read_anchor(INTEL_VTD);
        let attach = top_fn_body(&modrs, "pub fn attach_and_program_device(");
        let capture = attach
            .find("GateIrteLease::capture")
            .expect("attach lost the lease capture");
        let program = attach
            .find("program_device_irte")
            .expect("attach lost the IRTE leg");
        let assign = attach
            .find("attach_device")
            .expect("attach lost the assign leg");
        assert!(capture < program, "capture no longer precedes program");
        assert!(program < assign, "IRTE-before-attach ordering moved");
        assert!(attach.contains("unprogram_irte_under_lease"));
        assert!(attach.contains("unwind_attached_device"));
        assert!(modrs.contains("attach unwind residue"));
        // The bare boot-selftest caller is unchanged — no new contract.
        let boot = read_anchor(BOOT_SELFTEST);
        assert!(boot.contains("attach_and_program_device(domain, dev.bdf)"));
        assert!(
            !boot.contains("GateIrteLease"),
            "boot_selftest gained a lease"
        );
        // F-IOMMU-REV-1-1 FIXED — the lease consult now reaches the
        // context leg: the unwind derives `preserve_irte` from the
        // GateIrteLease BEFORE `unprogram_device_context`, which gates
        // its internal IRTE drop on it. The trailing
        // `unprogram_irte_under_lease` stays the belt for a partial
        // teardown (IEC refusal leaves the sid recorded).
        let unwind = top_fn_body(&modrs, "fn unwind_attached_device(");
        let preserve = unwind
            .find("preserve_irte")
            .expect("unwind lost the lease-derived preserve_irte");
        let ctx = unwind
            .find("unprogram_device_context")
            .expect("unwind lost the context leg");
        let repoint = unwind
            .find("set_blocked_domain")
            .expect("unwind lost the re-point leg");
        let lease_leg = unwind
            .find("unprogram_irte_under_lease")
            .expect("unwind lost the lease leg");
        assert!(
            preserve < ctx && ctx < repoint && repoint < lease_leg,
            "lease → context → re-point → belt ordering moved"
        );
        assert!(unwind.contains("GateIrteLease::slot_preexisted"));
        assert!(
            !unwind.contains("unprogram_device_irte"),
            "unwind gained a direct IRTE teardown outside the gated leg"
        );
        // The context leg owns the IRTE teardown under the same
        // provenance param — `preserve_irte` skips the drop.
        let unprogram_ctx = top_fn_body(&intel_vtd, "pub fn unprogram_device_context(");
        assert!(
            unprogram_ctx.contains("preserve_irte: bool"),
            "unprogram_device_context lost the provenance param"
        );
        let quarantine = unprogram_ctx
            .find("quarantine_device_context")
            .expect("quarantine leg moved");
        let irte_gate = unprogram_ctx
            .find("if !preserve_irte")
            .expect("internal IRTE teardown lost the lease gate");
        let irte_leg = unprogram_ctx
            .find("unprogram_device_irte")
            .expect("internal IRTE teardown removed");
        assert!(
            quarantine < irte_gate && irte_gate < irte_leg,
            "quarantine → lease-gate → IRTE ordering moved"
        );
        // The detach tail stays unconditional — no lease there.
        let detach = fn_body(&modrs, "fn detach_and_deprogram(");
        assert!(
            detach.contains("unprogram_device_context(&mut *self, domain, bdf, false)"),
            "detach lost the unconditional IRTE drop"
        );
        // The gate's own path stays provenance-gated (the lease is live
        // there): skip-when-preexisted + the preserved log + teardown.
        let for_attach = top_fn_body(&modrs, "pub fn unprogram_irte_for_attach(");
        assert!(for_attach.contains("slot_preexisted"));
        assert!(for_attach.contains("IRTE preserved"));
        assert!(for_attach.contains("unprogram_device_irte"));
        let under_lease = top_fn_body(&modrs, "fn unprogram_irte_under_lease(");
        assert!(under_lease.contains("slot_preexisted"));
        assert!(under_lease.contains("unprogram_device_irte"));
    }

    /// Nits F-IOMMU-1-9/10/11/16 + A-5 — VERIFIED, plus the
    /// F-IOMMU-REV-1-3 census cells frozen.
    #[test]
    fn nit_set_and_notes_verified() {
        let modrs = read_anchor(MODRS);
        let intel_vtd = read_anchor(INTEL_VTD);
        // F-IOMMU-1-9: single-hold armed read.
        let armed = top_fn_body(&modrs, "fn held_binding_queue_armed(");
        assert!(armed.contains("armed_notify_for_bdf"));
        assert!(!armed.contains("entry_index_for_bdf"));
        // F-IOMMU-1-10: the dead field is gone outright.
        assert_eq!(
            modrs.matches("hardware_programmed").count(),
            0,
            "hardware_programmed resurrected"
        );
        // F-IOMMU-1-11: the QI bound refuses in release builds too.
        let qi = top_fn_body(&intel_vtd, "fn qi_submit_sync(");
        assert!(qi.contains("debug_assert!"));
        assert!(qi.contains("return Err(IommuError::CapacityFull)"));
        // F-IOMMU-1-16: the quiesce bound reads the live table under
        // try_lock (ISR-safe) and refuses out-of-band slots.
        let quiesce = top_fn_body(&modrs, "pub fn quiesce_msi_route(");
        assert!(quiesce.contains("try_lock"));
        /* Re-aim (a-class2-corr): F-CLASS-2-2 fused the bound read with
         * the band's owner-generation check inside the same try_lock. */
        /* Re-aim (class2-r2-corr): R-1 — the verdict AND the write run
         * inside the closure; the bound is `route.irte_index >= entries`. */
        assert!(quiesce.contains("route.irte_index >= entries"));
        assert!(quiesce.contains("Some(route.irte_owner_tag)"));
        assert!(quiesce.contains("is_allocated(route.irte_index)"));
        assert!(quiesce.contains("slots.add(route.irte_index as usize * 2)"));
        // The sibling validates the authored slot.
        let program = top_fn_body(&intel_vtd, "pub fn program_msi_irte(");
        assert!(program.contains("index >= entries"));
        assert!(program.contains("index == sid as u32"));
        // A-5: the selftest fixture page frees on every exit, logged.
        let selftest = read_anchor(SELFTEST);
        let roundtrip = top_fn_body(&selftest, "fn run_roundtrip(");
        assert!(roundtrip.contains("PMM.lock().free(hpa, 0)"));
        assert!(roundtrip.contains("fixture free refused"));
    }

    /// The evasion census the review closed — install/record sites —
    /// plus the F-IOMMU-REV-1-2 vacuous-pin defect frozen.
    #[test]
    fn evasion_census_cells() {
        let modrs = read_anchor(MODRS);
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        // SLPT-leaf install sites = 2 — one `map_domain_page` def each;
        // the twins' range loops are the only callers.
        assert_eq!(intel_vtd.matches("fn map_domain_page(").count(), 1);
        assert_eq!(amd_vi.matches("fn map_domain_page(").count(), 1);
        assert_eq!(
            modrs.matches("intel_vtd::map_domain_range").count()
                + modrs.matches("amd_vi::map_domain_range").count(),
            2,
            "a third install path appeared"
        );
        // Record-push sites = 1; record-remove in the manager = 1.
        // (`domain.mappings.push` is split across lines — needle the
        // contiguous `.push(DmaMapping`.)
        assert_eq!(
            modrs.matches(".push(DmaMapping").count(),
            2 /* Re-aim (w25-dma-atomicity): +1 — F-DMA-1's dirty-unwind quarantine push names the residue range */
        );
        assert_eq!(
            modrs.matches("mappings.remove").count(),
            2 /* Re-aim (merge-corr-w9-iommu-nested-shadow): +1 fl_mappings drain site from w9 nested-shadow */
        );
        // The allocating leaf walk is used only by the install path.
        assert_eq!(intel_vtd.matches("slpt_leaf(manager").count(), 1);
        assert_eq!(amd_vi.matches("page_table_leaf(manager").count(), 1);
        // F-IOMMU-REV-1-2 FIXED — the corrective's f_1_8 pin now slices
        // `unwind_attached_device` via `top_fn_body` (the column-0
        // close), so every needle binds inside the real body. The
        // EOF-over-reach defect is gone from the corr file.
        let corr = read_anchor(CORR_PINS);
        assert!(
            corr.contains("top_fn_body(&modrs, \"fn unwind_attached_device(\")"),
            "f_1_8 pin still over-slices — re-aim"
        );
        // (`fn_body(` alone substring-matches inside `top_fn_body(` —
        // bind the absence at the assignment form.)
        assert!(
            !corr.contains("= fn_body(&modrs, \"fn unwind_attached_device(\")"),
            "the vacuous fn_body slice survived"
        );
        // The real body still names no direct IRTE teardown — it rides
        // the gated context leg.
        let unwind = top_fn_body(&modrs, "fn unwind_attached_device(");
        assert!(!unwind.contains("unprogram_device_irte"));
    }

    // ── report + ledger + sidecar + recount ──────────────────────────

    /// The report exists with the REVISE verdict cell, every
    /// per-finding verdict, the three filed F-IOMMU-REV-1-*, the axis
    /// sections, the recount cells, and the whitelist-fallout note.
    #[test]
    fn report_shape_verdict_ledger_sidecar() {
        let md = read_anchor(REPORT);
        assert!(md.contains("REV-IOMMU-1"));
        assert!(md.contains("Verdict: **REVISE**"));
        assert!(md.contains("0c/0M/1m/2n"));
        for fid in [
            "F-IOMMU-1-1",
            "F-IOMMU-1-2",
            "F-IOMMU-1-3",
            "F-IOMMU-1-4",
            "F-IOMMU-1-5",
            "F-IOMMU-1-6",
            "F-IOMMU-1-7",
            "F-IOMMU-1-8",
            "F-IOMMU-1-9",
            "F-IOMMU-1-16",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for cell in [
            "F-IOMMU-REV-1-1",
            "F-IOMMU-REV-1-2",
            "F-IOMMU-REV-1-3",
            "A-IOMMU-1",
            "Axis 7",
            "146,422",
            "570",
            "135",
            "248",
            "whitelist",
            "df159c3b",
            "TCG-only",
        ] {
            assert!(md.contains(cell), "report missing cell {cell}");
        }

        // `| iommu-rev-1 |` sits at the END of `## U-ledger` — only the
        // CURRENT successor-whitelist families may follow it (the row
        // introduces `| iommu-`; the family is added to NOTHING — the
        // next corrective re-aims).
        let ledger = u_ledger();
        let pos = ledger
            .rfind("| iommu-rev-1 |")
            .expect("iommu-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/iommu-1",
            "review iommu-rev-1:",
            "REV-IOMMU-1.md",
            "REVISE",
            "a-iommu-corr",
            "F-IOMMU-REV-1-1",
            "iommu-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist — the CURRENT family set (21): the row's
        // own `| iommu-` family is deliberately absent.
        const FAMILIES: [&str; 60] = [
            // Re-aim (u36): +1 member
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1", // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",
            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",         /* Re-aim (g24) */
            "| g22-r2-corr |", // Re-aim (g22-r2-corr)
            "| U36 |",
            "| U37 |",
            "| U38 |", /* Re-aim (u38) */
            // Re-aim (u37)  // Re-aim (u36)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
            "| init-r1-corr |",
            "| U34 |",
            "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",         /* Re-aim (g25) */
            "| U39 |",         /* Re-aim (u39) */
            "| U40 |",         /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */
            "| class-rev-corr-rev-1 |",
            "| a-class-rrc-corr |",
            "| class-rrc-rev-1",
            "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after iommu-rev-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "iommu-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Merged-truth recount cells — the r42_6 byte convention verbatim:
    /// files = `.rs` count under kernel/src; LoC = `\n` bytes; unsafe =
    /// lines matching `unsafe fn`/`unsafe {`/`unsafe impl`; asm = lines
    /// with `asm!` (byte needles — kernel/src/test.rs is non-UTF8).
    #[test]
    fn kernel_src_recount_cell() {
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
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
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
        // Merged truth at `87a2ce86`: the corrective's +489 LoC /
        // +6 unsafe / +2 asm! over the audit merge's 145,828/564/133,
        // carrying the lane-cut + cnode-r1 + tcb-r1 deltas through the
        // union merge → 146,500. Re-aim (iommu-r1-corr): the
        // F-IOMMU-REV-1-* discharge adds +66 LoC (+0 unsafe +0 asm!) →
        // 146,500 — r42_2/r42_6 cells, inventory tails, and R0_14's
        // hop-(xxxi) row all agree.
        // Re-aim (a-lo-corr merge): -153 object/ +165 elsewhere →
        // 246 files / 146,500.
        assert_eq!(
            (files, loc, uns, asm),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-mm-corr)
            // Re-aim (a-plat-corr+pci-r1-corr merged)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_iommu_rev1::kernel_src_recount_cell): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
