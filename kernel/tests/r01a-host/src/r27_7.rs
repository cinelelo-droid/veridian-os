//! Phase 27.7 lane (p27/h-residuals) — residuals-sweep pins.
//!
//! The Carries table dispositions this step works:
//!   - 26-rev F-4: the `handed_off` latch releases only at sweep time
//!     (`note_swept_cap`), so a claim edge killed out-of-subtree by
//!     `kill_claim_edges` leaves its latch set until the flagged next
//!     pass — a bounded, fail-closed window (re-claim never consults the
//!     latch; only `SYS_VIRTIO_BIND` sees a transient `AlreadyHandedOff`).
//!   - 26-rev F-5: `spawn_unwind` tears down every minted object on a
//!     post-mint abort in `spawn_driver_domain` — pinned leg by leg, plus
//!     a coverage pin that no post-`vspace_create` `return false` skips it.
//!   - REVIEW-25 F-14: first-fault-per-domain is the deliberate bound —
//!     the log keeps the post-mortem record, `fault_count` keeps the total.
//!   - REVIEW-25 F-15: the fault drain is bounded at 8 records/pass; the
//!     truncation marker (`stats.deferred` + PPF held set) exists.
//!   - REVIEW-25 F-16: `intel_caps::probe` clamps `did_width` to the
//!     16-bit CE field — ND=7 can no longer describe 18 bits.
//!   - REVIEW-25 F-17: the §5.1 boundary is documented — the gated path
//!     is the claim-domain attach (`attach_gate_program_irte`); the
//!     manager-level `attach_and_program_device` serves only the G3
//!     boot selftest (documented §5.2 exception).
//!   - REVIEW-25 F-18: `assign_device` refuses a live attached→attached
//!     re-point — only park/unpark/idempotent re-keys are legal, so a
//!     move must detach (quiesce) first.
//!   - REVIEW-25 F-12: verified — `iec_invalidate_irte` follows every
//!     IRTE write (program and unprogram), pinned in order.

#[cfg(test)]
mod tests {
    use crate::intel_caps::probe;
    use crate::intel_encoding::FSTS_PPF;
    use crate::iommu_fault::{FAULT_DRAIN_PASS_BUDGET, drain_order, fsts_ack_mask};
    use crate::source_pins::read_anchor;

    /// Slice from `sig`'s occurrence to the next item boundary — the
    /// smallest superset of one function's body. Pins then assert token
    /// presence INSIDE the named function (a whole-file contains check
    /// cannot say where a token lives).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// F-4 (26-rev): the latch-release window is a *deferred* release,
    /// not a leak — `kill_claim_edges` only kills edges and flags the
    /// next orphan pass; the latch falls when that pass sweeps the
    /// corpse through `note_swept_cap`. The pin names the window and
    /// its bound: re-claim is unaffected (the claim mint marks but never
    /// reads the latch), the only consumer is `SYS_VIRTIO_BIND`'s
    /// `mint_device_capability` (fail-closed `AlreadyHandedOff`).
    #[test]
    fn f4_latch_release_is_sweep_only_and_the_window_is_bounded() {
        let space = read_anchor("kernel/src/cap/space.rs");
        let handoff = read_anchor("kernel/src/virtio/handoff.rs");

        // Single release site — inside the corpse sweep only.
        assert_eq!(
            space.matches("Self::release_swept_handoff_latch(").count(),
            1,
            "the latch must release at exactly one site (the sweep)"
        );
        let note = fn_body(&space, "fn note_swept_cap(");
        assert!(
            note.contains("Self::release_swept_handoff_latch(slot_cap);"),
            "release lives in note_swept_cap — sweep time"
        );

        // The edge-kill path kills + unbinds + flags the follow-up pass
        // — and releases NO latch inline (the deferred window).
        let kill = fn_body(&space, "fn kill_claim_edges(");
        for needle in [
            "cdt.revoke(node);",
            "mark_orphan_work();",
            "ownership::unbind_cap(node, edge_gen)",
            "unbind_irq_lines_for_claim(",
        ] {
            assert!(kill.contains(needle), "kill_claim_edges missing {needle}");
        }
        assert!(
            !kill.contains("release_swept_handoff_latch")
                && !kill.contains("release_handed_off"),
            "kill_claim_edges must not release the latch inline — the \
             release waits for the flagged sweep"
        );

        // resolve_swept_claims is where anchor-death reaches the kill.
        let resolve = fn_body(&space, "fn resolve_swept_claims(");
        assert!(resolve.contains("Self::kill_claim_edges(&device, claim_gen);"));

        // The claim mint marks the latch but never consults it — a
        // re-claim during the window mints cleanly; only the legacy
        // SYS_VIRTIO_BIND mint reads `handed_off`.
        let mint = fn_body(&space, "fn claim_handle_installed(");
        assert!(mint.contains("mark_handed_off(index);"));
        assert!(
            !mint.contains("handed_off,") && !mint.contains(".handed_off"),
            "claim install must not consult the latch"
        );
        assert!(
            handoff.contains("if entry.handed_off"),
            "the mint-once refusal (SYS_VIRTIO_BIND) is the window's only consumer"
        );
    }

    /// F-5 (26-rev) + F-3 (27-rev): `spawn_unwind` rolls back every
    /// object a failed spawn minted — anchors (releasing claims), the
    /// sync-notification pair, the service mint set (endpoint /
    /// provider_tcb / client_endpoint) AND the notification triple
    /// (req/rsp/irq — an orphaned notif wedges the respawn at its
    /// `retype_notification`), stage frames (reclaim's unmap-then-free
    /// clears the child VSpace PTEs), the bound thread (`tcb_delete`
    /// once `tcb_create` ran), and the child root CNode cap (CDT
    /// cascade). The residual 28.7/DQ-28-4 narrowed to the pre-bind
    /// window: a VSpace is phys-addressed (no cap, no destroy verb), so
    /// only a spawn failing at `tcb_create`/`tcb_configure` — before the
    /// bind — still orphans one; post-bind aborts reclaim it through
    /// SYS_TCB_DELETE's last-binder teardown, and the TCB object's
    /// SchedulerManaged pin is now conditional on a live binding.
    #[test]
    fn f5_spawn_unwind_covers_every_post_mint_abort() {
        let src = read_anchor("init/src/loader.rs");
        let unwind = fn_body(&src, "fn spawn_unwind(");
        for needle in [
            "cnode_revoke(spec.anchor_base + j as u64)",
            "cnode_revoke(sync.init_i2d_slot)",
            "cnode_revoke(sync.init_d2i_slot)",
            "cnode_revoke(svc.endpoint_slot)",
            "cnode_revoke(svc.provider_tcb_slot)",
            "cnode_revoke(svc.client_endpoint_slot)",
            "cnode_revoke(svc.req_notif_slot)",
            "cnode_revoke(svc.rsp_notif_slot)",
            "cnode_revoke(svc.irq_notif_slot)",
            "spec.stage_span.base..stage_hi",
            "tcb_delete(spec.tcb_slot)",
            "cnode_revoke(spec.tcb_slot)",
            "cnode_revoke(spec.cnode_slot)",
        ] {
            assert!(unwind.contains(needle), "spawn_unwind missing leg {needle}");
        }
        // tcb_delete only runs after tcb_create bound a thread.
        assert!(
            unwind.contains("if tcb_created"),
            "tcb_delete must be gated on a bound thread"
        );

        // Coverage pin: inside spawn_driver_domain, every `return false`
        // after `vspace_create` ran must be preceded by spawn_unwind —
        // except the vspace_create failure itself (nothing minted yet).
        let spawn = fn_body(&src, "fn spawn_driver_domain(");
        let mint = spawn
            .find("let vspace_phys = vspace_create();")
            .expect("vspace_create mint site");
        let post = &spawn[mint..];
        let lines: Vec<&str> = post.lines().collect();
        let mut skipped_first = false;
        let mut aborts = 0usize;
        for (i, line) in lines.iter().enumerate() {
            if !line.contains("return false") {
                continue;
            }
            if !skipped_first {
                // The vspace_create failure arm — first abort after the
                // call site — legitimately has nothing to unwind.
                skipped_first = true;
                continue;
            }
            let window = lines[i.saturating_sub(8)..i].join("\n");
            assert!(
                window.contains("spawn_unwind("),
                "unwound-missing abort near: {line}"
            );
            aborts += 1;
        }
        assert!(aborts >= 10, "expected every post-mint abort wired");
    }

    /// F-14 (REVIEW-25): per-domain first-fault dedupe is deliberate —
    /// the log keeps the post-mortem record, `fault_count` keeps the
    /// running total, and the drain-side per-domain budget marks the
    /// rest (`stats.marked`). Post-mortem consumers see record + count.
    #[test]
    fn f14_first_fault_per_domain_is_the_documented_bound() {
        let src = read_anchor("kernel/src/cap/space.rs");
        let f = fn_body(&src, "fn dma_domain_process_fault(");
        assert!(
            f.contains("domain.fault_log.is_empty()"),
            "first-fault-per-domain record gate"
        );
        assert!(
            f.contains("domain.fault_count.saturating_add(1)"),
            "unrecorded faults still bump the domain's count"
        );
    }

    /// F-15 (REVIEW-25): the drain storm surface is bounded —
    /// `FAULT_DRAIN_PASS_BUDGET` caps records per pass at 8, `drain_order`
    /// is capacity-bounded to it, `stats.deferred` marks the truncation,
    /// and `fsts_ack_mask` keeps PPF set while residue remains (the
    /// hardware itself re-arms the next pass). `did=None` records take
    /// the `Global(NoDomain)` invalidate per record — bounded by the
    /// same budget.
    #[test]
    fn f15_drain_storm_is_bounded_and_marked() {
        let fault = read_anchor("kernel/src/iommu/fault.rs");
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let invscope = read_anchor("kernel/src/iommu/intel_invscope.rs");

        assert_eq!(FAULT_DRAIN_PASS_BUDGET, 8, "pass budget constant moved");
        assert!(fault.contains("FAULT_DRAIN_PASS_BUDGET: usize = 8"));
        assert!(
            // Re-aim (a-iommu-corr): the u16 widen typed the pending
            // set u16 — the bound itself is unchanged.
            fault.contains("Vec<u16, FAULT_DRAIN_PASS_BUDGET>"),
            "drain_order is capacity-bounded by the budget"
        );
        assert!(
            vtd.contains("stats.deferred = pending.len().saturating_sub(order.len())"),
            "the truncation marker — records beyond the pass budget"
        );
        assert!(
            invscope.contains("GlobalScopeReason::NoDomain"),
            "did=None records take the named global-scope invalidate"
        );
        assert!(
            vtd.contains("fault_scoped_invalidate(&regs, &caps, unit.tables.intel_invq, did)"),
            "the per-record invalidate inside the bounded drain loop"
        );

        // Behavioral legs on the pure fault-policy core.
        let pending: [u16; 16] = core::array::from_fn(|i| i as u16);
        assert_eq!(
            drain_order(0, 16, &pending).len(),
            FAULT_DRAIN_PASS_BUDGET,
            "a 16-pending pass drains at most the budget"
        );
        // pending_remain=true → PPF never acked (residue re-arms the
        // next pass); false → PPF is cleared.
        assert_eq!(fsts_ack_mask(FSTS_PPF, true) & FSTS_PPF, 0);
        assert_eq!(fsts_ack_mask(FSTS_PPF, false) & FSTS_PPF, FSTS_PPF);
    }

    /// F-16 (REVIEW-25): ND=7 advertises an 18-bit DID width but the
    /// context-entry DID field is 16 bits — `probe` clamps the recorded
    /// width to the CE bound (25.13a already clamped `did_max` at
    /// 0xffff). A probed unit can never describe a DID space the
    /// hardware cannot carry.
    #[test]
    fn f16_probe_clamps_did_width_to_the_ce_field() {
        // CAP word: ND=7 (18-bit width claim), SAGAW 48-bit (AW=2),
        // MGAW=48, FRO=0x22, NFR-1=0 — a legal, probe-able unit.
        let cap_nd7: u64 = 7 | (0b0_0100 << 8) | (47 << 16) | (0x22 << 24);
        let unit = probe(cap_nd7, 0).expect("ND=7 unit must still probe");
        assert_eq!(unit.caps.did_width, 16, "did_width clamped to the CE field");
        assert_eq!(unit.caps.did_max, 0xffff);
        assert!(unit.did_supported(0xffff));

        let caps_src = read_anchor("kernel/src/iommu/intel_caps.rs");
        let probe_fn = fn_body(&caps_src, "pub const fn probe(");
        assert!(
            probe_fn.contains("caps.did_width > 16") && probe_fn.contains("caps.did_width = 16"),
            "the probe-side clamp must exist"
        );
    }

    /// F-17 (REVIEW-25): the §5.1 boundary is documented — the gated
    /// attach is the claim-domain path; the manager-level
    /// `attach_and_program_device` carries the documented bypass note
    /// for the G3 boot selftest (the §5.2 exception).
    #[test]
    fn f17_attach_boundary_is_documented_and_the_gate_is_the_claim_path() {
        let mod_src = read_anchor("kernel/src/iommu/mod.rs");
        let attach = fn_body(&mod_src, "pub fn attach_and_program_device(");
        assert!(
            attach.contains("§5.1") || attach.contains("5.1"),
            "the attach fn documents the §5.1 boundary"
        );
        // The real §5.1 gate lives on the claim-domain path: verdict +
        // unwind inside the cap layer.
        let space = read_anchor("kernel/src/cap/space.rs");
        let gated = fn_body(&space, "fn dma_domain_attach_device(");
        assert!(
            gated.contains("attach_gate_program_irte"),
            "the claim-domain attach runs the §5.1 gate"
        );
        let gate = fn_body(&mod_src, "pub fn attach_gate_program_irte(");
        for needle in [
            "attach_verdict(sid)",
            "unprogram_device_irte(&mut manager, unit_index, bdf)",
        ] {
            assert!(gate.contains(needle), "§5.1 gate missing {needle}");
        }
    }

    /// F-18 (REVIEW-25): `assign_device` no longer silently re-points a
    /// live record — only same-domain refresh, unpark-from-blocked, and
    /// park-into-blocked re-keys are legal; the blocked re-point is
    /// legal BECAUSE detach quiesces first (the pin also locks detach's
    /// order: unprogram before the record moves).
    #[test]
    fn f18_assign_device_refuses_unquiesced_repoint() {
        let mod_src = read_anchor("kernel/src/iommu/mod.rs");
        let assign = fn_body(&mod_src, "fn assign_device(");
        for needle in [
            "let blocked = self.blocked_domain;",
            "legal_repoint",
            "Some(assignment.domain) == blocked",
            "Some(domain) == blocked",
            "Err(IommuError::UnsafeToEnable)",
        ] {
            assert!(assign.contains(needle), "assign_device missing {needle}");
        }
        // The detach leg quiesces hardware BEFORE the bookkeeping move.
        // 34.1: the sequence lives on `IommuManager::detach_and_deprogram`
        // — `detach_and_deprogram_device` delegates to it.
        let detach = fn_body(&mod_src, "fn detach_and_deprogram(&mut self,");
        // iommu-r1-corr: the call carries `preserve_irte=false` — a real
        // detach always drops the IRTE (no lease on this arm).
        let unprogram = detach
            .find("unprogram_device_context(&mut *self, domain, bdf, false)")
            .expect("detach must unprogram the context");
        let repoint = detach
            .find("set_blocked_domain(bdf)")
            .expect("detach must re-point into blocked");
        assert!(
            unprogram < repoint,
            "quiesce must run before the assignment re-point"
        );
    }

    /// F-12 (REVIEW-25, verified closed by 26.9c): every IRTE mutation
    /// is followed by an IEC invalidation — program writes hi-then-lo
    /// with a SeqCst fence then IEC; unprogram clears then IECs before
    /// the sid record is dropped.
    #[test]
    fn f12_every_irte_write_is_iec_invalidated() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");

        let program = fn_body(&vtd, "pub fn program_device_irte(");
        let write = program.find("write_volatile").expect("IRTE writes");
        let fence_pos = program
            .find("fence(Ordering::SeqCst)")
            .expect("fence after writes");
        let iec = program
            .find("iec_invalidate_irte(manager, unit_index, index as u16)")
            .expect("IEC after IRTE program");
        assert!(write < fence_pos && fence_pos < iec, "program order: write → fence → IEC");

        let unprogram = fn_body(&vtd, "pub(crate) fn unprogram_device_irte(");
        let iec2 = unprogram
            .find("iec_invalidate_irte(manager, unit_index, index as u16)")
            .expect("IEC after IRTE clear");
        let forget = unprogram
            .find("forget_sid(sid)")
            .expect("sid record drop");
        assert!(iec2 < forget, "unprogram order: IEC → forget sid");
    }
}
