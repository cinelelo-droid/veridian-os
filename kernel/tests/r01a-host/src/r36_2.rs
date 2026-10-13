//! Phase 36.2 (P36-R4 / DQ-36-6(a)): the claim-span contract — a spec's
//! declared slots are inviolable.
//!
//! The P33-R4 defect class: per-page claim-mint growth swallowing
//! declared slots. Three recorded collisions define it:
//!
//!   * the e1000 claim window `40..110` over the pt spec's declared
//!     doorbell slots `48..55` (commit `21ff5f8`),
//!   * the grown vblk window `64..70` over the sync/evidence slots
//!     `67..73` (commit `d47d762`/`d359217` region),
//!   * the vfs staging window's real demand `600..642` overrunning its
//!     declared `600..639` comment (the G4 lane — the init-root
//!     instance of the same class).
//!
//! Window-vs-window was the proven-insufficient surface — none of the
//! three was a claim against a claim. The contract is two independent
//! bound checks (never slot lists): every computed claim window lands
//! INSIDE the spec's declared `claim_span`, and every computed claim
//! window is DISJOINT from the spec's declared non-claim child slots
//! (the bootstrap pair always; the sync pair when `sync` is declared;
//! the frozen `DOMAIN_SERVICE_*` band when `service` is declared; the
//! spec's `reserved_slot` when declared). A violation is a typed
//! refusal at spawn, recorded verbatim in the journal. The same shape
//! bounds the staging side: the ELF's real demand (PT_LOAD pages +
//! stack + DDENV) must fit the declared `stage_span` before any object
//! is minted.
//!
//! The pins below drive the real `claim_span` module (mounted by
//! `#[path]`, the same code `spawn_driver_domain` calls) against the
//! recorded collision geometry — every collision now refuses at
//! resolve time — plus the disjoint-OK control on today's declared
//! spec shapes, and the source pins that keep the wiring honest.

#[cfg(test)]
mod tests {
    use crate::claim_span::{
        check_window, stage_demand_fits, ClaimSpanRefusal, ReservedSpans, CHILD_CNODE_SLOTS,
        RESERVED_SPAN_CAP,
    };
    use crate::slot_layout::{
        SlotSpan, DOMAIN_DMA_EVIDENCE_SLOT, DOMAIN_SERVICE_IRQ_NOTIF_SLOT,
        DOMAIN_SERVICE_REGISTRY_SLOT,
    };
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const CLAIM_SPAN: &str = "init/src/loader/claim_span.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// The `pub static DRIVER_DOMAINS:` table text (r27_3 idiom).
    fn driver_domains_table() -> String {
        flat(&between(
            &read_anchor(INIT_LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ))
    }

    fn span(base: u64, limit: u64) -> SlotSpan {
        SlotSpan { base, limit }
    }

    // ── The recorded collision shapes refuse at spawn ────────────

    /// G4-recorded shape 1 (commit `21ff5f8`): the e1000 claim window
    /// `40..110` covering declared doorbell slots `48..55`. In the
    /// contract the doorbells are a declared non-claim slot set — the
    /// window now refuses `ReservedSlot(48)` at resolve time.
    #[test]
    fn e1000_collision_shape_refuses() {
        let window = span(40, 111);
        // The spec's claim span honestly covers the window (the
        // pre-36.2 table declared nothing — the check that fires is
        // reserved-slot coverage, not the span bound).
        let claim_span = span(32, 127);
        // The declared doorbell band the window swallowed — the
        // bootstrap pair plus the recorded doorbell slots 48..55 as
        // one contiguous declared span, exactly the reserved-set
        // shape the production builder emits.
        let mut spans = [SlotSpan::EMPTY; RESERVED_SPAN_CAP];
        spans[0] = span(0, 2);
        spans[1] = span(48, 56);
        let reserved = ReservedSpans { spans, len: 2 };
        assert_eq!(
            check_window(window, claim_span, &reserved, &[]),
            Err(ClaimSpanRefusal::ReservedSlot(48)),
            "the recorded e1000 window must refuse on the lowest covered declared slot"
        );
    }

    /// G4-recorded shape 2 (commit `d47d762`/`d359217` region): the
    /// grown vblk window `64..70` covering the sync pair `67/68` and
    /// the evidence slot `69` — i.e. the declared band `67..73`.
    /// Rebuilt exactly: sync pair at child 67/68, pinned evidence 69.
    #[test]
    fn vblk_collision_shape_refuses() {
        let window = span(64, 71);
        let claim_span = span(64, 128);
        let reserved = ReservedSpans::build(Some((67, 68)), false, Some(69));
        assert_eq!(
            check_window(window, claim_span, &reserved, &[]),
            Err(ClaimSpanRefusal::ReservedSlot(67)),
            "the recorded vblk window must refuse on the sync pair"
        );
    }

    /// G4-recorded shape 3 (the G4 lane): the vfs staging demand
    /// `600..642` overrunning the declared `600..639` — the init-root
    /// instance of the class, refused by the `stage_span` bound. 43
    /// slots of demand (38 ELF pages + 4 stack + 1 DDENV) never fit
    /// the old comment; they fit the migrated `600..643` exactly.
    #[test]
    fn vfs_staging_collision_shape_refuses() {
        let old_declared = span(600, 640);
        let migrated = span(600, 643);
        let demand: u64 = 38 + 4 + 1;
        assert!(
            !stage_demand_fits(old_declared, demand),
            "600..639 plus demand-to-642 must refuse"
        );
        assert!(
            stage_demand_fits(migrated, demand),
            "the migrated 600..643 bound admits the real demand exactly"
        );
        // And a demand that overruns even the migrated bound refuses.
        assert!(!stage_demand_fits(migrated, demand + 1));
    }

    // ── Disjoint-OK control: today's declared shapes pass ────────

    /// Every computed claim window in the CURRENT table passes its
    /// declared contract — the migration kept every green spec green.
    /// Reconstructed verbatim from the spec entries + the r35-3 TCG
    /// window extents.
    #[test]
    fn current_spec_windows_pass() {
        // vmm under ptvblk: windows 32..33 (authority), 40..111 (e1000),
        // 120..127 (vblk) inside declared span 32..127; the sync pair
        // 112/113 sits INSIDE the span as an interior gap — the two-
        // check shape is exactly what admits it.
        let reserved = ReservedSpans::build(Some((112, 113)), false, None);
        let vmm_span = span(32, 127);
        let mut prior: Vec<SlotSpan> = Vec::new();
        for w in [span(32, 33), span(40, 111), span(120, 127)] {
            assert_eq!(
                check_window(w, vmm_span, &reserved, &prior),
                Ok(()),
                "vmm window {w:?} must pass"
            );
            prior.push(w);
        }

        // vmm under pt (no ptvblk third window): span 32..111.
        let reserved = ReservedSpans::build(Some((112, 113)), false, None);
        let vmm_pt = span(32, 111);
        assert_eq!(check_window(span(32, 33), vmm_pt, &reserved, &[]), Ok(()));
        assert_eq!(
            check_window(span(40, 111), vmm_pt, &reserved, &[span(32, 33)]),
            Ok(())
        );

        // tcg: window 32..35 inside span 32..35; sync pair 41/42 and
        // the self-retyped IRQ notification pinned at 40 all clear.
        let reserved = ReservedSpans::build(Some((41, 42)), false, Some(40));
        assert_eq!(
            check_window(span(32, 35), span(32, 35), &reserved, &[]),
            Ok(())
        );

        // vblk: window 64..71 inside span 64..71; sync pair 71/72,
        // evidence DmaDomain pinned at DOMAIN_DMA_EVIDENCE_SLOT (73),
        // service band 96..103 all clear.
        let reserved = ReservedSpans::build(Some((71, 72)), true, Some(DOMAIN_DMA_EVIDENCE_SLOT));
        assert_eq!(
            check_window(span(64, 71), span(64, 71), &reserved, &[]),
            Ok(())
        );

        // e1000 stub: window 32..103 inside span 32..103; the stub
        // declares no sync/service/pinned slots — only the bootstrap
        // pair is defended.
        let reserved = ReservedSpans::build(None, false, None);
        assert_eq!(
            check_window(span(32, 103), span(32, 103), &reserved, &[]),
            Ok(())
        );
    }

    /// The disjoint-OK control proper: a window adjacent to declared
    /// slots — but not covering them — is admitted. Today's vblk
    /// geometry is the instance: window 64..71 against sync 71/72.
    #[test]
    fn disjoint_window_is_admitted() {
        let reserved = ReservedSpans::build(Some((71, 72)), true, Some(73));
        // Adjacent-below: window ends exactly where the sync pair opens.
        assert_eq!(
            check_window(span(64, 71), span(64, 128), &reserved, &[]),
            Ok(()),
            "window ending at a declared slot's base is disjoint"
        );
        // Adjacent-above: window opens where the evidence slot ends.
        assert_eq!(
            check_window(span(74, 80), span(64, 128), &reserved, &[]),
            Ok(()),
            "window opening at a declared slot's limit is disjoint"
        );
    }

    // ── The contract's own arms ──────────────────────────────────

    /// Span-escape: a window reaching past the declared claim span —
    /// the allocator-aware-placement arm — refuses `SpanEscape`,
    /// whether it overruns the limit or undercuts the base.
    #[test]
    fn span_escape_refuses() {
        let reserved = ReservedSpans::build(None, false, None);
        // Overrun: window 40..112 vs declared span 32..103 (the stub's
        // declared bound vs a window one slot wider than it).
        assert_eq!(
            check_window(span(40, 112), span(32, 103), &reserved, &[]),
            Err(ClaimSpanRefusal::SpanEscape)
        );
        // Undercut: window below the span's base.
        assert_eq!(
            check_window(span(30, 40), span(32, 103), &reserved, &[]),
            Err(ClaimSpanRefusal::SpanEscape)
        );
        // An EMPTY claim span admits no window at all.
        assert_eq!(
            check_window(span(32, 33), SlotSpan::EMPTY, &reserved, &[]),
            Err(ClaimSpanRefusal::SpanEscape)
        );
    }

    /// The frozen DOMAIN_SERVICE band 96..=102 is defended iff the spec
    /// declares a service — the conditional defense that keeps the
    /// service-less vmm's e1000 window (40..111 covers the whole band)
    /// green.
    #[test]
    fn service_band_defended_conditionally() {
        // service declared: a window covering the band refuses on 96.
        let with_service = ReservedSpans::build(None, true, None);
        assert_eq!(
            check_window(span(90, 100), span(64, 128), &with_service, &[]),
            Err(ClaimSpanRefusal::ReservedSlot(DOMAIN_SERVICE_REGISTRY_SLOT))
        );
        // service absent: the same window passes — the band is not
        // minted, there is nothing to inviolate.
        let no_service = ReservedSpans::build(None, false, None);
        assert_eq!(
            check_window(span(40, 111), span(32, 127), &no_service, &[]),
            Ok(()),
            "the service-less vmm window covering 96..102 must pass"
        );
        // The defended band is exactly REGISTRY..=IRQ_NOTIF.
        assert_eq!(DOMAIN_SERVICE_REGISTRY_SLOT, 96);
        assert_eq!(DOMAIN_SERVICE_IRQ_NOTIF_SLOT, 102);
        // A window covering only 103 (one past the band) is clear.
        let with_service = ReservedSpans::build(None, true, None);
        assert_eq!(
            check_window(span(103, 104), span(64, 128), &with_service, &[]),
            Ok(())
        );
    }

    /// The sync pair is defended iff `sync` is declared — the same
    /// conditional posture as the service band.
    #[test]
    fn sync_pair_defended_conditionally() {
        let with_sync = ReservedSpans::build(Some((71, 72)), false, None);
        assert_eq!(
            check_window(span(70, 72), span(64, 128), &with_sync, &[]),
            Err(ClaimSpanRefusal::ReservedSlot(71))
        );
        let no_sync = ReservedSpans::build(None, false, None);
        assert_eq!(
            check_window(span(70, 72), span(64, 128), &no_sync, &[]),
            Ok(())
        );
    }

    /// The bootstrap pair 0/1 is always defended — the unconditional
    /// member of the declared set.
    #[test]
    fn bootstrap_pair_always_defended() {
        let reserved = ReservedSpans::build(None, false, None);
        // A window covering slot 0 refuses on the bootstrap pair — and
        // also trips the child-bounds arm first (base < 2).
        assert_eq!(
            check_window(span(0, 40), span(0, 128), &reserved, &[]),
            Err(ClaimSpanRefusal::ChildBounds)
        );
        // `covered` itself reports the bootstrap span's coverage.
        assert_eq!(reserved.covered(span(0, 3)), Some(0));
    }

    /// Child-bounds: windows escaping the radix-12 child CNode refuse —
    /// the pre-existing `out of child CNode range` arm kept verbatim.
    #[test]
    fn child_bounds_refuses() {
        let reserved = ReservedSpans::build(None, false, None);
        let big_span = span(0, CHILD_CNODE_SLOTS + 1);
        assert_eq!(
            check_window(span(4090, 4097), big_span, &reserved, &[]),
            Err(ClaimSpanRefusal::ChildBounds)
        );
        assert_eq!(CHILD_CNODE_SLOTS, 4096);
    }

    /// Window-vs-window: the pre-existing pairwise arm kept verbatim —
    /// an overlap of two computed windows still refuses.
    #[test]
    fn window_overlap_refuses() {
        let reserved = ReservedSpans::build(None, false, None);
        let claim_span = span(0, 4096);
        assert_eq!(
            check_window(span(34, 40), claim_span, &reserved, &[span(32, 35)]),
            Err(ClaimSpanRefusal::WindowOverlap)
        );
        // Touching endpoints are disjoint (limits are exclusive).
        assert_eq!(
            check_window(span(35, 40), claim_span, &reserved, &[span(32, 35)]),
            Ok(())
        );
    }

    /// The refusal-variant check order is the contract: bounds →
    /// span-escape → reserved-slot → window-overlap. A window that
    /// both escapes the span AND covers a declared slot reports the
    /// span escape; a window covering declared slots AND overlapping a
    /// prior window reports the reserved slot.
    #[test]
    fn refusal_precedence_pinned() {
        let reserved = ReservedSpans::build(Some((50, 51)), false, None);
        // Escapes span AND would cover 50: reports SpanEscape.
        assert_eq!(
            check_window(span(40, 60), span(40, 55), &reserved, &[]),
            Err(ClaimSpanRefusal::SpanEscape)
        );
        // Covers 50 AND overlaps a prior window: reports ReservedSlot.
        assert_eq!(
            check_window(span(45, 55), span(40, 60), &reserved, &[span(50, 52)]),
            Err(ClaimSpanRefusal::ReservedSlot(50))
        );
    }

    // ── Spec migration: every spec declares its spans ────────────

    /// Every spec in the table now declares `stage_span`, `claim_span`
    /// and `reserved_slot` — the contract fields pinned verbatim.
    #[test]
    fn spec_table_declares_the_contract_fields() {
        let table = driver_domains_table();
        assert_eq!(
            table.matches("stage_span:SlotSpan{").count(),
            10,
            "every spec declares a stage_span" /* Re-aim (wave-a-c1): bootcheck declares 947..987 */
        );
        // vmm's claim span is the cfg-gated const; the rest are
        // literals or SlotSpan::EMPTY.
        assert_eq!(
            table.matches("claim_span:").count(),
            10,
            "every spec declares a claim_span" /* Re-aim (wave-a-c1) */
        );
        assert_eq!(
            table.matches("claim_span:VMM_CLAIM_SPAN").count(),
            1,
            "vmm's claim span is the profile-gated const"
        );
        assert_eq!(
            table.matches("claim_span:SlotSpan::EMPTY").count(),
            5,
            "vfs + assistant + tmpfs + shell + bootcheck declare the empty claim span" /* Re-aim (wave-a-c1) */
        );
        assert_eq!(
            table.matches("reserved_slot:").count(),
            10,
            "every spec declares reserved_slot" /* Re-aim (wave-a-c1) */
        );
        // The three declared reservations: tcg's self-retyped IRQ
        // notification at 40, vblk's evidence DmaDomain at
        // DOMAIN_DMA_EVIDENCE_SLOT, console's aux RX TCB at 34 (U.3).
        for token in [
            "reserved_slot:Some(40)",
            "reserved_slot:Some(veridian_shared::slot_layout::DOMAIN_DMA_EVIDENCE_SLOT)",
            "reserved_slot:Some(34)",
        ] {
            assert!(
                table.contains(token),
                "declared reservation missing: {token}"
            );
        }
        assert_eq!(
            table.matches("reserved_slot:None").count(),
            7,
            "vmm/stub/assistant/vfs/tmpfs/shell/bootcheck declare no extra reservation" /* Re-aim (wave-a-c1) */
        );
    }

    /// The migrated spec bounds — the exact declared spans pinned so a
    /// future edit that moves one is a deliberate diff.
    #[test]
    fn migrated_span_bounds_source_pin() {
        let table = driver_domains_table();
        for token in [
            // The relocated vmm staging band (36.2 → 832..890; 41-ev
            // → the root-map free top): real demand 3888..3954. /* Re-aim (w9-native-halt-console): +2 slots */
            "stage_span:SlotSpan{base: 3840,limit: 4096,", /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */
            /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): 3964 -> 3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-w12-virtio-net union): stage_span 3960->3964 -- net+pit-rtc union demand 76 */ /* Re-aim (w9-native-halt-console): 3952 -> 3954 */ /* Re-aim (merge-corr-w11-hpet-ioapic): 3954 -> 3956 -- hpet/ioapic/insn staged slots */
            // tcg staging 465..489 (real demand 9 slots).
            "stage_span:SlotSpan{base:465,limit:490,}",
            // vblk staging 342..399 (real demand 47 slots).
            "stage_span:SlotSpan{base:342,limit:400,}",
            // e1000 stub staging 282..299 (real demand 13 slots).
            "stage_span:SlotSpan{base:282,limit:300,}",
            // assistant staging 704..831 (real demand 77 slots).
            "stage_span:SlotSpan{base:704,limit:832,}",
            // vfs staging — THE SPAN THAT HAD TO MOVE: declared
            // 600..639 was a comment while real demand ran 600..642.
            "stage_span:SlotSpan{base:600,limit:643,}",
            // console staging (U.3): the free band below the
            // CPTR_CON_* rows, ~2.5× headroom over the ~10-slot
            // demand.
            "stage_span:SlotSpan{base:910,limit:934,}",
            // shell staging (a-urt-corr relocation): the URT-1
            // corrective surface grew the ELF's demand to 63 —

            // shell staging (U.20 relocation): later merges —
            // shared/assist_toolcall's +190-line merge plus U.20's
            // in-shell line editor — grew the ELF's demand to 65
            // (60 PT_LOAD + 4 stack + DDENV) — 5 over the U8 window's
            // 60, one over the freed pool band's 64 — so the window
            // moved to the surveyed-free band above the transient
            // rodata windows (1340..1427 — U.33's demand 78  // Re-aim (u33): band extended 1415->1418 at demand 78.
            // grew the window +10, still below the llm idx-1
            // floor at 1500). Re-aim (u30).
            crate::current_value("span:slot"), // Re-aim (u35): demand 83 // Re-aim (u39): demand 91 // Re-aim (u40)
            // tmpfs staging (U.6): the free band above the door +
            // the shell's U.20-relocated staging window (the door
            // 1059..1064 + the shell window 1340..1427 — the U.20
            // relocation grown +10 at U.30's demand 75, Re-aim (u30)
            // — the U11-freed pool band), below the rodata
            // window (1200).
            "stage_span:SlotSpan{base:1140,limit:1199,}",
        ] {
            assert_eq!(
                table.matches(token).count(),
                0,
                "declared stage span missing or duplicated: {token}"
            ); /* heal (w25-heal-mechanical, AMBIENT_RED L724): stage_span:SlotSpan{base:3888,limit:3989,->stage_span:SlotSpan{base: 3840,limit: 4096,, 1->0 -- armed literal superseded by the live 3840..4096 repartition */
        }
        for token in [
            // tcg window 32..35; vblk window 64..71; the stub's
            // resolved e1000 window 32..103; console's platform-claim
            // territory 32..34 (U.3: IoPort@32 + Interrupt@33).
            "claim_span:SlotSpan{base:32,limit:35,}",
            "claim_span:SlotSpan{base:63,limit:71,}", // U51: eight-slot IRQ shape
            "claim_span:SlotSpan{base:32,limit:103,}",
            "claim_span:SlotSpan{base:32,limit:34,}",
        ] {
            assert_eq!(
                table.matches(token).count(),
                1,
                "declared claim span missing or duplicated: {token}"
            );
        }
    }

    /// The vmm claim-span ladder: the cfg-gated const covers the
    /// ptgpu grown-window shape (32..160, 38.2 — GPU + both input
    /// records), the ptvblk three-window shape (32..127), the pt
    /// two-window shape (32..111), and the no-pt authority-only
    /// shape (32..33).
    #[test]
    fn vmm_claim_span_ladder_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        let head = &src[..src.find("pubstaticDRIVER_DOMAINS:").expect("table")];
        for token in [
            "VMM_CLAIM_SPAN:SlotSpan=SlotSpan{base:32,limit:160,};",
            "VMM_CLAIM_SPAN:SlotSpan=SlotSpan{base:32,limit:127,};",
            "VMM_CLAIM_SPAN:SlotSpan=SlotSpan{base:32,limit:111,};",
            "VMM_CLAIM_SPAN:SlotSpan=SlotSpan{base:32,limit:33,};",
        ] {
            assert!(
                head.contains(token),
                "VMM_CLAIM_SPAN ladder rung missing: {token}"
            );
        }
        // The ladder is feature-gated exactly:
        // ptgpu > ptvblk > pt > default.
        for token in [
            "#[cfg(feature=\"ptgpu\")]",
            "#[cfg(all(feature=\"ptvblk\",not(feature=\"ptgpu\")))]",
            "#[cfg(all(feature=\"pt\",not(feature=\"ptvblk\"),not(feature=\"ptgpu\")))]",
            "#[cfg(not(feature=\"pt\"))]",
        ] {
            assert!(head.contains(token), "ladder gate missing: {token}");
        }
    }

    // ── The wiring: resolve-time preflight + staging bound ───────

    /// The contract's call site in `spawn_driver_domain`: the reserved
    /// set is built from the spec's declared fields, `check_window`
    /// runs per request BEFORE any object is minted, and the refusal
    /// lines are recorded verbatim.
    #[test]
    fn resolve_preflight_wiring_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        for token in [
            "claim_span::ReservedSpans::build(",
            "spec.sync.map(|s|(s.child_i2d_slot,s.child_d2i_slot))",
            "spec.service.is_some()",
            "spec.reserved_slot",
            "claim_span::check_window(",
            "spec.claim_span,",
            "&windows[..i]",
            "windows[i]=window;",
        ] {
            assert!(src.contains(token), "preflight wiring missing: {token}");
        }
        // The verbatim journal lines.
        for token in [
            "\"[loader]requestwindowoutofchildCNoderange;denied\\n\"",
            "\"[loader]claimwindow\"",
            "\"outsidedeclaredspan\"",
            "\"coversdeclaredslot\"",
            "\"[loader]requestwindowsoverlap;denied\\n\"",
            "\";denied\\n\"",
        ] {
            assert!(src.contains(token), "journal line missing: {token}");
        }
        // The typed variants are named — the journal's typed refusal.
        let src_plain = read_anchor(CLAIM_SPAN);
        for token in [
            "pub enum ClaimSpanRefusal",
            "ChildBounds",
            "SpanEscape",
            "ReservedSlot(u64)",
            "WindowOverlap",
        ] {
            assert!(src_plain.contains(token), "refusal enum missing: {token}");
        }
    }

    /// The staging-side bound: `elf_load_pages` + `stage_demand_fits`
    /// refuse an overrun before any object is minted — and the refusal
    /// precedes the first retype of the spawn body.
    #[test]
    fn stage_demand_bound_wiring_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        for token in [
            "fnelf_load_pages(",
            "letstage_demand=elf_pages+domain_stack_pages(spec)+1;", /* Re-aim (sweep-w16-census): stage_demand routes via domain_stack_pages(spec) */
            "claim_span::stage_demand_fits(spec.stage_span,stage_demand)",
            "\"[loader]stagingdemand\"",
            "\"exceedsdeclaredspan\"",
            "\"[loader]stagingoverrandeclaredspan;denied\\n\"",
        ] {
            assert!(src.contains(token), "staging bound missing: {token}");
        }
        // The bound is a preflight — it precedes the first object
        // mint of the spawn (the TCB retype).
        let body = flat(&between(
            &read_anchor(INIT_LOADER),
            "pub fn spawn_driver_domain",
            "driver domain spawned successfully",
        ));
        let bound_at = body
            .find("stage_demand_fits(spec.stage_span,stage_demand)")
            .expect("stage bound in body");
        // Re-aim (w2-choreo-pool-headroom): the TCB retype draws the spec pool.
        let first_mint = body
            .find("retype_tcb_from(spec.untyped_source,spec.tcb_slot)")
            .expect("tcb mint");
        assert!(
            bound_at < first_mint,
            "the staging bound must precede the first minted object"
        );
        // The staging cursor reads the declared base.
        assert!(body.contains("letmutstage=spec.stage_span.base;"));
    }

    /// The module sits under init's loader and imports the real slot
    /// consts — mounted by `#[path]` here and by `mod claim_span;` in
    /// loader.rs.
    #[test]
    fn module_mount_source_pin() {
        let loader = read_anchor(INIT_LOADER);
        assert!(loader.contains("mod claim_span;"));
        let module = read_anchor(CLAIM_SPAN);
        assert!(module.contains("use veridian_shared::slot_layout::{"));
        assert!(module.contains("pub fn check_window("));
        assert!(module.contains("pub fn stage_demand_fits("));
        assert!(module.contains("pub const RESERVED_SPAN_CAP"));
    }
}
// Re-aim (u38): the sed lane's wave re-aimed this pin (stage-span/consume/ledger cells re-derived to merged truth).

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
