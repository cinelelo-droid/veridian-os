//! Phase 35.4 (p35/4-dispositions) — ratified dispositions + lane
//! hygiene. No new kernel semantics; every pin is source-structural —
//! if one breaks, the record the disposition reads has moved and the
//! verdict must be re-argued.
//!
//!   n-34-2 → dispositioned: the held-binding drain IS the documented
//!       answer to the in-flight-DMA residual — bounded poll +
//!       fault-probe + refuse-where-unprovable. The posted-write
//!       window a VT-d context invalidation cannot fence stays
//!       documented-unfenceable, recorded at the `drain_held_binding`
//!       doc comment and the probe leg — observed, never claimed
//!       fenced.
//!   DQ-35-4(a) fixture posture → recorded: the live-binding fixture
//!       is the revoke-and-re-claim choreo on the existing `ptvblk`
//!       profile flag — gen-1 drives the PHASE4-held binding live via
//!       the claim's working handle, the anchor sweep kills the claim
//!       while the binding stays live, gen-2 re-claims + re-mints +
//!       attaches (the drain leg). No new feature flag, no staged
//!       boot posture — staging details dispositioned in-file.
//!   Source-1 budget re-check → DQ-34-5(a) stands: the grown gen-2
//!       arc re-mints frame caps 116/117 by `cnode_copy` — cap-space
//!       edits, not untyped draws — and the domain cap is a
//!       kernel-side registry mint (never retypeable). Zero new
//!       source-1 draws; the r35-3 logs' exhaustion ledger is
//!       byte-identical to the 34.4 baseline.
//!   Minors absorbed (35.3's own flags): the gen-2 frame re-mint
//!       ordering fix and the `vblk_arc_settle` quiesce settle (the
//!       cspace-destroy gate refuses non-Quiesced domains) are pinned
//!       as landed structure.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const LOADER: &str = "init/src/loader.rs";
    // Re-aim (wave-a-c4): the pt choreo thread moved to bootcheck.
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    /// Slice one function's span out of the NON-flat source: from
    /// `fn name` to the next function declaration of any common form
    /// (top-level or impl-indented).
    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let at = pos(src, &format!("fn {name}"));
        let tail = &src[at..];
        let mut end = tail.len();
        for term in [
            "\nfn ",
            "\npub fn ",
            "\nunsafe fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
        ] {
            if let Some(p) = tail[1..].find(term) {
                end = end.min(p + 1);
            }
        }
        &tail[..end]
    }

    // ── (i) n-34-2: the drain is the documented answer ──────────────

    /// The disposition is recorded where it stays real: the
    /// `drain_held_binding` doc comment names n-34-2 and carries the
    /// unfenceable posture verbatim — the bounded poll + probe
    /// observes the posted-write window, never claims it fenced.
    #[test]
    fn drain_doc_records_the_unfenceable_posted_write_window() {
        let src = read_anchor(IOMMU);
        let flat = flat(&src);
        let doc = pos(&flat, "fndrain_held_binding(");
        let head = &flat[..doc];
        assert!(
            head.contains("n-34-2posted-writewindowstaysdocumented-unfenceable"),
            "the drain's doc comment names the n-34-2 residual"
        );
        assert!(
            head.contains("neverclaimsitfenced"),
            "the posture is documented-unfenceable, not a fence claim"
        );
        // The probe leg's own comment carries the same honesty.
        assert!(
            flat.contains("window'shonestread—observed,neverclaimedfenced"),
            "the probe leg records observed-not-fenced at the poll site"
        );
    }

    /// The n-34-2 posture in code: the poll is BOUNDED (a fixed 4M
    /// iteration budget, not a wait-for-completion), the observation
    /// is journaled (`observed=`/`records=`), and the closing
    /// `drain_faults` rides the caller's own CAP_SPACE hold — the
    /// lock-order precedent, never a second take.
    #[test]
    fn probe_is_bounded_and_reports_observed_under_the_callers_hold() {
        let src = read_anchor(IOMMU);
        let body = fn_body(&src, "drain_held_binding");
        assert!(
            body.contains("for _ in 0..4_000_000u32"),
            "the fault-probe poll is bounded — n-34-2's honest read"
        );
        assert!(
            body.contains("observed={}") && body.contains("records={}"),
            "[P35-PROBE] journals what was observed, not a fence claim"
        );
        assert!(
            body.contains("self.drain_faults(space)"),
            "the closing drain rides the caller's CAP_SPACE hold"
        );
        assert!(
            body.contains("self.nonzero_fault_snapshot(Some(requester))"),
            "the probe's observation point is the requester-scoped snapshot (m-35-1)"
        );
    }

    /// Refuse-where-unprovable: an armed queue without its doorbell
    /// surface, and an armed queue on a build without the probe
    /// machinery, both refuse `UnsafeToEnable` BEFORE the disarm leg
    /// — the P34-R2 typed refusal, side-effect-free.
    #[test]
    fn drain_refuses_unprovable_bindings_before_any_leg() {
        let src = read_anchor(IOMMU);
        let body = fn_body(&src, "drain_held_binding");
        // Program arm: armed-without-notify refuses.
        let no_notify = pos(
            body,
            "Some((_bar, None, _, _)) => return Err(IommuError::UnsafeToEnable),",
        );
        // No-probe build arm: any armed entry refuses.
        let no_probe = pos(
            body,
            "if armed.is_some() {\n                return Err(IommuError::UnsafeToEnable);",
        );
        let disarm = pos(body, "let disarmed =");
        assert!(
            no_notify < disarm && no_probe < disarm,
            "both unprovable arms refuse before the first irreversible leg"
        );
        // And the armed-without-mappings case still drains (mappings
        // alone are provable — revoke + post-walk proof).
        assert!(
            body.contains("if armed.is_none() && !has_mappings"),
            "the idle delegate keeps the release lattice's own case"
        );
    }

    /// The probe's failure posture is the honest one: the shared
    /// detach tail runs ALWAYS — a failed probe still lands the
    /// device blocked (denied-but-intact, the safe direction) and
    /// only then types out `HardwareTimeout`.
    #[test]
    fn probe_failure_still_denies_then_refuses() {
        let src = read_anchor(IOMMU);
        let body = fn_body(&src, "drain_held_binding");
        let tail = pos(body, "let tail = self.detach_and_deprogram(live_did, bdf);");
        let probe_fail = pos(body, "if !probe_ok");
        let fail_journal = pos(body, "leg=probe tail_ok={}");
        let timeout = pos(body, "return Err(IommuError::HardwareTimeout);");
        assert!(
            tail < probe_fail && probe_fail < fail_journal && fail_journal < timeout,
            "probe failure: detach tail lands the deny, then the typed refusal"
        );
    }

    // ── (ii) DQ-35-4(a): the live-fixture posture, recorded ─────────

    /// The ruled fixture is the revoke-and-re-claim choreo on the
    /// EXISTING `ptvblk` profile flag — no new staging flag exists:
    /// the drain cell's vmm legs are DDENV-runtime gated (`vblk()`
    /// holds `Option<DdenvDevice>` populated by the 0x1800 scan) and
    /// the file carries no `cfg(feature` at all.
    #[test]
    fn fixture_needs_no_new_feature_flag() {
        let src = read_anchor(PT_LEG);
        assert!(
            !src.contains("cfg(feature"),
            "the pt leg's drain cell is DDENV-gated — no compile flag"
        );
        assert!(
            src.contains("d.device_id == 0x1800"),
            "vblk() populates from the ptvblk DDENV entry's scan"
        );
        // Re-aim (wave-a-c4): the flag gate split — init's hook still
        // cfg-gates the PTVBLK doorbell bit on the pre-existing 33.4
        // profile flag; the moved sweep arm is data-gated (the
        // spec-mirror request slice carries the row only when the
        // profile did).
        let choreo_flat = flat(&read_anchor(CHOREO));
        let loader = read_anchor(LOADER);
        let flat = flat(&loader);
        assert!(
            flat.contains("#[cfg(feature=\"ptvblk\")]ifspec.elf_name==\"vmm_smoke.elf\""),
            "init's hook rides the pre-existing 33.4 profile flag"
        );
        let _ = pos(&choreo_flat, "ifletSome((vreq_index,_)");
        assert!(
            choreo_flat.contains("record_id==0x1800"),
            "the sweep keys on the vblk endpoint record (0x1800)"
        );
    }

    /// The choreo shape on source: the vblk anchor falls in the same
    /// sweep as the e1000's (the claim dies while the driven binding
    /// stays live-claimless), then the gen-2 re-claim lands at
    /// `anchor_base + len + 1` with the bounded-retry drain prods and
    /// the verbatim failure print — never silently skipped.
    #[test]
    fn fixture_is_revoke_while_live_then_gen2_reclaim() {
        // Re-aim (wave-a-c4): the pt choreo thread lives in
        // bootcheck/src/choreo.rs — the sweep order is unchanged.
        let loader = read_anchor(CHOREO);
        let flat = flat(&loader);
        let vblk_revoke = pos(&flat, "cnode_revoke(spec.anchor_base+vreq_indexasu64)");
        let revoked_line = pos(&flat, "[init-pt]vblkanchorrevoked");
        let reclaim_anchor = pos(
            &flat,
            "letvblk_anchor=spec.anchor_base+spec.requests.len()asu64+1;",
        );
        let reclaim_print = pos(&flat, "[init-pt]vblkre-claimgen=");
        let reclaim_fail = pos(&flat, "vblkre-claimFAILED");
        assert!(
            vblk_revoke < revoked_line
                && revoked_line < reclaim_anchor
                && reclaim_anchor < reclaim_print
                && reclaim_print < reclaim_fail,
            "choreo order: vblk anchor revoke → gen-2 re-claim → verdict verbatim"
        );
        assert!(
            flat.contains("cnode_revoke(PT_DRAIN_SLOT)") && flat.contains("for_in0..64"),
            "the re-claim keeps the bounded-retry + drain-prod discipline"
        );
    }

    /// The vmm half's drive order on source: the gen-1 claim's working
    /// handle drives the held binding live exactly as the native
    /// consumer would — copy the backing frame → own-vspace map →
    /// `virtio_dma_map` of the claim-authorized window →
    /// `virtio_setup_queue` arm — and gen-1 never attaches.
    #[test]
    fn live_drive_runs_the_claim_working_handle() {
        let src = read_anchor(PT_LEG);
        let flat = flat(&fn_body(&src, "vblk_live"));
        let copy = pos(&flat, "copy_frame(PT_LIVE_FRAME_SLOT,SCRATCH_FRAME_SLOT,\"copy-live\")");
        let vmap = pos(
            &flat,
            "vspace_map_frame(PT_LIVE_FRAME_SLOT,PT_LIVE_VADDR,FRAME_MAP_WRITE)",
        );
        let dma = pos(
            &flat,
            "virtio_dma_map(handle,PT_LIVE_VADDR,PT_LIVE_LEN,PT_LIVE_PERMS)",
        );
        let arm = pos(&flat, "virtio_setup_queue(");
        assert!(
            copy < vmap && vmap < dma && dma < arm,
            "live-drive order: frame copy → vspace map → dma map → queue arm"
        );
        assert!(
            !flat.contains("dma_attach"),
            "gen-1 never attaches — the live binding stays the drain's subject"
        );
    }

    /// The gen-2 arc on source: re-mint the domain cap on the gen-2
    /// authority → re-mint the frame copies (the gen-1 teardown freed
    /// 116/117) → re-map → attach (the drain leg) → quiesce → detach
    /// → the settle quiesce on every outcome.
    #[test]
    fn gen2_arc_is_remint_remap_attach_quiesce_detach_settle() {
        let src = read_anchor(PT_LEG);
        let flat = flat(&fn_body(&src, "vblk_arc"));
        let create = pos(&flat, "door().dma_domain_create(dma_auth)");
        let copy0 = pos(&flat, "copy_frame(PT_DMA_FRAME0_SLOT,BLOB_FRAME_SLOT,\"copy-dma0\")");
        let copy1 = pos(
            &flat,
            "copy_frame(PT_DMA_FRAME1_SLOT,SCRATCH_FRAME_SLOT,\"copy-dma1\")",
        );
        let map = pos(&flat, "door().dma_map(PT_DMA_DOMAIN_SLOT,");
        let attach = pos(&flat, "door().dma_attach(PT_DMA_DOMAIN_SLOT,handle)");
        let quiesce = pos(&flat, "door().dma_quiesce(PT_DMA_DOMAIN_SLOT)");
        let detach = pos(&flat, "door().dma_detach(PT_DMA_DOMAIN_SLOT,handle)");
        // The settle leg's TAIL call (the map-refusal arm calls it
        // earlier too) — `;}` pins the function-end invocation.
        let settle = pos(&flat, "vblk_arc_settle();}");
        assert!(
            create < copy0
                && copy0 < copy1
                && copy1 < map
                && map < attach
                && attach < quiesce
                && quiesce < detach
                && detach < settle,
            "gen-2 order: domain re-mint → frame re-mints → re-map → \
             attach → quiesce → detach → settle"
        );
    }

    // ── (iii) the source-1 budget re-check ──────────────────────────

    /// The re-check's core fact: the grown arc acquires zero fresh
    /// objects from any untyped — `copy_frame` is a `cnode_copy`
    /// (cap-space edit) and every leg body carries no `retype(` call
    /// at all. The domain cap itself is a kernel-side registry mint —
    /// `CAP_TYPE_DMA_DOMAIN` is never retypeable from Untyped.
    #[test]
    fn gen2_arc_adds_zero_source1_draws() {
        let src = read_anchor(PT_LEG);
        for f in ["copy_frame", "vblk_live", "vblk_arc", "vblk_arc_settle"] {
            let body = fn_body(&src, f);
            assert!(
                !body.contains("retype(") && !body.contains("SYS_RETYPE"),
                "{f} performs no untyped retype — cap-space edits only"
            );
        }
        assert!(
            fn_body(&src, "copy_frame").contains("cnode_copy(src, ROOT_CN_SLOT, slot)"),
            "the frame re-mint IS a cnode_copy — the only acquisition path"
        );
        // The comment records WHY copies: the domain untyped is a
        // watermark-exhausted bump allocator — the re-check's premise.
        assert!(
            src.contains("are cap-space edits, not untyped draws"),
            "the no-draw posture is documented at the slot constants"
        );
        let abi = read_anchor(SYSCALL_ABI);
        let dma_domain_const = pos(&abi, "pub const CAP_TYPE_DMA_DOMAIN");
        let header = &abi[..dma_domain_const];
        assert!(
            header.contains("never retypeable from Untyped"),
            "the DmaDomain mint is kernel-side — the gen-2 domain draw is a registry slot"
        );
        let space = read_anchor(SPACE);
        let alloc = fn_body(&space, "alloc_dma_domain");
        assert!(
            alloc.contains("self.dma_domains.iter_mut()"),
            "alloc_dma_domain iterates the fixed registry — no untyped call"
        );
    }

    /// The init-side arc adds only cap-space and door operations:
    /// `cnode_revoke` sweeps (frees, never draws) and `device_claim`
    /// (mints caps — the 34.4 ledger's zero-draw claim shape). The
    /// stub's ledger comment must still record the DQ-34-5(a) verdict
    /// — and now carries the 35.4 re-check: the grown arc's re-mints
    /// are cap copies + kernel mints, so the exhaustion ledger is
    /// unchanged.
    #[test]
    fn source1_ledger_comment_records_the_recheck() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("budget overflow, not a leak"),
            "the DQ-34-5(a) verdict still stands on the stub's death"
        );
        assert!(
            loader.contains("35.4 re-check"),
            "the grown-leg re-check verdict is recorded at the ledger"
        );
    }

    // ── (iv) minors absorbed ────────────────────────────────────────

    /// 35.3's own flag, pinned as landed structure: the settle leg
    /// exists because the cspace destroy at `SYS_PROCESS_EXIT` refuses
    /// a non-Quiesced DmaDomain — the gate accepts `Quiesced` or a
    /// containment-confirmed `Quarantined`, nothing else.
    #[test]
    fn settle_leg_serves_the_cspace_destroy_quiesce_gate() {
        let src = read_anchor(PT_LEG);
        let settle = fn_body(&src, "vblk_arc_settle");
        assert!(
            settle.contains("door().dma_quiesce(PT_DMA_DOMAIN_SLOT)"),
            "the settle leg quiesces the re-minted domain"
        );
        assert!(
            settle.contains("gen2 quiesce=Ok"),
            "the settle verdict is journaled verbatim"
        );
        let space = read_anchor(SPACE);
        let flat = flat(&space);
        let gate = pos(
            &flat,
            "returnErr(\"DmaDomainnotquiesced:quiescebeforerevocation\");",
        );
        let quiesced_arm = pos(&flat, "DmaDomainLifecycle::Quiesced=>continue,");
        let quarantined_arm = pos(&flat, "DmaDomainLifecycle::Quarantinedifdomain.containment_confirmed=>{continue;}");
        assert!(
            quiesced_arm < gate && quarantined_arm < gate,
            "the destroy gate passes only Quiesced / confirmed-Quarantined domains"
        );
    }
}
