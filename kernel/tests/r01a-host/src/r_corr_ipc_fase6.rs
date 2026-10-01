//! CORRECTIVE leg -- lane `corr-ipc-fase6` closing all five findings
//! of the hostile review `rev-ipc-fase6` (verdict REVISE --
//! 0c/1M/2m/2n, `docs/reviews/REVIEW_IPC_FASE6.md`, review PR #182 of
//! impl lane PR #178 @`b2f830bfe`). Branched off the review head
//! `202e32181` fused with `origin/wave1/integration` tip `dc99d9c09`
//! (union merge -- TRACK-U + lib.rs kept both sides).
//!
//!   * F-IPC6-REV-1 (M): the best-effort record understated the
//!     abort consequence -- a contended scan is indistinguishable
//!     from an empty queue at every consult, so already-queued live
//!     peers stay stranded while the caller parks (both endpoint
//!     queues can hold live waiters at once; nothing re-drives the
//!     rendezvous but a new arrival or a parked waiter's own R15
//!     deadline), and the REPLY_RECV chained leg's miss arm was
//!     described as a fallback when it parks the server. Fixed: the
//!     contract dispositions + ADR Decisao A disclose the
//!     stranded-peer consequence and the unblocking channels
//!     verbatim; the leg-2 kernel comment, the lane doc, and the
//!     impl pin header now say the miss arm parks
//!     (`BlockedOnReceive` + `push_recv` + `return 1`); the impl
//!     pin's leg-2 needle re-aimed to the parked wording; the
//!     model's `## Selection order` note enumerates the
//!     park-despite-live-peer state as the unmodelled edge.
//!   * F-IPC6-REV-2 (m): `SYS_ERR_IPC_WOULDBLOCK` misspelling on
//!     four surfaces -- contract, lane doc, TRACK-U impl row, impl
//!     pin (:10 header + :118 needle). Fixed: every surface now
//!     reads `SYS_ERR_IPC_WOULD_BLOCK` (abi.rs:672 = u64::MAX - 25).
//!   * F-IPC6-REV-3 (m): model.rs `## Selection order` overclaimed
//!     the try_lock-abort mechanics "add no new state or
//!     transition". Fixed: the claim is scoped to the selection
//!     index and the note names the abort outcome (park despite a
//!     live peer, both queues live) as the production state
//!     `Model::step` never enumerates; the ADR's Decisao C and the
//!     ipc-model lib.rs faithfulness note carry the same scoping;
//!     the impl pin's overclaim needle re-aimed.
//!   * F-IPC6-REV-4 (n): the `peek_recv_candidate`/
//!     `peek_send_candidate` docstrings missed the best-effort
//!     requalification. Fixed: both docstrings now state the
//!     ordered pick runs the same abortable scan and returns `None`
//!     despite live candidates (window veto skips; `WindowRefused`
//!     commit-leg recheck backstops), and the ADR sweep names the
//!     pair -- the `Best-effort (IPC Fase 6)` marker count is
//!     deliberately left at 3 (the review's own green pin counts
//!     it).
//!   * F-IPC6-REV-5 (n): the ADR cited the faithfulness map's
//!     "pop arm" line. Fixed: Decisao C cites the dedicated row
//!     (`ordered delivery under pi-inheritance-order (Fase 6) |
//!     unmodelled`) plus the prose note below the table.
//!
//! `defect_*_ipc6_rev*` pins flip green via the artifact fixes --
//! zero edits to `r_rev_ipc_fase6.rs` and zero edits to the review
//! doc's findings (a corrective addendum marks each CLOSED). Lane
//! doc `docs/tracku/IPC_FASE6_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-ipc-fase6.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE6.md";
    const ADR: &str = "docs/adr/IPC-FASE6.md";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const MODEL_LIB: &str = "kernel/tests/ipc-model/src/lib.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase6.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE6.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase6.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CORR_DOC: &str = "docs/tracku/IPC_FASE6_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ipc-fase6.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` (already flattened) from `start_marker` to
    /// `end_marker` (or the next `fn ` when `end_marker` is empty) --
    /// the defect pins' verbatim slicing discipline.
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
    }

    // ---------------------------------------------------------------
    // F-IPC6-REV-1 (M): contended == empty strands live peers; leg-2
    // parks, never falls back.
    // ---------------------------------------------------------------

    /// Re-derive the stranded-peer mechanism from the shipped source
    /// (the scan aborts whole on one contended node; the pushes only
    /// enqueue; the leg-2 miss arm parks), then assert every carrier
    /// discloses it: contract dispositions + ADR name the
    /// stranded/both-queues/R15 consequence, the leg-2 comment says
    /// "parks" not "falls back", and the impl pin's defective needles
    /// are re-aimed.
    #[test]
    fn corr_rev1_abort_consequence_disclosed_everywhere() {
        // The mechanism is real: one contended node aborts the whole
        // ordered scan, and neither push drains the opposite queue --
        // the both-queues-live state is producible.
        let e = flat(&read_anchor(ENDPOINT));
        let sel = hunk(&e, "fnselect_max_effective(", "pubfnselect_recv_ordered(");
        assert!(sel.contains("THREADS[idx].try_lock()?"));
        let push_s = hunk(&e, "pubfnpush_send(&mutself,", "pubfnpush_send_front(");
        let push_r = hunk(&e, "pubfnpush_recv(&mutself,", "pubfnpush_recv_front(");
        assert!(
            !push_s.contains("pop_recv") && !push_r.contains("pop_send"),
            "a push arm now drains the opposite queue"
        );
        // The leg-2 miss arm commits a park, not a fallback.
        let s = flat(&read_anchor(FASTPATH));
        assert!(s.contains("ep.push_recv(current_idx)"));
        assert!(s.contains("ThreadState::BlockedOnReceive"));
        assert!(
            !s.contains("andthelegfallsbacklikeeveryfastpathmiss"),
            "leg-2 comment still claims a slowpath fallback"
        );
        assert!(
            s.contains("andthelegparkstheserverlikeanemptyqueue"),
            "leg-2 comment lost the park wording"
        );
        // The contract dispositions disclose the consequence.
        let c = flat(&read_anchor(CONTRACT));
        let sect = hunk(&c, "###Recordeddispositions(IPCFase6", "###Amendmentrule");
        for needle in [
            "already-queued",
            "stranded",
            "bothqueues",
            "R15deadline",
            "BlockedOnReceive`+`push_recv",
        ] {
            assert!(sect.contains(needle), "contract lost {needle}");
        }
        // The ADR names the starvation consequence and the unblocking
        // channels (new arrival or R15 expiry).
        let a = flat(&read_anchor(ADR));
        for needle in ["stranded", "filaoposta", "R15", "parqueia"] {
            assert!(a.contains(needle), "ADR lost {needle}");
        }
        // The lane doc carries the corrected wording.
        let d = flat(&read_anchor(LANEDOC));
        assert!(d.contains("stranded") && d.contains("parqueiaoservidor"));
        // The impl pin's defective leg-2 needle is re-aimed.
        let pin = flat(&read_anchor(LANEPIN));
        assert!(
            !pin.contains("thelegfallsbacklikeeveryfastpathmiss")
                && pin.contains("andthelegparkstheserverlikeanemptyqueue"),
            "impl pin leg-2 needle not re-aimed"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC6-REV-2 (m): the would-block error name spelled correctly
    // on every surface.
    // ---------------------------------------------------------------

    /// `SYS_ERR_IPC_WOULD_BLOCK` is the ABI name (u64::MAX - 25); the
    /// misspelled `SYS_ERR_IPC_WOULDBLOCK` survives nowhere -- not on
    /// the four flagged surfaces and not on this lane's own new files.
    #[test]
    fn corr_rev2_would_block_name_healed_all_surfaces() {
        let abi = flat(&read_anchor(KERNEL_ABI));
        assert!(
            abi.contains("SYS_ERR_IPC_WOULD_BLOCK:u64=u64::MAX-25"),
            "the real would-block const moved"
        );
        for (path, surface) in [
            (CONTRACT, "contract dispositions"),
            (LANEDOC, "lane doc"),
            (TRACKER, "TRACK-U impl row"),
            (LANEPIN, "impl pin"),
            (ADR, "ADR"),
            (CORR_DOC, "corr doc"),
        ] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("SYS_ERR_IPC_WOULDBLOCK"),
                "{surface} still spells `SYS_ERR_IPC_WOULDBLOCK`"
            );
        }
        // The review doc's finding/quote text legitimately keeps the
        // misspelling it documents -- it is a frozen record, not a
        // carrier surface.
        assert!(
            flat(&read_anchor(CONTRACT)).contains("SYS_ERR_IPC_WOULD_BLOCK")
                && flat(&read_anchor(LANEPIN)).contains("SYS_ERR_IPC_WOULD_BLOCK"),
            "correct spelling lost on a carrier"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC6-REV-3 (m): the model note scopes to the selection index
    // and names the abort outcome.
    // ---------------------------------------------------------------

    /// `## Selection order` claims "no new state or transition" only
    /// for the selection index and enumerates the
    /// park-despite-live-peer edge as unmodelled; the model's own
    /// bind gating re-derives the claim (bind arms fire only when no
    /// live peer exists, so the both-queues-live state is genuinely
    /// unenumerated).
    #[test]
    fn corr_rev3_model_note_scoped_and_honest() {
        let m = flat(&read_anchor(MODEL));
        let note = hunk(&m, "##Selectionorder", "pubconstN_THREADS");
        assert!(
            !note.contains("mechanicsaddnonewstateor"),
            "the overclaim wording survives"
        );
        for needle in [
            "SELECTIONINDEX",
            "park",
            "queued",
            "bothqueues",
            "aproductionstate`Model::step`",
            "neverenumerates(thebindarms",
        ] {
            assert!(note.contains(needle), "model note lost {needle}");
        }
        // Re-derive the claim against the model itself: the bind
        // arms still fire only when `first_live_*` is `None`.
        assert!(
            m.contains("self.first_live_send_recv(e).is_none()")
                && m.matches("self.first_live_recv(e)").count() >= 3
                && m.contains("fnfirst_live_recv(")
                && m.contains("fnfirst_live_send_recv("),
            "the model's bind gating drifted"
        );
        // The ADR + the faithfulness-map note carry the same edge.
        let a = flat(&read_anchor(ADR));
        assert!(
            a.contains("park-despite-live-peer"),
            "ADR Decisao C lost the named abort edge"
        );
        let l = flat(&read_anchor(MODEL_LIB));
        assert!(
            l.contains("liveopposite-sidepeersstayqueued")
                && l.contains("likewiseunmodelled:thebindarms"),
            "lib.rs faithfulness note lost the abort edge"
        );
        // The impl pin's overclaim needle is re-aimed to the scoped
        // wording.
        let pin = flat(&read_anchor(LANEPIN));
        assert!(
            !pin.contains("mechanicsaddnonewstateor")
                && pin.contains("addsnonewstateortransitionfortheSELECTIONINDEX"),
            "impl pin model needle not re-aimed"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC6-REV-4 (n): the peek_* docstrings carry the qualifier and
    // the ADR names the pair.
    // ---------------------------------------------------------------

    /// Both peek docstrings state the abortable ordered consult and
    /// the `None`-despite-live-candidates outcome (the `WindowRefused`
    /// commit-leg recheck named as the backstop), while the ADR sweep
    /// names both functions -- and the `Best-effort (IPC Fase 6)`
    /// marker count stays at the pinned 3 (the review's own green pin
    /// counts it; the qualifier is carried in prose, not a new
    /// marker).
    #[test]
    fn corr_rev4_peek_docstrings_qualified_and_named() {
        let e = flat(&read_anchor(ENDPOINT));
        let peek_r = hunk(&e, "fnpeek_recv_candidate(&self)", "");
        let peek_s = hunk(&e, "fnpeek_send_candidate(&self)", "");
        // The docstrings carry the requalification -- window the
        // flattened source backwards from each fn signature (the doc
        // comment precedes it). Needles stay inside single doc lines:
        // `flat` keeps `///`, so a needle must not span the break.
        let pos_r = e.find("fnpeek_recv_candidate(&self)").unwrap();
        let doc_r = &e[pos_r.saturating_sub(1200)..pos_r];
        for needle in [
            "abortable`select_recv_ordered`scan",
            "consultto`None`evenwithlive",
            "receiversqueued,sothewindowvetosilentlyskips",
            "`WindowRefused`recheckbackstops",
        ] {
            assert!(
                doc_r.contains(needle),
                "peek_recv_candidate docstring unqualified: {needle}"
            );
        }
        assert!(peek_r.contains("self.select_recv_ordered()?"));
        assert!(peek_s.contains("self.select_send_ordered()?"));
        let pos_s = e.find("fnpeek_send_candidate(&self)").unwrap();
        let doc_s = &e[pos_s.saturating_sub(1200)..pos_s];
        for needle in [
            "abortable`select_send_ordered`scan",
            "consultto`None`evenwithlive",
            "sendersqueued.",
        ] {
            assert!(
                doc_s.contains(needle),
                "peek_send_candidate docstring unqualified: {needle}"
            );
        }
        // Marker census unchanged -- the qualifier is prose, not a
        // new `Best-effort (IPC Fase 6)` marker.
        assert_eq!(e.matches("Best-effort(IPCFase6)").count(), 3);
        // The ADR names the pair.
        let a = flat(&read_anchor(ADR));
        assert!(a.contains("peek_recv_candidate") && a.contains("peek_send_candidate"));
    }

    // ---------------------------------------------------------------
    // F-IPC6-REV-5 (n): the ADR cites the dedicated row, not the
    // "pop arm" line -- and the cited artifact really exists.
    // ---------------------------------------------------------------

    #[test]
    fn corr_rev5_adr_cites_the_real_map_row() {
        let a = flat(&read_anchor(ADR));
        assert!(
            !a.contains("alinha\"poparm\""),
            "ADR still cites the pop-arm line"
        );
        assert!(
            a.contains("linhadedicada")
                && a.contains("ordereddeliveryunderpi-inheritance-order(Fase6)|unmodelled"),
            "ADR lost the dedicated-row citation"
        );
        // The cited artifact exists: the dedicated faithfulness-map
        // row + the prose note are in ipc-model's lib.rs.
        let l = flat(&read_anchor(MODEL_LIB));
        assert!(
            l.contains("ordereddeliveryunder`pi-inheritance-order`(Fase6)")
                && l.contains("|unmodelled")
                && l.contains("Selectionorderisdeliberatelyunmodelled(IPCFase6)"),
            "the cited map row/note drifted"
        );
    }

    // ---------------------------------------------------------------
    // Defect pins + bookkeeping.
    // ---------------------------------------------------------------

    /// The review pin file carries every defect pin verbatim, the
    /// review doc names every finding id, and the corrective addendum
    /// closes exactly 5.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_ipc6_rev1_abort_consequence_must_be_disclosed",
            "defect_m_ipc6_rev2_would_block_name_misspelled",
            "defect_m_ipc6_rev3_model_note_overclaims_no_new_state",
            "defect_n_ipc6_rev4_peek_docstrings_unqualified",
            "defect_n_ipc6_rev5_adr_cites_wrong_map_line",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-IPC6-REV-1",
            "F-IPC6-REV-2",
            "F-IPC6-REV-3",
            "F-IPC6-REV-4",
            "F-IPC6-REV-5",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    /// TRACK-U `| ipc-fase6-corr |` END row (or a successor's), the
    /// lib.rs END decl (or a successor's), the sorted MODS/ROWS
    /// admits, the corr lane doc and the sidecar all present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| ipc-fase6-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| ipc-fase6-corr |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_ipc_fase6;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_ipc_fase6;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_ipc_fase6\""),
            "MODS missing the corr admit"
        );
        assert!(
            lib.contains("\"| ipc-fase6-corr |\""),
            "ROWS missing the corr admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc must be US-ASCII");
        for id in [
            "F-IPC6-REV-1",
            "F-IPC6-REV-2",
            "F-IPC6-REV-3",
            "F-IPC6-REV-4",
            "F-IPC6-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        let own = include_str!("r_corr_ipc_fase6.rs");
        assert!(own.is_ascii(), "pin file must be US-ASCII");
    }
}
