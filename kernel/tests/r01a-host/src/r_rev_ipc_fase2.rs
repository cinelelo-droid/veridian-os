//! Review lane `rev-ipc-fase2` — hostile independent review pins for
//! lane `ipc-fase2` @`d3e28cfff` (PR #121 — IPC Fase 2 of the
//! evolution program: the non-blocking doors `SYS_NBSEND` (row 89) /
//! `SYS_NBRECV` (row 90) + the typed refusal `SYS_ERR_IPC_WOULD_BLOCK`;
//! review doc `docs/reviews/REVIEW_IPC_FASE2.md`). Read-only on
//! production files and on the lane's own files: every committed
//! claim was re-derived first-hand at the fused tip
//! (`feat/ipc-fase2` union-merged onto `origin/wave1/integration`
//! carrying `corr-exp-irq`; merge-base `b538af30e`) — the `rev_*`
//! legs re-read the shipped shapes and the defect pins assert the
//! FIXED shape against the merged tree.
//!
//! Verdict REVISE — 0c/1M/1m/0n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC2-REV-1 (M): `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX - 21`
//!   collides with the fused `SYS_ERR_IRQ_*` band — on this base
//!   `SYS_ERR_IRQ_VECTOR` already owns `MAX-21`
//!   (`shared/src/syscall_abi.rs` + the kernel twin). Two different
//!   typed refusal classes (NB-poll-empty vs IRQ-vector-refused) share
//!   one wire word: a receiver cannot distinguish them, and the lane's
//!   own "distinct from `SYS_ERR_IPC_TIMEOUT`" argument extends to
//!   IRQ_VECTOR. The lapse-floor re-point is likewise contested — the
//!   lane set `LAPSE_BAND_FLOOR = SYS_ERR_IPC_WOULD_BLOCK`, the merged
//!   base keeps `SYS_ERR_IRQ_BOUND`; either resolution without a
//!   renumber is broken (re-point on the colliding code is a no-op
//!   alias; keep IRQ_BOUND and a corrective renumber of WOULD_BLOCK
//!   below the band silently flips `is_lapse_word(WOULD_BLOCK)` to
//!   false). Per F-EXPIRQ-REV-1 (newer lane yields): the corrective
//!   leg renumbers WOULD_BLOCK to `MAX-25` (next free below the IRQ
//!   band) and re-points `LAPSE_BAND_FLOOR` to it on both twins, with
//!   the contract's error table + deferred-ledger free band re-aimed
//!   (`MAX-22+` → `MAX-26+`).
//! - F-IPC2-REV-2 (m): stale "row 88 parked" claims land on a base
//!   where row 88 is armed. `abi_gates.rs` keeps `PARKED_ROWS = [88]`
//!   (the density gate now skips an ARMED row — benign today, a real
//!   squat hole if 88's owner is renumbered again); the lane's own pin
//!   `anchors_nb_rows_error_and_lapse_floor` asserts `!abi.contains("=88;")`
//!   — red on the fused tip; the ADR's row-88 ledger cell says "const
//!   não declarada neste branch" and `docs/tracku/IPC_FASE2.md` +
//!   the lane sidecar carry the same stale reservation text.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use veridian_shared::syscall_abi::{is_lapse_word, SYS_ERR_IPC_WOULD_BLOCK};

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const ABI_GATES: &str = "kernel/tests/r01a-host/src/abi_gates.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase2.rs";
    const ADR: &str = "docs/adr/IPC-FASE2.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE2.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase2.cmd.txt";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase2.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE2.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    // ── F-IPC2-REV-1 (M): WOULD_BLOCK code collision + contested floor ──
    // Fixed shape: WOULD_BLOCK is renumbered off the fused IRQ band
    // (u64::MAX - 21 is corr-exp-irq's SYS_ERR_IRQ_VECTOR on this base)
    // — the corrective leg owns the renumber (per F-EXPIRQ-REV-1 the
    // newer lane yields; next free code below the band is MAX-25).
    #[test]
    fn defect_M_ipc2_rev1_would_block_collides_irq_band() {
        for path in [SHARED_ABI, KERNEL_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(
                !abi.contains("SYS_ERR_IPC_WOULD_BLOCK:u64=u64::MAX-21"),
                "F-IPC2-REV-1: {path} still binds SYS_ERR_IPC_WOULD_BLOCK \
                 to u64::MAX-21 — the fused base's SYS_ERR_IRQ_VECTOR \
                 already owns that wire word; two typed refusal classes \
                 are indistinguishable"
            );
        }
        // The contract's error table must not map MAX-21 to
        // WOULD_BLOCK — on the fused tip it renders the collision as a
        // second `MAX-21` row.
        let contract = flat(&read_anchor(CONTRACT));
        assert!(
            !contract.contains("|`MAX-21`|`SYS_ERR_IPC_WOULD_BLOCK`"),
            "F-IPC2-REV-1: the contract still maps MAX-21 to \
             SYS_ERR_IPC_WOULD_BLOCK — the table now names two \
             different refusals for one wire word"
        );
    }

    // Fixed shape: after the renumber, LAPSE_BAND_FLOOR names
    // WOULD_BLOCK (the band's new lowest armed member) on the shared
    // twin, and is_lapse_word still classifies it — the floor must
    // follow the renumber or the refusal silently stops being lapse.
    #[test]
    fn defect_M_ipc2_rev1_lapse_floor_must_follow_renumber() {
        // LAPSE_BAND_FLOOR lives on the shared twin only.
        let abi = flat(&read_anchor(SHARED_ABI));
        assert!(
            abi.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */
            "F-IPC2-REV-1: LAPSE_BAND_FLOOR does not name \
             SYS_ERR_IPC_WOULD_BLOCK — the floor must re-point to \
             the renumbered lowest armed refusal (merged base keeps \
             SYS_ERR_IRQ_BOUND; the lane re-pointed to WOULD_BLOCK \
             on the colliding code)"
        );
        // Invariant leg — green today, must STAY green across the
        // corrective leg: a would-block refusal is a lapse-class word.
        assert!(
            is_lapse_word(SYS_ERR_IPC_WOULD_BLOCK),
            "F-IPC2-REV-1: SYS_ERR_IPC_WOULD_BLOCK no longer classifies \
             as a lapse word — the renumber dropped it below the floor \
             without re-pointing LAPSE_BAND_FLOOR"
        );
    }

    // ── F-IPC2-REV-2 (m): stale row-88-parked claims on an armed row ──
    // Fixed shape: the PARKED_ROWS reservation is removed (row 88 is
    // armed by SYS_IRQ_CONTROL on the fused base) and the lane's docs/
    // pins stop claiming 88 is unclaimed on "this branch".
    #[test]
    fn defect_m_ipc2_rev2_parked_row_88_stale_claims() {
        let gates = flat(&read_anchor(ABI_GATES));
        assert!(
            !gates.contains("PARKED_ROWS:&[u64]=&[88]"),
            "F-IPC2-REV-2: PARKED_ROWS still reserves row 88 — on the \
             fused base SYS_IRQ_CONTROL owns it; the density gate now \
             skips an ARMED row"
        );
        let pin = flat(&read_anchor(LANEPIN));
        assert!(
            !pin.contains("row88isparked"),
            "F-IPC2-REV-2: the lane's own pin still asserts no const \
             claims row 88 — red on the fused tip (SYS_IRQ_CONTROL = 88)"
        );
        let adr = flat(&read_anchor(ADR));
        assert!(
            !adr.contains("constnãodeclaradanestebranch"),
            "F-IPC2-REV-2: the ADR's row-88 cell still claims the const \
             is undeclared on this branch"
        );
        let doc = flat(&read_anchor(LANEDOC));
        assert!(
            !doc.contains("linha88parqueada"),
            "F-IPC2-REV-2: docs/tracku/IPC_FASE2.md still describes row \
             88 as parked"
        );
        let sidecar = flat(&read_anchor(LANE_SIDECAR));
        assert!(
            !sidecar.contains("row88deliberadamenteparked"),
            "F-IPC2-REV-2: the lane sidecar still describes row 88 as \
             deliberately parked"
        );
    }

    // ── Verified-sound legs (green on the fused tip) ────────────────

    /// The NB rows/arm bindings land verbatim: consts on both twins,
    /// dispatch arms keyed on them, register maps equal to rows 1/2
    /// (verified first-hand against SYS_SEND/SYS_RECV arms — identical
    /// field order RDI=ep, RSI=msg ptr, RDX/R10/R9, R15 unused).
    #[test]
    fn rev_ipc2_nb_doors_armed_on_rows_89_90() {
        for path in [SHARED_ABI, KERNEL_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(abi.contains("SYS_NBSEND:u64=89"), "{path}: row 89 lost");
            assert!(abi.contains("SYS_NBRECV:u64=90"), "{path}: row 90 lost");
        }
        let m = flat(&read_anchor(SYSCALL_MOD));
        assert!(m.contains("SYS_NBSEND=>"), "NBSEND dispatch arm lost");
        assert!(m.contains("SYS_NBRECV=>"), "NBRECV dispatch arm lost");
        let fp = flat(&read_anchor(FASTPATH));
        assert!(
            !fp.contains("cmprax,89") && !fp.contains("cmprax,90"),
            "NB doors must not enter the fastpath"
        );
    }

    /// WouldBlock maps to the typed refusal on both doors, and the
    /// blocking doors' WouldBlock arms are unreachable!.
    #[test]
    fn rev_ipc2_would_block_maps_typed_refusal() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        assert!(
            m.contains(
                "IpcSendOutcome::WouldBlock=>{returncrate::syscall::abi::SYS_ERR_IPC_WOULD_BLOCK;"
            ),
            "NBSEND WouldBlock arm does not map to SYS_ERR_IPC_WOULD_BLOCK"
        );
        assert!(
            m.contains("ReceiveResult::WouldBlock=>SYS_ERR_IPC_WOULD_BLOCK"),
            "NBRECV WouldBlock arm does not map to SYS_ERR_IPC_WOULD_BLOCK"
        );
        assert!(
            m.contains("non-blockingsendreportedBlocked")
                && m.contains("non-blockingrecvreportedBlocked")
                && m.contains("blockingsendreportedWouldBlock")
                && m.contains("blockingrecvreportedWouldBlock"),
            "cross-door unreachable! arms lost (impossible discriminants)"
        );
    }

    /// The deliver-or-refuse mechanism exists where claimed: endpoint
    /// nb twins sharing the rendezvous pop consults, space.rs checked
    /// ops running the window veto + refused-sender sweep under
    /// CAP_SPACE, and the WouldBlock discriminants.
    #[test]
    fn rev_ipc2_nb_mechanism_anchors() {
        let ep = flat(&read_anchor(ENDPOINT));
        for anchor in [
            "fnsend_nb",
            "fnreceive_nb",
            "SendResult::WouldBlock",
            "ReceiveResult::WouldBlock",
        ] {
            assert!(ep.contains(anchor), "endpoint.rs anchor lost: {anchor}");
        }
        let space = flat(&read_anchor(SPACE));
        for anchor in [
            "fnipc_endpoint_send_nb_window_checked",
            "fnipc_endpoint_recv_nb_window_checked",
            "IpcSendOutcome::WouldBlock",
            "ipc_recv_window_fits",
            "ipc_skip_refused_senders",
        ] {
            assert!(space.contains(anchor), "space.rs anchor lost: {anchor}");
        }
    }

    /// On the fused tip WOULD_BLOCK numerically aliases
    /// SYS_ERR_IRQ_VECTOR and classifies as a lapse word under the
    /// merged floor — the concrete REV-1 evidence, pinned so the
    /// corrective leg's diff to these arms is visible.
    #[test]
    fn rev_ipc2_rev1_collision_is_live_on_fused_tip() {
        assert_ne!(
            SYS_ERR_IPC_WOULD_BLOCK,
            crate::syscall::SYS_ERR_IRQ_VECTOR,
            "F-IPC2-REV-1 evidence: the collision is live — both names \
             resolve to u64::MAX-21 on this head"
        );
        assert!(
            is_lapse_word(SYS_ERR_IPC_WOULD_BLOCK),
            "WOULD_BLOCK should classify as a lapse word at fused tip"
        );
    }

    /// Bookkeeping: TRACK-U carries this review's END row, the lib.rs
    /// admits sit sorted with the END decl, and the review artifacts
    /// exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-ipc-fase2): fused-tip row census */ /* Re-aim (rev-ipc-fase2): +1 review END row at fused tip */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_ipc_fase2::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| rev-ipc-fase2 |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_ipc_fase2\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-ipc-fase2 |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_ipc_fase2;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
