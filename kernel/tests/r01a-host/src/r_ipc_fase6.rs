//! r_ipc_fase6 — lane `ipc-fase6` (IPC Fase 6): PRIORITY-INHERITANCE
//! HONESTY + CAP_SPACE DECISION RECORD. Doc-heavy, code-light -- zero
//! semantic change: `pi-inheritance-order` is now documented as
//! BEST-EFFORT everywhere it is observable. A successful ordered scan
//! delivers the live waiter with the highest `effective_priority`
//! (FIFO among equals, queues stay FIFO-linked -- C2-D5), but the scan
//! is a single O(queue-length) `try_lock` walk that ANY contended node
//! aborts whole -- even a node the walk would itself skip -- so a
//! contended attempt delivers nothing (blocking caller queues itself,
//! NB doors take `SYS_ERR_IPC_WOULD_BLOCK`, fastpath leg-1 returns 0
//! to the slowpath while the chained REPLY_RECV leg parks the
//! server): never a silent FIFO degrade. A contended scan reads as an
//! empty queue at every consult -- already-queued live peers stay
//! stranded (both queues can hold live waiters) until a new arrival
//! or a parked waiter's own R15 deadline. The compared
//! `effective_priority` values are per-node instant reads recomputed
//! only on the closed D4 event set (bounded staleness, D8), and
//! donation is priority-only -- `SchedContext` stays the sole CPU-time
//! authority (D6). No hard-RT promise exists anywhere in the contract
//! (audit recorded); an R15 deadline bounds the WAIT, never the wake
//! order or service time. The CAP_SPACE no-decomposition decision is
//! recorded with its revisit gate (the Fase-0 model verifies a formal
//! lock order first); MCS-style scheduling contexts are named for a
//! separate ADR. ADR `docs/adr/IPC-FASE6.md`.
//!
//! What this lane pins:
//!   * contract anchors: the feature-list split (`pi-inheritance`
//!     invisible / `pi-inheritance-order` observable-best-effort,
//!     neither gate in the default profile), the Fase-6 dispositions
//!     section's best-effort wording (abort-all-on-contention scan,
//!     per-node instant reads, D6 budget authority), the
//!     head=delivery-selection-candidate re-read, the no-real-time
//!     audit record, and the CAP_SPACE decision record with its
//!     model-verified-lock-order gate and the separate-ADR naming;
//!   * kernel comment anchors: the `Best-effort (IPC Fase 6)`
//!     qualifiers on `select_max_effective`, `pop_send`, `pop_recv`
//!     and both fastpath C2-D5 comments, still next to the verbatim
//!     `THREADS[idx].try_lock()?` mechanism they describe;
//!   * model anchors: the Fase-6 faithfulness-map row, the
//!     selection-order-unmodelled notes in lib.rs and model.rs, and
//!     the corrected Fase-0..6 header;
//!   * sweep pin: the contract carries no hard-RT promise phrases
//!     (worst-case / bounded latency / WCET / priority inversion /
//!     guaranteed delivery / hard real-time all absent);
//!   * feature-gate pin: both PI gates stay out of the default
//!     profile in `kernel/Cargo.toml`;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE6.md`, contract
//!     "Recorded dispositions (IPC Fase 6", lane doc
//!     `docs/tracku/IPC_FASE6.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase6.cmd.txt`, the TRACK-U
//!     `| ipc-fase6-* |` END row, this decl at lib.rs END, and the
//!     sorted `successor_admits` MODS/ROWS inserts.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase6.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE6.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE6.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CARGO_TOML: &str = "kernel/Cargo.toml";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MODEL_LIB: &str = "kernel/tests/ipc-model/src/lib.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the FLATTENED source from `start_marker` to `end_marker`.
    /// Panics when either is absent -- a moved anchor is a pin failure,
    /// never a silent pass.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    // ---------------------------------------------------------------
    // Contract anchors -- the Fase-6 dispositions + feature list.
    // ---------------------------------------------------------------

    /// The Fase-6 dispositions section: best-effort ordered delivery
    /// (abort-all-on-contention O(n) scan, per-node instant reads, D6
    /// budget authority), the head=candidate re-read, the recorded
    /// no-RT audit, and the CAP_SPACE decision record with its
    /// model-first gate and the named separate ADR.
    #[test]
    fn anchors_contract_fase6_dispositions() {
        let body = flat_between(
            &read_anchor(CONTRACT),
            "###Recordeddispositions(IPCFase6",
            "###Amendmentrule",
        );
        for anchor in [
            "pi-inheritance-order`(non-default;implies`pi-inheritance`)",
            // O(n) try_lock scan, one contended node aborts it whole.
            "for_in0..MAX_THREADS",
            "abortsthewholeselection",
            // failure modes defer, never degrade silently to FIFO.
            "SYS_ERR_IPC_WOULD_BLOCK",
            "asilentFIFOdegrade",
            // observed-at-different-instants effective priorities.
            "boundedstaleness",
            "soleCPU-timeauthority",
            // "head" redefined as the delivery-selection candidate.
            "readsasthedelivery-selectioncandidate",
            "SYS_ERR_IPC_NO_RECV_SLOTS",
            // the audit record: zero hard-RT anywhere.
            "Noreal-timeguaranteeexistsanywhereinthiscontract",
            // the CAP_SPACE decision record + its revisit gate.
            "therecordeddecisionNOTtodoit",
            "spin::Mutex<CapabilitySpace>",
            "CORE_QUEUE_COUNT=4",
            "CAP_SPACE->THREADS[i]",
            // MCS-style scheduling contexts -> a separate ADR.
            "aseparateADR",
            // model note: no new states; selection unmodelled.
            "zeronewstates",
            "selectionorderandprioritiesaredeliberatelyunmodelled",
            "docs/adr/IPC-FASE6.md",
        ] {
            assert!(
                body.contains(anchor),
                "contract Fase-6 section lost {anchor}"
            );
        }
    }

    /// The feature-gated surface list now names `pi-inheritance-order`
    /// and splits the invisibility claim: donation stays internal,
    /// the ORDER is observable but best-effort, and neither gate is in
    /// the default profile.
    #[test]
    fn anchors_contract_feature_list_pi_order() {
        let body = flat_between(
            &read_anchor(CONTRACT),
            "Feature-gatedsurfaceinthiscontract:",
            "###Stabilityclassification",
        );
        assert_in_order(
            &body,
            &[
                "`pi-inheritance`",
                "`pi-inheritance-order`",
                "**observable**",
                "**best-effort**",
                "NeitherPIgateisinthe",
            ],
        );
    }

    /// The audit's positive side: the contract never carries a
    /// hard-real-time promise phrase -- any of these landing is a pin
    /// failure, not a renegotiation.
    #[test]
    fn contract_has_no_hard_rt_promise() {
        let c = flat(&read_anchor(CONTRACT));
        for banned in [
            "worst-case",
            "hardreal-time",
            "boundedlatency",
            "WCET",
            "priorityinversion",
            "guaranteeddelivery",
        ] {
            assert!(
                !c.contains(banned),
                "contract overpromises: `{banned}` present"
            );
        }
    }

    // ---------------------------------------------------------------
    // Kernel comment anchors -- claim now matches mechanism.
    // ---------------------------------------------------------------

    /// `select_max_effective`'s doc carries the best-effort qualifier
    /// right beside the verbatim mechanism it describes: the
    /// `for _ in 0..MAX_THREADS` walk and the all-or-nothing
    /// `THREADS[idx].try_lock()?` per-node read.
    #[test]
    fn anchors_endpoint_ordered_selection_is_best_effort() {
        let e = flat(&read_anchor(ENDPOINT));
        for anchor in [
            // the doc comment's new best-effort paragraph.
            "Best-effort(IPCFase6):thewalkisO(queuelength)",
            "successfulpickordersoverobserved",
            // the mechanism it qualifies -- unchanged.
            "for_in0..MAX_THREADS",
            "letg=THREADS[idx].try_lock()?;",
        ] {
            assert!(e.contains(anchor), "endpoint.rs lost {anchor}");
        }
        // pop_send + pop_recv carry the same qualifier, verbatim each.
        assert_eq!(
            e.matches("scanfailsthispopoutright").count(),
            2,
            "pop_send/pop_recv lost the contended-aborts qualifier"
        );
    }

    /// Both fastpath C2-D5 comments carry the same best-effort
    /// qualifier -- a contended scan returns 0 on leg 1 / parks the
    /// server on the chained REPLY_RECV leg.
    #[test]
    fn anchors_fastpath_ordered_select_comments() {
        let s = flat(&read_anchor(FASTPATH));
        for anchor in [
            // send-side select: abort -> `return 0` like every miss.
            "acontendednodeabortstheO(n)scan",
            "andthelegreturns0likeeveryfastpathmiss",
            // reply-side select: same abort; the miss arm parks.
            "andthelegparkstheserverlikeanemptyqueue",
        ] {
            assert!(s.contains(anchor), "syscall.rs fastpath lost {anchor}");
        }
    }

    /// Both PI gates stay OUT of the default profile: donation core
    /// empty, order implies it, and the file itself says the default
    /// profile carries no PI code.
    #[test]
    fn anchors_both_pi_gates_off_default() {
        let t = flat(&read_anchor(CARGO_TOML));
        for anchor in [
            "thedefaultprofilecarriesnoPIcode",
            "pi-inheritance=[]",
            "pi-inheritance-order=[\"pi-inheritance\"]",
        ] {
            assert!(t.contains(anchor), "kernel/Cargo.toml lost {anchor}");
        }
    }

    // ---------------------------------------------------------------
    // Model anchors -- the recorded selection-abstraction assumption.
    // ---------------------------------------------------------------

    /// The model documents that selection order is unmodelled: the
    /// Fase-6 faithfulness-map row, the lib.rs note (pop arm = first
    /// live waiter as canonical representative; invariants quantify
    /// over the wait lifecycle, not the selection index), the
    /// model.rs `## Selection order` section, and the corrected
    /// Fase-0..6 header (Fase 4's surface was already modelled).
    #[test]
    fn anchors_model_selection_unmodelled() {
        let l = flat(&read_anchor(MODEL_LIB));
        for anchor in [
            "IPCFase0+Fase1+Fase2+Fase3+Fase4+Fase5+Fase6",
            "ordereddeliveryunder`pi-inheritance-order`(Fase6)",
            "Selectionorderisdeliberatelyunmodelled(IPCFase6)",
            "theFIRSTlivewaiterasthecanonicalrepresentativeof",
            "adeliverablewaiter",
        ] {
            assert!(l.contains(anchor), "ipc-model lib.rs lost {anchor}");
        }
        let m = flat(&read_anchor(MODEL));
        for anchor in [
            "##Selectionorder",
            "Unmodelledbydesign(IPCFase6)",
            "addsnonewstateortransitionfortheSELECTIONINDEX",
        ] {
            assert!(m.contains(anchor), "ipc-model model.rs lost {anchor}");
        }
    }

    // ---------------------------------------------------------------
    // Bookkeeping -- ADR, lane doc, tracker row, sidecar, own decl.
    // ---------------------------------------------------------------

    /// ADR + lane doc + the lib.rs END decl + sorted admits + TRACK-U
    /// END row + sidecar presence -- the lane's full record.
    #[test]
    fn bookkeeping_lane_record_complete() {
        let adr = read_anchor(ADR);
        for anchor in [
            "best-effort",
            "CAP_SPACE",
            "pi-inheritance-order",
            "RATIFICADO",
            "Decisão",
            "separado",
        ] {
            assert!(adr.contains(anchor), "ADR lost {anchor}");
        }
        let doc = read_anchor(LANEDOC);
        assert!(doc.contains("IPC-FASE6") || doc.contains("Fase 6"));
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| ipc-fase6"),
            "TRACK-U lost the ipc-fase6 END row"
        );
        let _sidecar = read_anchor(SIDECAR);
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.trim_end().ends_with("pub mod r_ipc_fase6;")
                || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "r_ipc_fase6 must be the LAST decl at lib.rs END"
        );
        assert!(crate::successor_admits("pub mod r_ipc_fase6;"));
        assert!(crate::successor_admits("| ipc-fase6-pi-honesty |"));
    }
}
