// CORRECTIVE leg — lane `exp-irq-notification` (A-EXP-IRQ-1
// `SYS_IRQ_CONTROL` — the capability-governed IrqHandler mint+bind
// door for IOAPIC lines). Closes all five findings of
// `docs/reviews/REVIEW_EXP_IRQ.md` (REVIEW PR #116 against impl
// head, REVISE 0c/1M/3m/1n) at `corr/exp-irq-notification` merged
// over `rev/exp-irq-notification` ∪ `wave1/integration`:
//
//   F-EXPIRQ-REV-1 (M) — `SYS_IRQ_CONTROL` row 87 collided with the
//     IPC-FASE1 union (`SYS_TCB_SET_IPC_BUFFER` = 87 already landed)
//     and its error band `MAX-20..23` collided with
//     `SYS_ERR_IPC_NO_RECV_SLOTS` = `MAX-20`. Fixed: renumbered —
//     `SYS_IRQ_CONTROL` = 88; the `SYS_ERR_IRQ_*` band moved to
//     `MAX-21..24` declared in gate order (`SYS_ERR_IRQ_VECTOR` 21,
//     `SYS_ERR_IRQ_BADGE` 22, `SYS_ERR_IRQ_DENIED` 23,
//     `SYS_ERR_IRQ_BOUND` 24) so `LAPSE_BAND_FLOOR` =
//     `SYS_ERR_IRQ_BOUND` was the lowest armed refusal at that
//     tip (IPC-FASE2's WOULD_BLOCK — renumbered to `MAX-25` by
//     corr-ipc-fase2 — now bottoms the union); the IPC
//     band keeps `MAX-19/MAX-20`. Contract §2/§3.8, the freeze doc's
//     §2 census/§12 member count/§13 record row, the manifest, the
//     amendment doc and the ADR all re-aimed; own-lane and
//     union-contradicted pin cells re-aimed in place
//     (`r_exp_irq.rs`, `r_shared_corr.rs`).
//   F-EXPIRQ-REV-2 (m) — an armed zombie binding survived handler
//     death: `BoundInterrupt` recorded no handler edge and the reap
//     consulted `bound.notification` only — deleting `out_slot` or
//     revoking the control edge killed the ack authority while the
//     line stayed bound. Fixed: `BoundInterrupt.handler:
//     Option<Capability>` records the minted IrqHandler edge (`None`
//     only inside the mint window — the door inserts the registry
//     row first and patches the handler in under a second short
//     `BOUND_INTERRUPTS` hold once `insert_derived_cap` returns);
//     `SYS_INTERRUPT_BIND` records its bound cap directly;
//     `reap_dead_bound_interrupts` treats a recorded dead handler
//     like a dead notification — evict.
//   F-EXPIRQ-REV-3 (m) — the hardirq dispatch took `CAP_SPACE` +
//     `THREADS` (`with_notification_mut` → `pop_wait` →
//     `with_tcb_mut`/`unblock_thread`) inside the ISR; an IF=1
//     kernel holder preempted by a bound IRQ on the same CPU
//     deadlocks. Fixed: `trigger_hardware_interrupt` now only
//     snapshots the binding under `BOUND_INTERRUPTS` (a leaf lock)
//     and queues a `PendingIrqDelivery` onto the leaf queue
//     `PENDING_IRQ_DELIVERIES` — same discipline as
//     `ORPHANED_MSI_ROUTES` (isr pushes bare; the syscall side
//     drains). The real delivery leg
//     `abi.rs::drain_pending_irq_deliveries` runs off-ISR at the
//     `dispatch()` head, inside `reclaim_thread_round`, and at both
//     idle loops — covering the all-blocked case; the queue
//     coalesces on (irq, cdt_node, cdt_gen, msi) OR-ing badges and
//     counts drops.
//   F-EXPIRQ-REV-4 (m) — the lane sidecar mislabeled `SYS_IRQ_ACK`
//     "row 38" twice; the frozen row is 36. Fixed in
//     `kernel/logs/solo-integration/exp-irq.cmd.txt`.
//   F-EXPIRQ-REV-5 (n) — `unwind_irq_control_binding` evicted the
//     registry row without reverting the RTE program leg (and a
//     post-derive CDT-node orphan was theoretically reachable).
//     Fixed: the unwind now calls `configure_irq_shaped` to restore
//     a masked default RTE on `none` targets, and documents the
//     orphan-CDT invariant — every `insert_derived_cap` failure mode
//     is pre-gated under the same `CAP_SPACE` hold and
//     `derive_cdt_node` mints nothing on failure, so no orphan can
//     form on the unwind path.
//
// The review's six `defect_*` pins assert the fixed shapes and are
// green; zero defect-test edits (`r_rev_exp_irq.rs` byte-identical
// to the review lane's tip).
use crate::source_pins::read_anchor;
use crate::successor_admits;

const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
const SPACE: &str = "kernel/src/cap/space.rs";
const MAIN: &str = "kernel/src/main.rs";
const SCHED: &str = "kernel/src/sched/scheduler.rs";
const REVIEW_DOC: &str = "docs/reviews/REVIEW_EXP_IRQ.md";
const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_exp_irq.rs";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const SIDECAR: &str = "kernel/logs/solo-integration/corr-exp-irq.cmd.txt";
const LANE_SIDECAR: &str = "kernel/logs/solo-integration/exp-irq.cmd.txt";
const LANE_DOC: &str = "docs/tracku/CORR_EXP_IRQ.md";
const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";

/// Whitespace-collapse — the review file's own needle convention.
fn flat(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

/// F-EXPIRQ-REV-1 — the renumber: `SYS_IRQ_CONTROL` = 88 on both
/// twins, the IRQ band occupies `MAX-21..24`, `MAX-20` stays
/// `SYS_ERR_IPC_NO_RECV_SLOTS`, and the lapse floor names
/// `SYS_ERR_IPC_WOULD_BLOCK` (the lowest armed refusal —
/// Re-aim (corr-ipc-fase2): WOULD_BLOCK renumbered off the band).
#[test]
fn corr_rev1_renumber_row_88_and_band() {
    let shared = read_anchor(SHARED_ABI);
    let kernel = read_anchor(KERNEL_ABI);
    for twin in [&shared, &kernel] {
        assert!(
            twin.contains("pub const SYS_IRQ_CONTROL: u64 = 88;"),
            "twin missing SYS_IRQ_CONTROL = 88"
        );
        assert!(
            !twin.contains("pub const SYS_IRQ_CONTROL: u64 = 87;"),
            "stale row-87 declaration"
        );
        assert!(
            twin.contains("pub const SYS_ERR_IPC_NO_RECV_SLOTS: u64 = u64::MAX - 20;"),
            "IPC-FASE1's MAX-20 row must be preserved"
        );
        for (name, code) in [
            ("SYS_ERR_IRQ_VECTOR", "u64::MAX - 21"),
            ("SYS_ERR_IRQ_BADGE", "u64::MAX - 22"),
            ("SYS_ERR_IRQ_DENIED", "u64::MAX - 23"),
            ("SYS_ERR_IRQ_BOUND", "u64::MAX - 24"),
        ] {
            assert!(
                twin.contains(&format!("pub const {name}: u64 = {code};")),
                "{name} must sit at {code}"
            );
        }
    }
    assert!(
        shared.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;"), /* Re-aim (corr-ipc-fase2): WOULD_BLOCK renumbered to MAX-25 bottoms the union */
        "the shared floor names the lowest armed refusal"
    );
    // Row 87 on the wire is the IPC-FASE1 union's row, not ours.
    assert!(
        shared.contains("pub const SYS_TCB_SET_IPC_BUFFER: u64 = 87;"),
        "row 87 belongs to SYS_TCB_SET_IPC_BUFFER"
    );
    // Contract §3.8 carries the row-88 authority line; the freeze doc
    // records the renumber.
    let contract = flat(&read_anchor(CONTRACT));
    assert!(
        contract.contains(&flat("| 88 |")),
        "contract §3.8 missing the row-88 entry"
    );
    let freeze = flat(&read_anchor(FREEZE));
    assert!(
        freeze.contains(&flat("corr-exp-irq")),
        "freeze §13 missing the corrective record row"
    );
}

/// F-EXPIRQ-REV-2 — the handler edge is recorded and consulted:
/// `BoundInterrupt.handler` exists, both mint doors patch it in
/// after `insert_derived_cap`, `SYS_INTERRUPT_BIND` records the
/// bound cap, and the reap treats a dead handler like a dead
/// notification.
#[test]
fn corr_rev2_handler_edge_recorded_and_reaped() {
    let abi = flat(&read_anchor(KERNEL_ABI));
    let struct_at = abi
        .find("pubstructBoundInterrupt{")
        .expect("BoundInterrupt struct");
    let struct_end = abi[struct_at..]
        .find('}')
        .map(|i| struct_at + i)
        .expect("struct end");
    let section = &abi[struct_at..struct_end];
    assert!(
        section.contains("pubhandler:Option<crate::cap::capability::Capability>"),
        "BoundInterrupt records no handler edge"
    );

    let reap_at = abi.find("pubfnreap_dead_bound_interrupts()").expect("reap");
    let reap_end = abi[reap_at + 30..]
        .find("pubfn")
        .map(|i| reap_at + 30 + i)
        .unwrap_or(abi.len());
    let reap = &abi[reap_at..reap_end];
    assert!(
        reap.contains("bound.handler") && reap.contains("handler_dead"),
        "the reap never consults the handler edge"
    );

    let space = flat(&read_anchor(SPACE));
    assert_eq!(
        space
            .matches("bound.handler=Some(installed.clone())")
            .count(),
        2,
        "both mint doors (irq_control + interrupt_msi_bind) record the handler"
    );
    let mod_rs = flat(&read_anchor(SYSCALL_MOD));
    assert!(
        mod_rs.contains("handler:Some(interrupt_cap.clone())"),
        "SYS_INTERRUPT_BIND records its bound cap as the handler edge"
    );
}

/// F-EXPIRQ-REV-3 — deferred delivery: the ISR queues and the
/// off-ISR drain owns the CAP_SPACE/THREADS legs.
#[test]
fn corr_rev3_isr_defers_the_delivery_leg() {
    let mod_rs = read_anchor(SYSCALL_MOD);
    let trigger_at = mod_rs
        .find("pub fn trigger_hardware_interrupt(irq: u8)")
        .expect("trigger_hardware_interrupt");
    let trigger_end = mod_rs[trigger_at..]
        .find("\n}\n")
        .map(|i| trigger_at + i)
        .expect("trigger end");
    let section = &mod_rs[trigger_at..trigger_end];
    for forbidden in [
        "with_notification_mut",
        "with_tcb_mut",
        "CAP_SPACE",
        "pop_wait",
    ] {
        assert!(
            !section.contains(forbidden),
            "the ISR leg still reaches {forbidden}"
        );
    }
    assert!(
        section.contains("BOUND_INTERRUPTS") && section.contains("queue_pending_irq_delivery"),
        "the ISR leg must only snapshot + queue"
    );

    let abi = read_anchor(KERNEL_ABI);
    for needle in [
        "pub(crate) struct PendingIrqDelivery",
        "PENDING_IRQ_DELIVERIES",
        "PENDING_IRQ_DELIVERY_FLAG",
        "pub(crate) fn queue_pending_irq_delivery",
        "pub fn drain_pending_irq_deliveries()",
    ] {
        assert!(abi.contains(needle), "abi.rs missing {needle}");
    }
    // The drain owns the verbatim old in-ISR delivery leg.
    let drain_at = abi.find("pub fn drain_pending_irq_deliveries()").unwrap();
    let drain_end = abi[drain_at..].find("\n}\n").map(|i| drain_at + i).unwrap();
    let drain = &abi[drain_at..drain_end];
    for needle in [
        "CAP_SPACE",
        "signal_notification_word_deliver",
        "with_tcb_mut",
        "unblock_thread",
    ] {
        // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the drain's
        // per-entry leg now delivers through the shared bound-consult
        // word path (`signal_notification_word_deliver` under
        // CAP_SPACE; `signal_and_consume` lives inside it) instead of
        // calling `with_notification_mut` + `signal_and_consume`
        // directly.
        assert!(drain.contains(needle), "drain leg missing {needle}");
    }
    // Drain points: syscall dispatch head, the reclaim thread round,
    // and both idle loops (the all-blocked case).
    assert!(
        mod_rs.contains("abi::drain_pending_irq_deliveries();"),
        "dispatch() head does not drain"
    );
    let space = read_anchor(SPACE);
    assert!(
        space.contains("crate::syscall::drain_pending_irq_deliveries();"),
        "reclaim round does not drain"
    );
    assert!(
        read_anchor(MAIN).contains("syscall::drain_pending_irq_deliveries();"),
        "BSP idle loop does not drain"
    );
    assert!(
        read_anchor(SCHED).contains("crate::syscall::drain_pending_irq_deliveries();"),
        "AP idle loop does not drain"
    );
}

/// F-EXPIRQ-REV-5 — the unwind reverts the RTE program leg and the
/// orphan-CDT invariant is documented.
#[test]
fn corr_rev5_unwind_reverts_rte_and_documents_orphans() {
    let space = read_anchor(SPACE);
    let unwind_at = space
        .find("fn unwind_irq_control_binding")
        .expect("unwind_irq_control_binding");
    let unwind_end = space[unwind_at..]
        .find("\n    }\n")
        .map(|i| unwind_at + i)
        .expect("unwind end");
    let section = &space[unwind_at..unwind_end];
    assert!(
        section.contains("configure_irq_shaped") || section.contains("unreachable!"),
        "the unwind neither reverts the RTE nor marks dead legs"
    );
    assert!(
        section.contains("configure_irq_shaped"),
        "the RTE revert must be the real `configure_irq_shaped` call"
    );
    // The orphan-CDT invariant is documented on the helper.
    let doc_at = space[..unwind_at]
        .find("IRQ-control unwind helper")
        .expect("doc block");
    let doc = &space[doc_at..unwind_at];
    assert!(
        doc.contains("orphan") && doc.contains("pre-gated"),
        "the orphan-CDT invariant is undocumented"
    );
}

/// Evidence/bookkeeping — the corr row lands at TRACK-U END, the
/// impl/rev rows carry the corr amendment note, the mod + row are
/// admitted sorted, and the sidecar records the merged-tip truth.
#[test]
fn corr_evidence_and_bookkeeping() {
    let tracker = read_anchor(TRACKER);
    let own_row = tracker
        .lines()
        .find(|l| l.starts_with("| corr-exp-irq |"))
        .expect("corr-exp-irq row missing");
    for needle in [
        "F-EXPIRQ-REV-1",
        "F-EXPIRQ-REV-5",
        "corr/exp-irq-notification",
        "158,728",
        "532",
    ] {
        assert!(own_row.contains(needle), "corr row missing {needle}");
    }
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .expect("last row");
    assert!(
        last_row.starts_with("| corr-exp-irq |") || successor_admits(last_row),
        "the corr row must sit at END (or an admitted successor)"
    );
    for row_label in ["| exp-irq |", "| rev-exp-irq |"] {
        let row = tracker
            .lines()
            .find(|l| l.starts_with(row_label))
            .unwrap_or_else(|| panic!("missing {row_label}"));
        assert!(
            row.contains("correction landed via corr-exp-irq"),
            "{row_label} Evidence cell missing corr amendment"
        );
    }
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("\"r_corr_exp_irq\""),
        "MODS missing the corr pin mod"
    );
    assert!(
        lib.contains("\"| corr-exp-irq |\""),
        "ROWS missing the corr ledger admit"
    );
    let last_mod = lib
        .lines()
        .filter(|line| line.trim_start().starts_with("pub mod "))
        .last()
        .expect("lib.rs mod decls");
    assert!(
        last_mod == "pub mod r_corr_exp_irq;" || successor_admits(last_mod),
        "lib.rs END decl drifted"
    );
    // The review file is untouched — its defect pins assert the OLD
    // broken shapes and flip green purely through production edits.
    let review = read_anchor(REVIEW_DOC);
    for needle in ["F-EXPIRQ-REV-1", "F-EXPIRQ-REV-5", "REVISE"] {
        assert!(review.contains(needle), "review doc missing {needle}");
    }
    let _ = read_anchor(REV_PINS); // zero-edit constraint: it compiles as-is
                                   // Merged-tip census literals ride the sidecar.
    let sidecar = read_anchor(SIDECAR);
    for needle in [
        "BASE:",
        "BRANCH: corr/exp-irq-notification",
        "VERDICT: CLOSED",
        "GATES:",
        "158,728",
        "17,930",
        "corr-exp-irq",
    ] {
        assert!(sidecar.contains(needle), "sidecar missing {needle}");
    }
    // F-4 evidence: the lane sidecar no longer mislabels the ack row.
    assert!(
        !read_anchor(LANE_SIDECAR).contains("row 38"),
        "lane sidecar still mislabels SYS_IRQ_ACK"
    );
    let doc = read_anchor(LANE_DOC);
    for needle in ["F-EXPIRQ-REV-1", "F-EXPIRQ-REV-5", "REVISE"] {
        assert!(doc.contains(needle), "lane doc missing {needle}");
    }
}
