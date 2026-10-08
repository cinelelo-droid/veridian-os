//! Lane `rev/class-2-r2` (r_class2_r2_rev1): adversarial review of the
//! class2-r2-corr corrective (`4e557065`, merged at `24e1a38b`) —
//! `docs/reviews/REVIEW-CLASS2-R2.md`, verdict REVISE 0c/1M/0m/3n.
//!
//! Verified sound: the R-1 in-closure verdict+write (guard live at the
//! `write_volatile`), the R-2 happy path (bounded queue, leaf drain,
//! both release paths consume, no pre-drain re-mint), R-3's erratum,
//! R-4's refuse-at-`u64::MAX`, the §13 amendment honesty, and the
//! merge's ledger/recount preservation.
//!
//! Filed: R-CLASS2-R2-1-1 (M) — the sweep parks `bound.msi`
//! unconditionally even when its `same_entry` evict matched nothing
//! (a cross-CPU unbind/reap already released the route in the
//! clone→evict window); the drain's `release_msi_route` then frees the
//! re-minted band slot, clears the live IRTE, and frees the live
//! vector — stale-route double-release under SMP teardown race.
//! R-CLASS2-R2-1-2/3/4 (n): silent `let _ = push`, the new
//! ISR↔syscall `spin::Mutex` edge (same class as BOUND_INTERRUPTS),
//! and the pin gap — nothing asserts park-on-evict.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const INTEL_IR: &str = "kernel/src/iommu/intel_ir.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const REVIEW_MD: &str = "docs/reviews/REVIEW-CLASS2-R2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class2-r2-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg to
    // `drain_pending_irq_deliveries` in abi.rs — same text, new home.
    fn sweep_body() -> String {
        let s = read_anchor(ABI_RS);
        let body = &s[s.find("fn drain_pending_irq_deliveries(").unwrap()..];
        body[..body.find("\n}\n").unwrap_or(body.len())].to_string()
    }

    /// R-CLASS2-R2-1-1 (filed — the major): CLOSED by class2-r3 —
    /// Re-aim (class2-r3-corr): this pin now binds the FIXED shape —
    /// `evicted` is recorded under the registry hold and gates the
    /// park + mask + reclaim print; the drain-side release re-checks
    /// the band slot's owner tag under SMOKE_MANAGER and returns a
    /// verdict that also gates the vector free.
    #[test]
    fn r1_park_unconditioned_on_evict() {
        let body = sweep_body();
        assert!(body.contains("if same_entry {\n                        *slot = None;"));
        assert!(body.contains("orphan_msi_route(route)"));
        // Re-aim (class2-r3-corr): the flag now exists and gates the
        // whole reclaim block — the park runs only on a real evict.
        assert!(
            body.contains("let mut evicted = false") && body.contains("if evicted {"),
            "evicted flag missing — the park regressed to unconditional"
        );
        let gate = body.find("if evicted {").unwrap();
        let park = body.find("orphan_msi_route(route)").unwrap();
        assert!(gate < park, "park escaped the evicted gate");
        // The drain's release now re-checks the owner tag under
        // SMOKE_MANAGER and returns the verdict.
        let io = read_anchor(IOMMU);
        let rel = &io[io.find("pub fn release_msi_route(&mut self").unwrap()..];
        let rel = &rel[..rel.find("\n    }\n").unwrap_or(rel.len())];
        assert!(
            rel.contains("irte_band.owner") && rel.contains("-> bool"),
            "drain release lost its owner check / verdict"
        );
        let vtd = read_anchor(INTEL_VTD);
        let unprog = &vtd[vtd.find("pub(crate) fn unprogram_msi_irte(").unwrap()..];
        let unprog = &unprog[..unprog.find("\n}\n").unwrap_or(unprog.len())];
        assert_eq!(unprog.matches("write_volatile").count(), 2);
    }

    /// R-CLASS2-R2-1-2 (filed — nit): CLOSED by class2-r3 —
    /// Re-aim (class2-r3-corr): the bound is now structural — the queue
    /// capacity derives from `BOUND_INTERRUPTS_MAX` with a const
    /// assert — and the push arm is counted + reported, never `let _`.
    #[test]
    fn r2_push_drop_silent() {
        let ab = read_anchor(ABI_RS);
        assert!(
            !ab.contains("let _ = ORPHANED_MSI_ROUTES.lock().push(route);"),
            "silent `let _ = push` returned"
        );
        assert!(ab.contains("ORPHANED_MSI_ROUTES.lock().push(route).is_err()"));
        assert!(ab.contains("ORPHANED_MSI_ROUTES_DROPPED"));
        assert!(ab.contains("Mutex<heapless::Vec<MsiRoute, ORPHANED_MSI_ROUTES_MAX>>"));
        assert!(ab.contains("Mutex<[Option<BoundInterrupt>; BOUND_INTERRUPTS_MAX]>"));
        assert!(
            ab.contains("const _: () = assert!(ORPHANED_MSI_ROUTES_MAX >= BOUND_INTERRUPTS_MAX)")
        );
    }

    /// R-CLASS2-R2-1-3 (filed — nit): CLOSED by class2-r3 —
    /// Re-aim (class2-r3-corr): the syscall side now takes the queue
    /// inside `without_interrupts` (the `IOAPIC_LOCK` precedent), so a
    /// same-CPU hold can never be preempted by the ISR that wants it —
    /// the same-CPU deadlock edge is gone; only bounded cross-CPU
    /// spins remain.
    #[test]
    fn r3_queue_lock_isr_edge() {
        let ab = read_anchor(ABI_RS);
        assert!(ab.contains("use spin::Mutex;"));
        let drain = &ab[ab.find("pub fn drain_orphaned_msi_routes(").unwrap()..];
        let drain = &drain[..drain.find("\n}\n").unwrap_or(drain.len())];
        assert!(
            drain.contains("without_interrupts"),
            "syscall-side queue take lost its interrupt masking"
        );
        // Leaf shape holds: the swap is under the guard, then
        // SMOKE_MANAGER/MSI_VECTORS are taken after it drops.
        let swap = drain.find("mem::swap").unwrap();
        let release = drain.find("release_msi_route").unwrap();
        assert!(swap < release, "release moved under the orphan guard");
    }

    /// Verified sound — R-1 closure: verdict + write inside the
    /// `SMOKE_MANAGER` try-lock hold; exactly one IRTE write; the tag
    /// check precedes it; leaf (no nested lock in the closure).
    #[test]
    fn r1_closure_sound() {
        let io = read_anchor(IOMMU);
        let body = &io[io.find("pub fn quiesce_msi_route(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        let try_lock = body.find("try_lock()").unwrap();
        let write = body.find("core::ptr::write_volatile(").unwrap();
        let close = body.find(".unwrap_or(false)").unwrap();
        assert!(try_lock < write && write < close);
        assert_eq!(body.matches("core::ptr::write_volatile(").count(), 1);
        let map = body.find(".map(|manager|").unwrap();
        let closure = &body[map..close];
        assert!(
            !closure.contains(".lock("),
            "closure takes a lock — leaf broken"
        );
        assert!(closure.contains("is_allocated(route.irte_index)"));
        assert!(closure.contains("owner(route.irte_index)"));
        assert!(closure.contains("== Some(route.irte_owner_tag)"));
    }

    /// Verified sound — R-2 happy path: the queue's bound equals the
    /// registry's; both release paths drain; parked slots stay
    /// allocated so no pre-drain re-mint can alias them.
    #[test]
    fn r2_happy_path_sound() {
        let ab = read_anchor(ABI_RS);
        for path in [
            "pub fn unbind_irq_lines_for_claim(",
            "pub fn reap_dead_bound_interrupts(",
        ] {
            let body = &ab[ab.find(path).unwrap()..];
            let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
            assert!(
                body.contains("drain_orphaned_msi_routes()"),
                "{path} lost its drain"
            );
        }
        let drain = &ab[ab.find("pub fn drain_orphaned_msi_routes(").unwrap()..];
        let drain = &drain[..drain.find("\n}\n").unwrap_or(drain.len())];
        assert!(drain.contains("release_msi_route(&route)"));
        assert!(drain.contains("MSI_VECTORS.lock().free(route.vector)"));
        // Park precedes quiesce — a failed try-lock is never final.
        let body = sweep_body();
        assert!(
            body.find("orphan_msi_route(route)").unwrap()
                < body.find("quiesce_msi_route(&route)").unwrap()
        );
    }

    /// Verified sound — R-4: refuse before mutate at the ceiling.
    #[test]
    fn r4_refuse_at_ceiling_sound() {
        let ir = read_anchor(INTEL_IR);
        let alloc = &ir[ir.find("pub fn alloc_stamped(").unwrap()..];
        let alloc = &alloc[..alloc.find("\n    }\n").unwrap_or(alloc.len())];
        let refuse = alloc.find("if self.stamp_seq == u64::MAX {").unwrap();
        let bit = alloc
            .find("let bit = 63 - self.free_map.leading_zeros();")
            .unwrap();
        assert!(refuse < bit);
    }

    /// Verified sound — the merge preserved the ledger (all tip rows
    /// in order + the four class-2 rows) and the class-2 chain's decls
    /// sit once each at lib.rs END.
    #[test]
    fn merge_preservation() {
        let t = read_anchor(TRACK_U);
        for row in [
            "| audit-class-2 |",
            "| a-class2-corr |",
            "| class2-corr-rev-1 |",
            "| class2-r2-corr |",
        ] {
            assert_eq!(t.matches(row).count(), 1, "ledger row missing/dup: {row}");
        }
        let lib = read_anchor(LIB_RS);
        for m in [
            "pub mod r_class_audit2;",
            "pub mod r_class2_corr;",
            "pub mod r_class2_corr_rev1;",
            "pub mod r_class2_r2_corr;",
        ] {
            assert_eq!(lib.matches(m).count(), 1, "mod decl missing/dup: {m}");
        }
    }

    /// Deliverables: this report (verdict + tally + finding ids), the
    /// ledger row at END (or admitted), the sidecar tails, this mod
    /// last in lib.rs (or admitted).
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REVIEW_MD);
        for n in [
            "REVIEW-CLASS2-R2",
            "REVISE",
            "0c/1M/0m/3n",
            "R-CLASS2-R2-1-1",
            "R-CLASS2-R2-1-4",
            "rev/class-2-r2",
            "class2-r2-rev-1",
        ] {
            assert!(r.contains(n), "review report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class2-r2-rev-1 |") || crate::successor_admits(last.trim()),
            "class2-r2-rev-1 row not last"
        );
        assert_eq!(t.matches("| class2-r2-rev-1 |").count(), 1);
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class2_r2_rev1;" || crate::successor_admits(last_mod),
            "r_class2_r2_rev1 mod not last"
        );
    }
}
