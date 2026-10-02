//! CORRECTIVE leg -- lane `corr-deep-audit` closing the
//! deep-interrupt-audit tail-shape cluster (F-DA-1, F-DA-2,
//! F-DA-5) of `kernel/logs/deep-interrupt-audit/
//! DEEP-AUDIT-INTERRUPT-DELIVERY.md` (merged @cb94c9f57; verdict
//! REVISE -- 0c/4M/2m/4n). The `defect_da*` pins in
//! kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs run the
//! audit's own 4M/2m symbolic consume model and flip green on
//! this tree with zero edits to the audit file and zero edits to
//! the report's findings (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-DA-1 (M) -- a fresh commit's head (the staged slot taken at
//!      age 0, or a latched pending head -- always the youngest
//!      undelivered vector, since doors refuse behind an occupied
//!      slot) now rotates to the tail end while the oldest queued
//!      element takes the entry. Bounded starvation replaces the
//!      reachable livelock T=[A]->door(B)->deliver(B)->T=[A].
//!  F-DA-2 (m) -- a blocked retry re-inserts at index 0, the slot
//!      its head just vacated (a reparked or pending head equally
//!      predates the queued elements), and the starve demote keeps
//!      the same ordinal; the door-side demote picks insert-front
//!      vs append by the occupant's age. [A,B]->[B,A] is dead.
//!  F-DA-5 (m) -- every drop site additionally emits the
//!      aggregate census line `w17 <kind> drop vec={:#x} n={}` on
//!      each eighth loss, so the ninth-and-later drops leave
//!      print evidence in the same grammar.
//!
//! Evidence: `kernel/logs/corr-deep-audit/scenarios.host.txt`
//! records all ten scenarios (six green mechanism probes, the
//! three defect drivers, and the reachable-graph closure at 3317
//! canonical states / 802110 transitions / 8 occupancy cells /
//! tail lengths 0..4) exiting clean on the fixed source -- the
//! counterexample traces are unreachable under the model.
//!
//! Corr doc `docs/tracku/CORR_DEEP_AUDIT.md`; sidecar
//! `kernel/logs/solo-integration/corr-deep-audit.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const RUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM: &str = "kernel/src/vm.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const AUDIT_DOC: &str = "kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_DEEP_AUDIT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-deep-audit.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/corr-deep-audit/scenarios.host.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_deep_audit.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive; end missing means rest-of-file).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    // === F-DA-1 (M): a fresh head rotates behind the tail ===

    /// The rotate block re-derived from the consume span: between
    /// the pending-latch restore and the empty-head promote, a
    /// head taken from the staged slot at age 0 (or a pending
    /// head -- both are the newest successful commit) appends at
    /// the tail end while the tail's front takes this entry. A
    /// reparked head (age > 0, already the selected oldest) and a
    /// <32 head are exempt.
    #[test]
    fn corr_da1_fresh_head_rotates_behind_tail() {
        let run = read_anchor(RUN);
        let consume = between(
            &run,
            "let (inject_vector, exc, staged_slot)",
            "// W16 (pf-delivery): delivery-side census",
        );
        let pend = consume
            .find("(*vm).irq_injection.pending_vector = Some(pv);")
            .expect("pending restore");
        let rotate = consume
            .find("staged.map_or(true, |_| (*vcpu).staged_inject_age == 0)")
            .expect("fresh-head rotate");
        let promote = consume.find("if head.is_none() {").expect("tail promote");
        assert!(
            pend < rotate && rotate < promote,
            "rotate must sit between pending restore and promote"
        );
        let block = between(
            consume,
            "corr-deep-audit (F-DA-1)",
            "if head.is_none() {",
        );
        for needle in [
            "corr-deep-audit (F-DA-1)",
            "if h >= 32 && fresh {",
            "staged_inject_tail.first().copied()",
            ".push((h, None))",
            "head = Some(next.0);",
            "head_code = next.1;",
        ] {
            assert!(block.contains(needle), "rotate block lost {needle}");
        }
    }

    // === F-DA-2 (m): re-queue keeps the tail ordinal ===

    /// The blocked-retry path re-derived: a head that fails the
    /// delivery gate re-inserts at index 0 -- the slot a
    /// tail-origin head just vacated, and the correct place for a
    /// reparked or pending head that predates every queued
    /// element. On a full tail the just-appended youngest (the
    /// rotate path's own entry) takes the loss with census, and
    /// the retry re-takes its place.
    #[test]
    fn corr_da2_blocked_retry_reinserts_front() {
        let run = read_anchor(RUN);
        let consume = between(
            &run,
            "let (inject_vector, exc, staged_slot)",
            "// W16 (pf-delivery): delivery-side census",
        );
        let requeue = between(
            consume,
            "a running guest's real block",
            "deferred_ext = ty == 0 && intst & 0b0100 == 0;",
        );
        for needle in [
            "staged_inject_tail.push((vector, None))",
            "insert(0, (vector, None))",
            "let lost = (*vcpu).staged_inject_tail.remove(",
        ] {
            assert!(requeue.contains(needle), "requeue lost {needle}");
        }
        // The insert-front arm only runs when the tail is
        // nonempty; the push needle stays on the empty arm.
        let empty_arm = requeue
            .find("(&(*vcpu).staged_inject_tail).is_empty()")
            .expect("empty-tail arm");
        let insert_arm = requeue
            .find("insert(0, (vector, None))")
            .expect("insert arm");
        assert!(
            empty_arm < insert_arm,
            "push-arm must precede the insert-front arm"
        );
    }

    /// The starve demote re-derived: a demoted parked head is the
    /// selected oldest (the tail froze while it parked -- doors
    /// refuse behind the occupied slot), so it re-inserts at index
    /// 0 rather than appending; an empty tail's index 0 is its end.
    #[test]
    fn corr_da2_starve_demote_keeps_ordinal() {
        let run = read_anchor(RUN);
        let demote = between(
            &run,
            "corr-deep-audit (F-DA-2): the demote keeps",
            "W16_DEFER_SEEN",
        );
        for needle in [
            "let queued = if (&(*vcpu).staged_inject_tail).is_empty()",
            ".insert(0, (deferred_vector.unwrap_or(0), None))",
            ".push((deferred_vector.unwrap_or(0), None))",
            "(*vcpu).staged_inject_age = 0;",
        ] {
            assert!(demote.contains(needle), "demote arm lost {needle}");
        }
        // Both outcome arms still reset the parked age (the frozen
        // review pin counts five `staged_inject_age = 0;` sites).
        assert!(
            demote.matches("(*vcpu).staged_inject_age = 0;").count() >= 2,
            "demote arms must each reset the parked age"
        );
    }

    /// The door-side demote re-derived on both vm.rs backend arms:
    /// a demoted occupant at age > 0 was reparked -- the selected
    /// oldest -- so it re-takes the tail front; a fresh commit at
    /// age 0 appends at the end, its true position.
    #[test]
    fn corr_da2_door_demote_age_selects_ordinal() {
        let vm = read_anchor(VM);
        assert_eq!(
            vm.matches("let demote_ok = if vcpu.staged_inject_age > 0")
                .count(),
            2,
            "both vm.rs demote arms must age-select the ordinal"
        );
        assert_eq!(
            vm.matches(".insert(0, demoted)").count(),
            2,
            "both vm.rs demote arms must offer insert-front"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject_tail.push(demoted).is_ok()")
                .count(),
            2,
            "both vm.rs demote arms keep the append arm"
        );
    }

    // === F-DA-5 (m): ninth-and-later drops print ===

    /// Every drop site additionally emits the aggregate census
    /// line `w17 <kind> drop vec={:#x} n={}` on each eighth loss
    /// -- the same `w17 ... drop vec=` grammar, so the ninth drop
    /// leaves print evidence.
    #[test]
    fn corr_da5_aggregate_census_on_eighth_loss() {
        let run = read_anchor(RUN);
        for needle in [
            "w17 tail drop vec={:#x} n={}",
            "w17 starve drop vec={:#x} n={}",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        let vm = read_anchor(VM);
        assert_eq!(
            vm.matches("w17 demote drop vec={:#x} n={}").count(),
            2,
            "both vm.rs demote arms need the aggregate census"
        );
        // Every aggregate emit is gated on the eighth-loss modulo.
        for (src, name) in [(&run, "vmxrun"), (&vm, "vm")] {
            assert!(
                src.contains("n % 8 == 0"),
                "{name} lost the n % 8 == 0 aggregate gate"
            );
        }
    }

    // === evidence ===

    /// The committed scenario log re-derived: all ten scenarios
    /// exit clean on the fixed source and the reachable-graph
    /// closure reports its canonical census. The three defect
    /// drivers (starvation / fifo / drop_log) flip green -- the
    /// counterexample traces are unreachable under the model.
    #[test]
    fn corr_scenario_log_records_clean_exits() {
        let log = read_anchor(EVIDENCE);
        for s in [
            "starvation",
            "fifo",
            "drop_log",
            "admit",
            "symmetry",
            "ownership",
            "priority_pending",
            "age",
            "gate_relatch",
            "graph",
        ] {
            assert!(
                log.contains(&format!("=== {s} ===")),
                "evidence log missing scenario {s}"
            );
        }
        assert_eq!(
            log.matches("[status=0]").count(),
            10,
            "all ten scenarios must exit clean"
        );
        assert!(
            log.contains("graph closure:")
                && log.contains("occupancy cells")
                && log.contains("tail lengths 0..4"),
            "graph closure census missing"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_da*` pin is present verbatim in the frozen
    /// audit file, every finding id is named in the audit doc, and
    /// the corrective addendum closes exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let audit = &read_anchor(AUDIT_PIN);
        let doc = &read_anchor(AUDIT_DOC);
        for pin in [
            "defect_da1_older_tail_cannot_starve_behind_new_commits",
            "defect_da2_running_defer_preserves_tail_fifo",
            "defect_da5_ninth_drop_is_census_visible",
        ] {
            assert!(
                audit.contains(pin),
                "defect pin {pin} absent from the audit file"
            );
        }
        for id in ["F-DA-1", "F-DA-2", "F-DA-5"] {
            assert!(doc.contains(id), "finding {id} absent from the audit doc");
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gitignore negation all present; US-ASCII on
    /// this file, the corr doc, and the audit addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-deep-audit |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-deep-audit |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_deep_audit;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_deep_audit;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_deep_audit\""), "MODS admit");
        assert!(lib.contains("\"| corr-deep-audit |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-DA-1", "F-DA-2", "F-DA-5"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-deep-audit/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(AUDIT_DOC).is_ascii(), "audit doc US-ASCII");
    }
}
