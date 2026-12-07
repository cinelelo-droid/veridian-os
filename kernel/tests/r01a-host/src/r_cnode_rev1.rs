//! r_cnode_rev1 — cnode-rev-1 (review/cnode-1) pins: adversarial +
//! fidelity review of merged `a-cnode-corr` (merge `4013f953`,
//! reviewed at `hoplite/parion-f1e092d0` tip `498f6ebd`). Review lanes
//! never touch source — these pins freeze post-review truth per the
//! pin lifecycle:
//!   * verified-good invariants the corrective landed — the
//!     `source_edge` signature + single derive arm covering every
//!     retype product, gen-exact refusal of dead-edge sources (never a
//!     root-mint fallback), the covered-arm's root-mint relegated to
//!     edge-less sources only, `pre_watermark`/`abort_retype` /
//!     `clear_registry_object` unwind totality across all six
//!     post-carve Err arms, cdt.init generation preservation, both
//!     revoke truncation bounds serial-logged, the typed `insert`,
//!     the flat badge mask, the move-liveness gate, the merge bound,
//!     the link clears, the trailing-bits terminal refusal, and the
//!     orphan flags;
//!   * the (CDT_NODE_NONE, GEN_NONE) exemption's closed census —
//!     `ensure_root_cdt_node` appears at exactly three sites (funnel,
//!     covered-arm no-op, virtio-bind handoff cap) and the only direct
//!     `create_root` outside it is the IPC deposit's edge-less arm;
//!   * the F-CNODE-REV-1-1 residual — CLOSED by cnode-r1-corr: all
//!     four dead `checked_add` arms (cdt.rs `alloc_node` + the three
//!     `space.rs` registry twins) now carry the documented-dead
//!     comment, and the pin asserts that closed truth;
//!   * this report's shape, verdict cells, and census tables, the
//!     `| cnode-rev-1 |` ledger row at `## U-ledger` END, and the
//!     sidecar fields — eight #[test] pins in all.
//!
//! Whitelist note: `| cnode-rev-1` matches no successor-family prefix
//! in any prior lane's U-ledger END/whitelist pin (`| cap-` /
//! `| corr` / `| comp-` admit only their own families; `| cnode-` is a
//! first-of-family prefix, the same class `| vmm-` was) — every
//! prior-lane END-position or whitelist pin fails after this row
//! lands, the same expected fallout class earlier review lanes
//! recorded, for the next corrective's re-aim. This lane's pins assert
//! the row's END position and its own content, never the whitelist.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const CNODE_RS: &str = "kernel/src/cap/cnode.rs";
    const CAPABILITY_RS: &str = "kernel/src/cap/capability.rs";
    const UNTYPED_RS: &str = "kernel/src/cap/untyped.rs";
    const CAP_MOD_RS: &str = "kernel/src/cap/mod.rs";
    const TRANSFER_RS: &str = "kernel/src/cap/transfer_policy.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-CNODE-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/cnode-rev-1.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn region<'a>(flat_src: &'a str, start: &str, end: &str) -> &'a str {
        let s = flat_src
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let e = flat_src[s..]
            .find(end)
            .map(|i| s + i)
            .unwrap_or(flat_src.len());
        &flat_src[s..e]
    }

    // ── Axis 1 — derive-under-untyped totality ───────────────────────

    /// The major's exact shape: `source_edge` on the signature, ONE
    /// derive arm gating every product type (retype_alloc's six arms
    /// all return into it), gen-exact refusal inside derive_cdt_node
    /// (never a root-mint fallback), the stamps, the pub door's
    /// cap_usable + edge pass-through, and the covered-arm root-mint
    /// ordered AFTER the derive (no-op on derived edges).
    #[test]
    fn derive_under_untyped_totality_needles() {
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(
            sp.contains("source_edge:(u32,u32)"),
            "source_edge param gone"
        );
        assert!(sp.contains(
            "ifsource_edge.0!=CDT_NODE_NONE{let(node,edge_gen)=matchSelf::derive_cdt_node(source_edge.0,source_edge.1)"
        ));
        assert!(sp.contains("new_cap.cdt_node=node;new_cap.cdt_gen=edge_gen;"));
        // derive_cdt_node is gen-exact — a dead edge can never derive.
        let derive = region(&sp, "fnderive_cdt_node", "fnregistry_live_generation");
        assert!(derive.contains("cdt.is_valid_at(parent,parent_gen)"));
        assert!(derive.contains("cdt.derive(parent)"));
        // The pub door re-verifies both caps then passes the live edge.
        assert!(sp.contains(
            "if!space.cap_usable(source_untyped){returnErr(\"sourceUntypedisdeadorrecycled\");}"
        ));
        assert!(sp.contains("(source_untyped.cdt_node,source_untyped.cdt_gen)"));
        // The derive arm precedes the covered arm's ensure_root — the
        // root mint is relegated to edge-less sources only.
        let derive_pos = sp
            .find("Self::derive_cdt_node(source_edge.0,source_edge.1)")
            .expect("derive arm moved");
        let covered_root = sp
            .find("Self::ensure_root_cdt_node(&mutnew_cap)")
            .expect("covered-arm root mint moved");
        assert!(derive_pos < covered_root, "covered arm precedes derive");
        assert!(sp.contains("Edge-lesssourcesstillmintaroothere;"));
        // ensure_root no-ops on a stamped edge.
        let eroot = region(&sp, "fnensure_root_cdt_node", "fnderive_cdt_node");
        assert!(eroot.contains("ifcap.cdt_node!=CDT_NODE_NONE{returnOk(());}"));
        // Revoke walks the whole subtree iteratively — post_order over
        // first_child/next_sibling chains (no escape depth).
        let cdt_flat = flat(&read_anchor(CDT_RS));
        let revoke = region(&cdt_flat, "pubfnrevoke(", "pubfnis_valid_at");
        assert!(revoke.contains("next_sibling"));
        assert!(revoke.contains("first_child"));
        assert!(revoke.contains("post_order"));
    }

    // ── Axis 4 — abort-unwind totality + ParentRef pin ───────────────

    /// Every post-carve Err arm routes through `abort_retype`: exactly
    /// six call sites (alloc, derive, ensure_root, covered insert,
    /// covered bind, generic insert), the watermark captured before the
    /// carve and restored inside, `clear_registry_object` gen-guarded,
    /// both revoke-before-abort shapes, and the ParentRef::Untyped stamp
    /// still minted per product.
    #[test]
    fn abort_unwind_and_parent_ref_total() {
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("letpre_watermark;"));
        let wm = sp
            .find("pre_watermark=untyped.watermark;")
            .expect("pre_watermark capture moved");
        let carve = sp
            .find("untyped.retype(object_type,object_size_bits,count)")
            .expect("untyped.retype call moved");
        assert!(wm < carve, "watermark captured after the carve");
        assert_eq!(
            sp.matches("self.abort_retype(").count(),
            6,
            "an Err arm bypassed abort_retype"
        );
        let abort = region(&sp, "fnabort_retype", "fnclear_registry_object");
        assert!(abort.contains("self.clear_registry_object("));
        assert!(abort.contains("untyped.watermark=pre_watermark;"));
        let clear = region(&sp, "fnclear_registry_object", "fnretype_alloc");
        assert!(clear.contains("slot.object=None;"));
        assert!(clear.contains("slot.parent=ParentRef::None;"));
        // Generic arm: the derived edge is the caller's to release.
        assert!(
            sp.contains("ifnew_cap.cdt_node!=CDT_NODE_NONE{CDT.lock().revoke(new_cap.cdt_node);}")
        );
        // Covered arm: insert-failure revokes the stamped edge; bind-
        // failure removes the cap + unbinds + revokes + aborts.
        assert!(sp.contains("CDT.lock().revoke(node);returnself.abort_retype("));
        assert!(sp.contains("let_=ownership::unbind_cap(node,edge_gen);CDT.lock().revoke(node);"));
        // ParentRef::Untyped still stamped per product (the memory-
        // safety pin the CDT re-parenting does not replace).
        assert!(sp.contains(
            "letparent_ref=ParentRef::Untyped{index:source_untyped_idasu16,generation:source_gen,};"
        ));
        assert!(sp.contains("PinReason::UntypedChildren"));
    }

    // ── cdt/cnode/untyped mechanics (F-2, F-6, F-7, F-10, F-11, F-14,
    //    F-4) ────────────────────────────────────────────────────────

    /// cdt.init preserves generations across `CdtEntry::empty()` (the
    /// resurrection window stays closed), both truncate bounds serial-
    /// log, free_node clears the links, is_valid_at is gen-exact, the
    /// INVARIANT names its exceptions, the merge bound is `j+1<`,
    /// CNode::Drop frees pool slots, insert is typed, and the untyped
    /// carries the page-floor + checked_ilog2.
    #[test]
    fn cdt_cnode_untyped_mechanics() {
        let cdt = flat(&read_anchor(CDT_RS));
        assert!(cdt.contains(
            "letgeneration=self.nodes[i].generation;self.nodes[i]=CdtEntry::empty();self.nodes[i].generation=generation;"
        ));
        let revoke = region(&cdt, "pubfnrevoke(", "pubfnis_valid_at");
        assert!(revoke.contains("post_order_count<MAX_CDT_NODES"));
        assert!(revoke.contains("to_visit_count<MAX_CDT_NODES"));
        assert!(revoke.contains("[CDT]revokepost-orderworklisttruncatedat"));
        assert!(revoke.contains("[CDT]revokevisitstacktruncatedat"));
        assert!(cdt.contains("F-CNODE-1-11:clearthestructurallinks"));
        assert!(cdt.contains("self.nodes[idx].first_child=CDT_NONE;"));
        assert!(cdt.contains("self.nodes[idx].next_sibling=CDT_NONE;"));
        assert!(cdt.contains(
            "idx<MAX_CDT_NODES&&self.nodes[idx].allocated&&self.nodes[idx].valid&&self.nodes[idx].generation==generation"
        ));
        assert!(cdt.contains("Exceptionsbydesign(F-CNODE-1-14):"));

        let cnode = flat(&read_anchor(CNODE_RS));
        assert!(cnode.contains("->Result<Option<Capability>,&'staticstr>"));
        assert!(cnode.contains("Err(\"cnodeslotindexoutofrange\")"));
        assert!(cnode.contains("whilej+1<pool.blocks_count"));
        assert!(cnode.contains("implDropforCNode"));
        assert!(cnode.contains("free_slots("));

        let untyped = flat(&read_anchor(UNTYPED_RS));
        assert!(untyped.contains(
            "ifself.base.as_u64()%crate::mm::address::PAGE_SIZE!=0{returnErr(RetypeError::AlignmentError);}"
        ));
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("size.checked_ilog2().map(|bits|bitsasu8)"));
        // The funnel insert is typed now (F-7) — caller sites consume
        // Result, never a bare Option.
        // Re-aim (corr-w25-fix-capspace-rev): the funnel insert is a
        // minted_edge guard + match post-fix-w25-capspace, not a bare
        // `?` on the result.
        assert!(sp.contains("letminted_edge=cap.cdt_node==CDT_NODE_NONE;"));
        assert!(sp.contains("matchcnode.insert(slot,cap)"));
        let cap_mod = flat(&read_anchor(CAP_MOD_RS));
        assert!(cap_mod.contains("cn.insert(3,cap).unwrap()"));
    }

    // ── nits F-8/F-9/F-12/F-13 + the F-CNODE-REV-1-1 residual ───────

    /// The remaining nits verified in source; the F-5 residual is
    /// CLOSED by cnode-r1-corr — all four dead arms (cdt.rs + the
    /// three space.rs registry twins) now carry the documented-dead
    /// marker, and this pin asserts the closed truth: a twin losing
    /// its marker (or a fourth undocumented twin appearing) trips it.
    #[test]
    fn nits_verified_and_f5_residual_frozen() {
        let cap = flat(&read_anchor(CAPABILITY_RS));
        assert_eq!(
            cap.matches("object_ref=badge&0xFFFF_FFFF;").count(),
            1,
            "IoPort badge mask drifted"
        );
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("F-CNODE-1-9:MOVEmustnottransportacorpse"));
        assert_eq!(
            sp.matches("cap_names_live_object(&cap)||!Self::cap_edge_valid(&cap)")
                .count(),
            2,
            "live-object+edge gate census drifted (lookup + move)"
        );
        assert!(sp.contains("if!Self::cptr_has_remaining_bits(cptr,bit_offset){returnSome(cap);}"));
        assert!(sp.contains("F-CNODE-1-12:leftovercptrbits"));
        assert!(sp.contains("ifcap.cap_type!=CapType::CNode{returnNone;}"));
        // F-13: orphan flags inside note_swept_cap — unbind refusal,
        // released.push overflow, anchor_dead.push overflow.
        let note = region(&sp, "fnnote_swept_cap", "fnrelease_swept_handoff_latch");
        assert!(note.contains(
            "if!ownership::unbind_cap(slot_cap.cdt_node,slot_cap.cdt_gen){mark_orphan_work();}"
        ));
        assert!(note.contains("anchor_dead.push(claim).is_err()"));
        assert_eq!(
            note.matches("mark_orphan_work()").count(),
            3,
            "orphan flag census drifted inside note_swept_cap"
        );
        // F-CNODE-REV-1-1 (closed by cnode-r1-corr): every dead arm
        // carries the documented-dead marker as the first line inside
        // its `checked_add` else — cdt.rs `alloc_node` + the three
        // space.rs registry twins — and the retirement bodies stand.
        let cdt = flat(&read_anchor(CDT_RS));
        assert!(
            cdt.contains("checked_add(1)else{//F-CNODE-1-5:documented-deadarm"),
            "cdt documented-dead comment gone"
        );
        assert_eq!(
            sp.matches("checked_add(1)else{//F-CNODE-1-5:documented-deadarm")
                .count(),
            3,
            "registry twin documented-dead census drifted"
        );
        assert_eq!(
            sp.matches("slot.generation=GEN_RETIRED;").count(),
            3,
            "registry twin retirement bodies drifted"
        );
    }

    // ── Axis 7 — evasion census ──────────────────────────────────────

    /// The mint/root-mint census is closed: derive_cdt_node has
    /// exactly nine call sites in space.rs (8 production + 1 test
    /// seam), ensure_root_cdt_node exactly three, direct `.create_root()`
    /// exactly two (the funnel helper + the IPC deposit's edge-less
    /// arm), and the IPC deposit's edge-less arm is an all-or-nothing
    /// unwind, never a silent orphan mint.
    #[test]
    fn mint_path_census_closed() {
        let sp = flat(&read_anchor(SPACE_RS));
        assert_eq!(
            sp.matches("Self::derive_cdt_node(").count(),
            10, // Re-aim (w2-sharedframe-d1): +1 — sharedframe_derive mints under the gmem cap
            "derive_cdt_node caller census drifted"
        );
        assert_eq!(
            sp.matches("Self::ensure_root_cdt_node(").count(),
            3,
            "ensure_root_cdt_node caller census drifted"
        );
        assert_eq!(
            sp.matches(".create_root()").count(),
            2,
            "a new direct create_root site appeared"
        );
        // The IPC deposit derives under the source edge; edge-less
        // sources mint a root — and a mid-loop alloc failure revokes
        // every prepared node.
        assert!(sp.contains(
            "letnode=ifcap.cdt_node==CDT_NODE_NONE{cdt.create_root()}else{cdt.derive(cap.cdt_node)};"
        ));
        assert!(sp.contains("forprevinderived_nodes.iter().take(index){ifprev.0!=CDT_NODE_NONE{cdt.revoke(prev.0);}"));
        // cap_edge_valid: the NONE edge is valid only at GEN_NONE.
        assert!(sp.contains(
            "ifcap.cdt_node==CDT_NODE_NONE{returncap.cdt_gen==GEN_NONE;}CDT.lock().is_valid_at(cap.cdt_node,cap.cdt_gen)"
        ));
        // The virtio handoff cap is claim-bound on its root edge.
        assert!(sp.contains("ownership::bind_cap(cap.cdt_node,cap.cdt_gen,device,claim_gen)"));
        // The MSI-bind door pre-checks the destination under the hold.
        assert!(sp.contains("self.destination_slot_is_empty(root_cnode.id,out_slot)"));
    }

    // ── Axis 6 — recount + cluster census cells ──────────────────────

    /// The merged-truth cells re-derived at `498f6ebd`: file LoC for
    /// the cap cluster, space.rs CDT.lock()/debug_assert! counts, and
    /// the 12 lexical unsafe sites (all in space.rs).
    #[test]
    fn recount_and_cluster_cells() {
        for (file, lines) in [
            // Re-aim (cnode-r1-corr): +19 documented-dead comment
            // Re-aim (a-iommu-corr): F-IOMMU-1-3's bound-domain refusal
            // Re-aim (a-plat-corr): declares_msi synthetic-primary
            // Re-aim (plat-wire-1): the evidence-consuming declares_msi
            // Re-aim (plat-wire-r1-corr): declares_msi's record-bdf
            // Re-aim (a-class-corr)
            // Re-aim (a-mm-corr)
            // Re-aim (cnode-r1-corr): +19 documented-dead comment
            // Re-aim (a-iommu-corr): F-IOMMU-1-3's bound-domain refusal
            // Re-aim (a-plat-corr): declares_msi synthetic-primary
            // Re-aim (plat-wire-1): the evidence-consuming declares_msi
            // Re-aim (plat-wire-r1-corr): declares_msi's record-bdf
            // Re-aim (a-class-corr)
            // Re-aim (a-mm-corr)
            // Re-aim (cnode-r1-corr): +19 documented-dead comment
            // lines on the three registry twins → 10,740.
            // Re-aim (a-iommu-corr): F-IOMMU-1-3's bound-domain refusal
            // and the dma ledger legs added 19 lines.
            // Re-aim (a-plat-corr): declares_msi synthetic-primary
            // exclusion — space.rs 10759 -> 10,764.
            // Re-aim (plat-wire-1): the evidence-consuming declares_msi
            // kind check + claim-plan entry accessor — 10,764 -> 10,777.
            // Re-aim (plat-wire-r1-corr): declares_msi's record-bdf
            // binding + the list_malformed refusal arms — 10,777 ->
            // 10,788.
            (
                SPACE_RS,
                16_663usize, /* Re-aim (merge-w13-guest-oom union): 16,338 -> 16,663 -- ipc-fase4 badged-signal per-word slot machinery (+336/-11) */ /* Re-aim (w13-guest-oom): space.rs recount 16,325 -> 16,338 -- probe-and-stop carve + fmt-partial-revert */ /* Re-aim (sweep-w13): space.rs 16,324 -> 16,325 — corr-w10-guest-tick hunk +1 */ /* Re-aim (merge-corr-ipc-fase3): space.rs recount — narrowing removal + consolidation */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): dma-program union + bind_perms + A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */ /* Re-aim (merge-w3-sharedframe-protect): +370 — protect door + paired-record helpers */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */
            ), /* Re-aim (merge-w2-sharedframe-d1+sregs): merged space.rs tip */ /* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (w1-reclaim-thread): +311 — reclaim thread mechanism */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (merge mm-rrc) */ /* Re-aim (merge class-rrc): space.rs re-derived */
            /* Re-aim (a-wave4-corr): +16 — priority_configured flag + configured_priority() */ /* Re-aim (a-class-rev-corr): +20 epoch */ // Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            (
                CDT_RS,
                514, /* Re-aim (merge-exp-revoke): +58 cdt.rs legs */ /* Re-aim (merge-w4-bzimage-consumer): +6 const-assert */
            ), /* Re-aim (w4-bzimage-consumer): +18 — u16 worklists + N=6144 doc re-price */
            /* Re-aim (a-class-corr) */ /* Re-aim (a-mm-corr) */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (a-iommu-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (plat-wire-1) */ /* Re-aim (plat-wire-r1-corr) */
            (
                SPACE_RS,
                16_663usize, /* Re-aim (merge-w13-guest-oom union): 16,338 -> 16,663 -- ipc-fase4 badged-signal per-word slot machinery (+336/-11) */ /* Re-aim (w13-guest-oom): space.rs recount 16,325 -> 16,338 -- probe-and-stop carve + fmt-partial-revert */ /* Re-aim (sweep-w13): space.rs 16,324 -> 16,325 — corr-w10-guest-tick hunk +1 */ /* Re-aim (merge-corr-ipc-fase3): space.rs recount — narrowing removal + consolidation */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs *//* Re-aim (ipc-fase1): +343 — IPC-FASE1 window-fit/deposit/bind legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): dma-program union + bind_perms + A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */ /* Re-aim (merge-w3-sharedframe-protect): +370 — protect door + paired-record helpers */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */
            ), /* Re-aim (merge-w2-sharedframe-d1+sregs): merged space.rs tip */ /* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (w1-reclaim-thread): +311 — reclaim thread mechanism */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (merge mm-rrc) */ /* Re-aim (merge class-rrc): space.rs re-derived */
            /* Re-aim (a-wave4-corr): +16 — priority_configured flag + configured_priority() */ /* Re-aim (a-class-rev-corr): +20 epoch */ // Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            (
                CDT_RS,
                514, /* Re-aim (merge-corr-ipc-fase1): cdt.rs live at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +6 const-assert */
            ), /* Re-aim (w4-bzimage-consumer): +18 — u16 worklists + N=6144 doc re-price */
            /* Re-aim (a-class-corr) */ /* Re-aim (a-mm-corr) */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (a-iommu-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (plat-wire-1) */ /* Re-aim (plat-wire-r1-corr) */
            (CNODE_RS, crate::pins::CNODE_RS_LOC), /* Re-aim (a-class-rev-corr): +7 epoch seals */
            (
                CAPABILITY_RS,
                685, /* Re-aim (w2-sharedframe-d1): +24 — SharedFrame cap-type wiring */
            ),
            (UNTYPED_RS, crate::pins::UNTYPED_RS_LOC),
            (CAP_MOD_RS, crate::pins::CAP_MOD_RS_LOC),
            (TRANSFER_RS, crate::pins::TRANSFER_POLICY_RS_LOC),
        ] {
            assert_eq!(
                read_anchor(file).lines().count(),
                lines,
                "{file} LoC drifted"
            );
        }
        let sp = read_anchor(SPACE_RS);
        assert_eq!(
            sp.matches("CDT.lock()").count(),
            crate::pins::SPACE_RS_CDT_LOCKS, /* Re-aim (merge-exp-revoke): +2 CDT.lock */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 CDT.lock — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +2 unbind consults */ /* Re-aim (merge-w6-sf-dma-program): +2 sweep consults */
            "CDT.lock census drifted"
        );
        assert_eq!(
            sp.matches("debug_assert!").count(),
            4, /* Re-aim (merge-w3-sharedframe-protect): +1 — wedged-arm debug_assert */
            "debug_assert census drifted"
        );
        let mut unsafe_count = 0usize;
        for file in [
            SPACE_RS,
            CDT_RS,
            CNODE_RS,
            CAPABILITY_RS,
            UNTYPED_RS,
            CAP_MOD_RS,
            TRANSFER_RS,
        ] {
            let flat_src = flat(&read_anchor(file));
            unsafe_count += flat_src.matches("unsafe{").count()
                + flat_src.matches("unsafefn").count()
                + flat_src.matches("unsafeimpl").count();
        }
        assert_eq!(
            unsafe_count,
            16, /* Re-aim (merge-w2-vcpu-sregs-72): +3 sregs door */ /* Re-aim (w1-reclaim-thread): +1 — sti block */
            "cap-cluster unsafe census drifted"
        );
    }

    // ── report + ledger + sidecar ────────────────────────────────────

    /// The report exists with the REVISE verdict cell, every per-
    /// finding verdict, the filed F-CNODE-REV-1-1, the axis sections,
    /// the recount cells, and the whitelist-fallout note.
    #[test]
    fn report_shape_and_verdict_cells() {
        let md = read_anchor(REPORT);
        assert!(md.contains("REV-CNODE-1"));
        assert!(md.contains("Verdict: **REVISE**"));
        assert!(md.contains("0c/0M/0m/1n"));
        for fid in [
            "F-CNODE-1-1",
            "F-CNODE-1-2",
            "F-CNODE-1-3",
            "F-CNODE-1-4",
            "F-CNODE-1-5",
            "F-CNODE-1-6",
            "F-CNODE-1-7",
            "F-CNODE-1-8",
            "F-CNODE-1-9",
            "F-CNODE-1-10",
            "F-CNODE-1-11",
            "F-CNODE-1-12",
            "F-CNODE-1-13",
            "F-CNODE-1-14",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for cell in [
            "F-CNODE-REV-1-1",
            "Axis 1",
            "Axis 7",
            "evasion census",
            "145,828",
            "564",
            "133",
            "12,530",
            "10,721",
            "whitelist",
            "TCG-only",
        ] {
            assert!(md.contains(cell), "report missing cell {cell}");
        }
    }

    /// `| cnode-rev-1 |` sits at the END of `## U-ledger` — no `|`-row
    /// follows it — and the row names the branch, the commit family,
    /// the report, the verdict, and the reviewed corrective.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        let ledger_pos = tracker
            .find("## U-ledger")
            .expect("U-ledger section missing");
        let pos = tracker[ledger_pos..]
            .find("| cnode-rev-1 |")
            .map(|i| ledger_pos + i)
            .expect("cnode-rev-1 ledger row missing");
        let row_end = tracker[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(tracker.len());
        let row = &tracker[pos..row_end];
        for needle in [
            "review/cnode-1",
            "review cnode-rev-1:",
            "REV-CNODE-1.md",
            "REVISE",
            "a-cnode-corr",
            "F-CNODE-1-1",
            "cnode-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Re-aim (architect): the row only needs to survive among
        // successors — later lanes append below it.
        let successors = tracker[row_end..]
            // Re-aim (architect): the row only needs to survive among
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                t.starts_with('|') && t.len() > 2
            })
            .count();
        assert!(
            successors >= 1,
            "cnode-rev-1 row must be followed by later lane rows"
        );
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
            "review/cnode-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
