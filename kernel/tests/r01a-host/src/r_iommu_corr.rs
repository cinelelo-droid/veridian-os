//! Lane `a-iommu-corr` (corr/iommu-1): the audit-iommu-1 corrective —
//! the architect's sanctioned dispositions on
//! `docs/audits/AUDIT-REPORT-IOMMU-1.md` (0c/1M/7m/8n) made real.
//!
//! F-IOMMU-1-1 (major): `map_domain_range` (intel_vtd + amd_vi twins)
//! now runs a total unwind on any per-page Err — the installed prefix
//! is torn down via the non-allocating leaf walk, a flush follows, and
//! every residue is serial-logged while the PRIMARY error propagates
//! (the `gmem unwind residue:` shape). A leaf installed in SLPT is
//! either recorded or torn down before Err escapes — no third state.
//! `map_iova`'s `!recorded` arm keeps the defensive belt with typed
//! residue logs (the `let _ =` swallows are gone).
//!
//! F-IOMMU-1-2 (minor): `amd_vi::flush_domain` takes
//! `Option<DmaDomainId>` — the caller's did flows into the encode
//! (shape kept); `None` encodes 0xFFFF for the all-domains form.
//!
//! F-IOMMU-1-3 (minor): `dma_domain_map` refuses
//! `InvalidState` on a domain bound to a hardware DID
//! (`iommu_domain.is_some()`) — the bookkeeping-only door can no
//! longer double-claim an IOVA the manager translates (option (b);
//! unbound domains keep claim-ledger semantics, unmap stays a
//! subtractive drain).
//!
//! F-IOMMU-1-4 (minor): `map_iova` consults the domain's `mappings`
//! ledger and refuses typed `IommuError::AlreadyMapped` on an
//! overlapping IOVA — before any install.
//!
//! F-IOMMU-1-5 (minor): `allocate_table_block` reserves record capacity
//! BEFORE the buddy allocate and stages the per-page records in a
//! local list — pushed all-or-nothing after the block commits, with
//! the block freed on any Err (no orphaned tail).
//!
//! F-IOMMU-1-6 (minor): `cap_nfr`/`fault_regs`/`frcd_offset`/
//! `drain_order` widened to u16 — NFR=0xFF now means 256 registers,
//! no u8 wrap.
//!
//! F-IOMMU-1-7 (minor): `unmap_domain_range` walks
//! `slpt_leaf_existing`/`page_table_leaf_existing` — read-only, never
//! minting phantom table pages on a drain.
//!
//! F-IOMMU-1-8 (minor): `attach_and_program_device` keeps the IRTE
//! first (hardware needs the route live), but now carries the unwind
//! INSIDE — `GateIrteLease` provenance + `unprogram_irte_under_lease`
//! + `unwind_attached_device` mirror the detach tail (context →
//! blocked re-point → IRTE) on every post-IRTE Err.
//!
//! Nits F-IOMMU-1-9..16: single-hold `armed_notify_for_bdf`; dead
//! `hardware_programmed` removed; `qi_submit_sync` production
//! `CapacityFull` bound + IQH-skew note; variable-stride IVHD walk via
//! `ivhd_entry_len`; `unmap_iova` drains by record (authority gate
//! gone); RMRR reserved-field refuse + `is_address_in_usable_ram` on
//! `VtdRegs::map`; `invlpg` after every register-window leaf write;
//! `quiesce_msi_route` bounds `irte_index` via `try_lock`-held
//! `table.entries()`. Notes A-IOMMU-1-1..9 dispositioned in the report
//! (A-4 slpt_index shift bound, A-5 selftest hpa free on all paths,
//! A-6 IVHD device_id<256 bound — fixed; rest verbatim).
//!
//! What the pins prove without booting:
//!
//!   * every finding's fixed-truth anchors re-derive at HEAD by
//!     content search (per-finding modules below);
//!   * `cap_nfr(0xFF)` behaviorally yields 256 (u16, no wrap) and
//!     `drain_order` drains a u16 pending set under a u16 `nfr`;
//!   * `slpt_index` is total (level ≥ 6 → 0, no UB shift);
//!   * `dma_domain_map` behaviorally refuses `InvalidState` on a
//!     DID-bound domain while the unbound claim ledger still maps and
//!     unmap still drains;
//!   * the audit lane's pins were re-aimed to the post-fix truth;
//!   * the lane's `| a-iommu-corr |` row is at END of `## U-ledger`
//!     (successor-whitelist shape) and the sidecar carries the
//!     convention fields; kernel/src recount cell updated.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::mm::pmm::PMM;
    use crate::source_pins::{read_anchor, repo_root};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-iommu-corr.cmd.txt";
    const REPORT: &str = "docs/corr/IOMMU-1-CORRECTIVE.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_iommu_audit1.rs";
    const MODRS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const INTEL_ENC: &str = "kernel/src/iommu/intel_encoding.rs";
    const INTEL_CAPS: &str = "kernel/src/iommu/intel_caps.rs";
    const FAULT: &str = "kernel/src/iommu/fault.rs";
    const SELFTEST: &str = "kernel/src/iommu/selftest.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const IVRS: &str = "kernel/src/acpi/ivrs.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const BOOT_SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        nth_fn_body(src, sig, 0)
    }
// Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
// Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
// Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)

    /// The n-th (0-based) occurrence of `sig` — `map_iova`/`unmap_iova`
    /// are defined per cfg arm (dry-run first, `iommu-program`
    /// second).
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
        let line_start = src[..start.unwrap()].rfind('\n').map(|i| i + 1).unwrap_or(0);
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

    /// Column-0 free fns (`held_binding_queue_armed`,
    /// `armed_notify_for_bdf`) close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in (fn_body
    /// over-extends free fns into following `impl` methods).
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
        // `## U-ledger` also appears inside row text — find() lands on
        // the header (r_cnode_corr's shape).
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        crate::cap::cdt::CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    // ── F-IOMMU-1-1 (major): atomic record-or-teardown ─────────────

    /// Both backends' `map_domain_range` run the per-page Err arm that
    /// totally unwinds the installed prefix (non-allocating clear +
    /// invalidate + residue serial logs); `map_iova`'s `!recorded`
    /// belt logs typed residue, never swallows.
    #[test]
    fn f_1_1_total_unwind_totality() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let modrs = read_anchor(MODRS);

        // iommu-r1-corr (F-IOMMU-REV-1-2): every column-0 free-fn slice
        // in this file binds at `top_fn_body` (the real `\n}` close),
        // never `fn_body`'s EOF reach.
        for (src, name) in [(&intel_vtd, "intel"), (&amd_vi, "amd")] {
            let map = top_fn_body(src, "pub fn map_domain_range(");
            assert!(
                map.contains("if let Err(err) = map_domain_page("),
                "{name} map_domain_range lost the per-page Err arm"
            );
            assert!(
                map.contains("unmap_domain_range"),
                "{name} lost the prefix-clear unwind"
            );
            assert!(
                map.contains("map unwind residue"),
                "{name} lost per-residue serial logging"
            );
            assert!(
                map.contains("map unwind stranded"),
                "{name} lost the residue summary"
            );
            assert!(
                !map.contains("let _ ="),
                "{name} map_domain_range regained a swallow"
            );
        }
        // map_iova's defensive arm: unreachable-but-kept residue armor.
        // Occurrence 1 = the `iommu-program` arm (occurrence 0 is the
        // dry-run twin).
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
        let recorded_pos = map_iova
            .find("if !recorded")
            .expect("map_iova lost the unwind arm");
        // Bound the tail at the method close — the fn_body slice
        // over-extends into following `pub fn` methods.
        let fn_end = map_iova[recorded_pos..]
            .find("\n    }")
            .map(|i| recorded_pos + i)
            .unwrap_or(map_iova.len());
        let tail = &map_iova[recorded_pos..fn_end];
        assert!(!tail.contains("let _ ="), "map_iova unwind regained a swallow");
        assert!(tail.contains("map_iova unwind residue"));
    }

    // ── F-IOMMU-1-2: did-parameterized AMD flush ───────────────────

    #[test]
    fn f_1_2_flush_passes_the_callers_did() {
        let amd_vi = read_anchor(AMD_VI);
        let flush = top_fn_body(&amd_vi, "pub fn flush_domain(");
        assert!(
            flush.contains("domain: Option<"),
            "flush_domain lost the Option<DmaDomainId> param"
        );
        assert!(
            flush.contains("encode_invalidate_iommu_pages(domain"),
            "the encode no longer names the caller's did"
        );
        assert!(
            flush.contains("0xffff") || flush.contains("0xFFFF"),
            "the all-domains encode moved"
        );
        let modrs = read_anchor(MODRS);
        assert!(modrs.contains("amd_vi::flush_domain(self, Some(domain))"));
        assert!(modrs.contains("amd_vi::flush_domain(self, None)"));
        assert!(
            !modrs.contains("amd_vi::flush_domain(self)?"),
            "a domain-less call site survived"
        );
    }

    // ── F-IOMMU-1-3: typed refusal on a hardware-bound domain ──────

    #[test]
    fn f_1_3_bookkeeping_map_refuses_when_did_bound() {
        let space = read_anchor(CAPSPACE);
        let map = fn_body(&space, "pub(crate) fn dma_domain_map(");
        // Option (b): the silent-success lie is refused; the ledger
        // still keeps unbound domains' claim semantics.
        assert!(map.contains("iommu_domain.is_some()"));
        assert!(map.contains("bookkeeping map refused"));
        assert!(
            !map.contains("SMOKE_MANAGER") && !map.contains("map_iova"),
            "dma_domain_map gained a hardware leg"
        );
        // Unmap stays a subtractive drain — no bound-domain refusal.
        let unmap = fn_body(&space, "pub(crate) fn dma_domain_unmap(");
        assert!(
            !unmap.contains("iommu_domain.is_some()"),
            "unmap gained a bound-domain gate"
        );
    }

    /// Behavioral: an unbound domain maps (claim ledger); a DID-bound
    /// domain refuses InvalidState; unmap on the bound domain still
    /// drains the stale claim record.
    #[test]
    fn f_1_3_bound_domain_refusal_is_typed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let _frame = space.test_create_frame(root, 1).expect("frame");
        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 4)
            .expect("domain");
        space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                4,
                1,
                0x1_0000,
                0x1000,
                crate::dma_domain::DMA_PERM_READ,
            )
            .expect("unbound domain keeps the claim ledger");
        // The hardware-DID stamp — `bind_iommu_did`'s stamp site in the
        // attach door is post-hardware-program; tests stamp directly.
        space
            .dma_domain_object_mut(domain_id)
            .expect("domain object")
            .iommu_domain = Some(0x11);
        let err = space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                4,
                1,
                0x2_0000,
                0x1000,
                crate::dma_domain::DMA_PERM_READ,
            )
            .expect_err("a DID-bound domain must refuse the bookkeeping map");
        assert!(
            matches!(err, DmaDomainError::InvalidState(_)),
            "the refusal must type out: {err:?}"
        );
        // Subtractive unmap is never refused by the bound stamp.
        space
            .dma_domain_unmap(
                crate::cnode_h(&*space, root),
                4,
                0x1_0000,
                0x1000,
            )
            .expect("unmap drains the stale claim record");
    }

    // ── F-IOMMU-1-4: typed AlreadyMapped refusal ───────────────────

    #[test]
    fn f_1_4_same_iova_refuses_already_mapped() {
        let modrs = read_anchor(MODRS);
        assert!(
            modrs.contains("AlreadyMapped"),
            "the AlreadyMapped variant/consult is missing"
        );
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
        assert!(map_iova.contains("AlreadyMapped"));
        // The consult scans the domain's mapping ledger BEFORE any
        // install — record-layer, not a leaf read.
        let map_pos = map_iova
            .find("AlreadyMapped")
            .expect("AlreadyMapped missing");
        let range_pos = map_iova
            .find("map_domain_range")
            .expect("range call missing");
        assert!(
            map_pos < range_pos,
            "the dedup consult must precede the install"
        );
    }

    // ── F-IOMMU-1-5: staged all-or-nothing records ─────────────────

    #[test]
    fn f_1_5_alloc_block_stages_records() {
        let modrs = read_anchor(MODRS);
        let block = fn_body(&modrs, "pub(crate) fn allocate_table_block(");
        assert!(block.contains("capacity()"), "capacity pre-check moved");
        assert!(block.contains("staged"), "local staging moved");
        assert!(block.contains(".free(phys, order)"), "free arm moved");
        // The capacity gate runs BEFORE the buddy allocate.
        let cap_pos = block.find("capacity()").unwrap();
        let alloc_pos = block.find("pmm.allocate(order)").unwrap();
        assert!(cap_pos < alloc_pos, "capacity check must precede allocate");
    }

    // ── F-IOMMU-1-6: u16 NFR (no wrap) ─────────────────────────────

    #[test]
    fn f_1_6_nfr_widened_to_u16() {
        let enc = read_anchor(INTEL_ENC);
        let caps = read_anchor(INTEL_CAPS);
        let fault = read_anchor(FAULT);
        assert!(enc.contains("(((cap >> 40) & 0xff) + 1) as u16"));
        assert!(enc.contains("fault_regs: u16"));
        assert!(caps.contains("frcd_offset(&self, index: u16)"));
        assert!(fault.contains("nfr: u16, pending: &[u16]"));
        assert!(
            !enc.contains("(((cap >> 40) & 0xff) + 1) as u8"),
            "the u8 NFR wrap survived"
        );
    }

    /// Behavioral: NFR=0xFF decodes to 256 (no wrap), and drain_order
    /// walks a u16 pending set under a u16 bound.
    #[test]
    fn f_1_6_behavioral_256_registers() {
        use crate::intel_encoding::cap_nfr;
        use crate::iommu_fault::drain_order;
        // CAP.NFR at bits [47:40] — 0xFF means 256 fault-record regs.
        assert_eq!(cap_nfr(0xFFu64 << 40), 256);
        assert_eq!(cap_nfr(0), 1);
        // fri stays u8 (FSTS.FRI is an 8-bit field); nfr u16.
        let pending: [u16; 3] = [0, 5, 200];
        let order = drain_order(3, 256, &pending);
        assert!(!order.is_empty());
        assert!(order.iter().all(|i| *i < 256));
    }

    // ── F-IOMMU-1-7: non-allocating unmap walk ─────────────────────

    #[test]
    fn f_1_7_unmap_walk_never_allocates() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let unmap = top_fn_body(&intel_vtd, "pub fn unmap_domain_range(");
        assert!(unmap.contains("slpt_leaf_existing"));
        assert!(
            !unmap.contains("slpt_leaf(manager")
                && !unmap.contains("allocate_table_page"),
            "intel unmap still allocates on the walk"
        );
        let amd_unmap = top_fn_body(&amd_vi, "pub fn unmap_domain_range(");
        assert!(amd_unmap.contains("page_table_leaf_existing"));
        assert!(
            !amd_unmap.contains("page_table_leaf(manager")
                && !amd_unmap.contains("allocate_table_page"),
            "amd unmap still allocates on the walk"
        );
        // The allocating variants remain — maps still mint tables.
        assert!(intel_vtd.contains("unsafe fn slpt_leaf("));
        assert!(amd_vi.contains("unsafe fn page_table_leaf("));
    }

    // ── F-IOMMU-1-8: internal IRTE unwind ──────────────────────────

    #[test]
    fn f_1_8_attach_carries_its_own_unwind() {
        let modrs = read_anchor(MODRS);
        let attach = top_fn_body(&modrs, "pub fn attach_and_program_device(");
        // Provenance captured BEFORE the IRTE program; every post-IRTE
        // failure unwinds inside the function itself.
        let capture_pos = attach
            .find("GateIrteLease::capture")
            .expect("attach lost the provenance capture");
        let irte_pos = attach
            .find("program_device_irte")
            .expect("attach lost the IRTE leg");
        assert!(capture_pos < irte_pos, "capture must precede program");
        assert!(attach.contains("unprogram_irte_under_lease"));
        assert!(attach.contains("unwind_attached_device"));
        assert!(modrs.contains("attach unwind residue"));
        // The unwind mirror orders hardware before bookkeeping — the
        // detach tail verbatim. Bound at the REAL fn close (top_fn_body
        // — F-IOMMU-REV-1-2): `unprogram_device_irte` never appears in
        // the real body; the IRTE teardown rides inside the context leg
        // under the lease-derived `preserve_irte`.
        let unwind = top_fn_body(&modrs, "fn unwind_attached_device(");
        let lease_pos = unwind
            .find("preserve_irte")
            .expect("unwind lost the lease-derived preserve_irte");
        let ctx_pos = unwind.find("unprogram_device_context").unwrap();
        let block_pos = unwind.find("set_blocked_domain").unwrap();
        let belt_pos = unwind.find("unprogram_irte_under_lease").unwrap();
        assert!(
            lease_pos < ctx_pos && ctx_pos < block_pos && block_pos < belt_pos,
            "unwind must derive the lease → unprogram → re-point → belt"
        );
        assert!(unwind.contains("GateIrteLease::slot_preexisted"));
        assert!(
            !unwind.contains("unprogram_device_irte"),
            "the IRTE leg is gated inside unprogram_device_context"
        );
        // The caller contract is unchanged: the boot selftest calls it
        // bare — no caller-must unwind.
        let boot = read_anchor(BOOT_SELFTEST);
        assert!(boot.contains("attach_and_program_device(domain, dev.bdf)"));
        assert!(!boot.contains("GateIrteLease"));
    }

    // ── F-IOMMU-1-9..16: the nits ──────────────────────────────────

    #[test]
    fn f_1_9_single_hold_armed_read() {
        let modrs = read_anchor(MODRS);
        // Both targets are column-0 free fns — bound each slice at its
        // own `\n}` close so later bodies can't leak in.
        let armed = top_fn_body(&modrs, "fn held_binding_queue_armed(");
        assert!(armed.contains("armed_notify_for_bdf"));
        assert!(!armed.contains("entry_index_for_bdf"));
        assert!(!armed.contains("with_entry"));
        assert_eq!(
            count_occurrences(armed, "VIRTIO_DEVICES.lock()"),
            0,
            "held_binding_queue_armed regained a table hold"
        );
        // The sibling stays single-hold.
        let handoff = read_anchor(HANDOFF);
        let notify = top_fn_body(&handoff, "pub fn armed_notify_for_bdf(");
        assert_eq!(
            count_occurrences(notify, "VIRTIO_DEVICES.lock()"),
            1,
            "armed_notify_for_bdf lost its single hold"
        );
    }

    #[test]
    fn f_1_10_dead_field_removed() {
        let modrs = read_anchor(MODRS);
        assert_eq!(
            count_occurrences(&modrs, "hardware_programmed"),
            0,
            "hardware_programmed survived"
        );
    }

    #[test]
    fn f_1_11_qi_bound_types_out() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let qi = top_fn_body(&intel_vtd, "fn qi_submit_sync(");
        assert!(qi.contains("debug_assert!"));
        assert!(qi.contains("return Err(IommuError::CapacityFull)"));
        assert!(
            qi.contains("QI_QUEUE_ENTRIES"),
            "the queue bound moved"
        );
    }

    #[test]
    fn f_1_12_ivhd_variable_stride() {
        let ivrs = read_anchor(IVRS);
        let entries = top_fn_body(&ivrs, "fn parse_ivhd_device_entries(");
        assert!(!entries.contains("offset += 4"), "fixed stride survived");
        assert!(entries.contains("ivhd_entry_len(bytes, offset)"));
        assert!(entries.contains("offset += entry_len"));
        let len_fn = top_fn_body(&ivrs, "fn ivhd_entry_len(");
        assert!(len_fn.contains("0x40") && len_fn.contains("0x80"));
        assert!(len_fn.contains("0xf0"));
        assert!(len_fn.contains("InvalidIvrs"), "unknown types must refuse");
    }

    #[test]
    fn f_1_13_unmap_drains_by_record() {
        let modrs = read_anchor(MODRS);
        let unmap = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
        assert!(
            !unmap.contains("authority.is_none()"),
            "the authority gate survived on unmap"
            );
            // The drain-by-record contract is named.
            assert!(unmap.contains("drain by record") || unmap.contains("by record"));
        let revoke = fn_body(&modrs, "pub(crate) fn revoke_domain_mappings(");
        assert!(revoke.contains("unmap_iova("), "revoke lost the drain call");
    }

    #[test]
    fn f_1_14_rmrr_reserved_and_regbase_bounded() {
        let dmar = read_anchor(DMAR);
        let rmrr = top_fn_body(&dmar, "fn parse_rmrr(");
        assert!(rmrr.contains("read_u16(bytes, 4)"));
        assert!(rmrr.contains("InvalidDmar"), "rmrr lost the refusal");
        let drhd = top_fn_body(&dmar, "fn parse_drhd(");
        assert!(drhd.contains("flags & 0xFE"), "drhd lost the flag refusal");
        let intel_vtd = read_anchor(INTEL_VTD);
        let map = fn_body(&intel_vtd, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(map.contains("is_address_in_usable_ram"));
    }

    #[test]
    fn f_1_15_window_writes_flush_locally() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let extend = fn_body(&intel_vtd, "fn extend_window(");
        assert!(extend.contains("map_page_no_flush"));
        assert!(extend.contains("invlpg"));
        let amd_map = fn_body(&amd_vi, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(amd_map.contains("map_page_no_flush"));
        assert!(amd_map.contains("invlpg"));
    }

    #[test]
    fn f_1_16_quiesce_bounded_by_table() {
        let modrs = read_anchor(MODRS);
        let quiesce = top_fn_body(&modrs, "pub fn quiesce_msi_route(");
        assert!(quiesce.contains("try_lock"), "the ISR-safe bound read moved");
        assert!(quiesce.contains("entries"), "the index bound moved");
        /* Re-aim (a-class2-corr): F-CLASS-2-2 fused the bound read with
         * the band's owner-generation check inside the same try_lock. */
        /* Re-aim (class2-r2-corr): R-1 — the verdict AND the write run
         * inside the closure; the bound is `route.irte_index >= entries`. */
        assert!(quiesce.contains("route.irte_index >= entries"));
        assert!(quiesce.contains("Some(route.irte_owner_tag)"));
        assert!(quiesce.contains("is_allocated(route.irte_index)"));
        assert!(quiesce.contains("slots.add(route.irte_index as usize * 2)"));
    }

    // ── Notes A-IOMMU-1-1..9: fixed anchors ────────────────────────

    /// A-4 (fixed): `slpt_index` bounds the shift — a ≥64 shift yields
    /// index 0 instead of a panic. A-5 (fixed): the selftest frees the
    /// fixture hpa on every exit. A-6 (fixed): IVHD device-claim loops
    /// bound `device_id` against `AMD_DEVICE_TABLE_ENTRIES`.
    #[test]
    fn notes_a4_a5_a6_fixed() {
        let enc = read_anchor(INTEL_ENC);
        let idx = top_fn_body(&enc, "pub const fn slpt_index(");
        assert!(idx.contains("shift >= 64"), "slpt_index lost the bound");
        let selftest = read_anchor(SELFTEST);
        assert!(selftest.contains("run_roundtrip_body"));
        let rt = top_fn_body(&selftest, "fn run_roundtrip(");
        assert!(rt.contains("PMM.lock().free(hpa, 0)"));
        let amd_vi = read_anchor(AMD_VI);
        assert!(
            amd_vi.contains("AMD_DEVICE_TABLE_ENTRIES"),
            "the device_id bound moved"
        );
        assert!(
            amd_vi.contains(">= AMD_DEVICE_TABLE_ENTRIES"),
            "the skip bound moved"
        );
    }

    // ── Re-aim census: the audit file asserts fixed truth ──────────

    /// The audit lane's buggy-truth needles are re-aimed: the OLD
    /// needles are gone, the FIXED-truth needles stand.
    #[test]
    fn audit_pins_re_aimed() {
        let pins = read_anchor(AUDIT_PINS);
        for stale in [
            "encode_invalidate_iommu_pages(0)",
            "amd_vi::flush_domain(self)?\"",
            "(((cap >> 40) & 0xff) + 1) as u8",
            "145_828",
        ] {
            assert!(!pins.contains(stale), "stale needle survived: {stale}");
        }
        for aimed in [
            "146_500",
            "146_500",
            "unsafe_of(INTEL_VTD), 24",
            "unsafe_of(AMD_VI), 21",
            "a-iommu-corr",
        ] {
            assert!(pins.contains(aimed), "re-aimed needle missing: {aimed}");
        }
    }

    // ── Lane bookkeeping ───────────────────────────────────────────

    /// The corrective report exists, names every finding + note, and
    /// carries the lane fields.
    #[test]
    fn report_present_and_dispositions_landed() {
        let report = read_anchor(REPORT);
        assert!(report.contains("A-IOMMU-1 Corrective"));
        assert!(report.contains("AUDIT-REPORT-IOMMU-1"));
        for n in 1..=16 {
            assert!(
                report.contains(&format!("F-IOMMU-1-{n}")),
                "missing finding {n}"
            );
        }
        for n in 1..=9 {
            assert!(
                report.contains(&format!("A-IOMMU-1-{n}")),
                "missing note {n}"
            );
        }
        for needle in [
            "a-iommu-corr",
            "corr/iommu-1",
            "FIXED",
            "check-abi-freeze",
        ] {
            assert!(report.contains(needle), "report missing {needle}");
        }
    }

    /// The `| a-iommu-corr |` row is the LAST row of `## U-ledger`
    /// under the successor-whitelist shape: only whitelisted lane
    /// families may follow it.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .rfind("| a-iommu-corr |")
            .expect("a-iommu-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/iommu-1",
            "IOMMU-1-CORRECTIVE.md",
            "F-IOMMU-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist: a later lane may append only these
        // families below the row.
        // Successor whitelist: a later lane may append only these
        // families below the row. Re-aim (ai-g17): `| g` joins —
        // the AI-pillar gNN lanes' lowercase family (its rows are
        // `| gNN-*`, a case-distinct family from `| G`).

        const FAMILIES: [&str; 59] /* Re-aim (merge class-rev-1): +1 member */ /* Re-aim (a-class-rev-corr): +1 member */ = [  // Re-aim (u36): +1 member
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
            "| G",
            "| iommu-",
            "| u",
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
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |", "| G25 |",  /* Re-aim (g25) */  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            "| U36 |", "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)  // Re-aim (u36)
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

    "| rev-class-1 |",  // Re-aim (rev-class-1): review lane row admitted at END
    "| a-class-rev-corr |",  // Re-aim (a-class-rev-corr): corrective lane row admitted at END
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
        
            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f))
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t) /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after a-iommu-corr not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "a-iommu-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// kernel/src recount cell after the corrective edits.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // Re-aimed (architect merge): lane-cut 145,828 + cnode-r1 +19 +
        // tcb-r1-corr +86 + the corrective's +489 = merged truth 146,422.
        // Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
                // Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (u35)
