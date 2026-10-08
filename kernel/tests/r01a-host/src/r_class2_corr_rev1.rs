//! Lane `rev/class-2-corr` (r_class2_corr_rev1): the adversarial
//! REVIEW of corrective `a-class2-corr` (`docs/a-class2-corr.md`,
//! commit 01e18398) against `docs/audit-class-2.md`. Pins bind the
//! finding truth (defect shapes pinned present so a fix flips them)
//! plus the verified-sound closures and deliverable anchors.
//! Verdict: REVISE 0c/0M/2m/2n — `docs/reviews/REVIEW-CLASS2-CORR.md`.
//!
//! Re-aim (class2-r2-corr): R-1..R-4 are FIXED — the four
//! defect-truth pins now bind the CLOSED shapes (in-lock IRTE write,
//! bounded deferred-release queue consumed by both release paths,
//! erratum line, refuse-at-`u64::MAX`); a regression flips them back.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CLASS2-CORR.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class2-corr-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL_RT: &str = "userland_rt/src/toolcall.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const INTEL_IR: &str = "kernel/src/iommu/intel_ir.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    /// R-CLASS2-CORR-1-1 — FIXED at class2-r2: the verdict AND the
    /// present-bit `write_volatile` run inside the `SMOKE_MANAGER`
    /// try-lock closure — the guard is live at the write, so no
    /// teardown+rebind can land between check and write. Re-aim
    /// (class2-r2-corr): pin now binds the CLOSED shape — exactly one
    /// `write_volatile` in the quiesce body and it sits inside the
    /// `try_lock().map(|manager| ...)` closure (before `.unwrap_or`).
    /// A regression (write outside the guard again) flips this pin.
    #[test]
    fn r1_quiesce_write_after_guard_drop() {
        let io = read_anchor(IOMMU);
        let body = &io[io.find("pub fn quiesce_msi_route(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        assert_eq!(
            body.matches("core::ptr::write_volatile(").count(),
            1,
            "exactly one IRTE write in quiesce"
        );
        let try_lock = body.find("try_lock()").unwrap();
        let write = body.find("core::ptr::write_volatile(").unwrap();
        let unwrap_or = body.find(".unwrap_or(false)").unwrap();
        assert!(
            try_lock < write && write < unwrap_or,
            "the IRTE write must run inside the guarded closure"
        );
        // The verdict stays the owner-generation check — in the hold.
        assert!(body.contains("unit.irte_band.is_allocated(route.irte_index)"));
        assert!(body.contains("unit.irte_band.owner(route.irte_index)"));
        assert!(body.contains("== Some(route.irte_owner_tag)"));
        // The tuple-escape shape is gone.
        assert!(
            !body.contains("still_owned"),
            "guard-drop→write window returned"
        );
    }

    /// R-CLASS2-CORR-1-2 — FIXED at class2-r2: the ISR sweep parks
    /// each evicted route on `ORPHANED_MSI_ROUTES` (bounded at the
    /// registry's 16) and both release paths drain it — band slot +
    /// authored IRTE + vector return to circulation. Re-aim
    /// (class2-r2-corr): pin binds the deferred-release shape.
    #[test]
    fn r2_dead_notif_evict_leaks_route() {
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg
        // to `drain_pending_irq_deliveries` in abi.rs.
        let s = read_anchor(ABI_RS);
        let body = &s[s.find("fn drain_pending_irq_deliveries(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        assert!(body.contains("*slot = None;"));
        assert!(body.contains("drop(registry);"));
        assert!(body.contains("quiesce_msi_route(&route)"));
        // The sweep parks the route for deferred release.
        assert!(
            body.contains("orphan_msi_route(route)"),
            "dead-notif sweep no longer parks the evicted route"
        );
        // The bounded queue exists at the registry's capacity —
        // Re-aim (class2-r3-corr): both capacities are the same const.
        let ab = read_anchor(ABI_RS);
        assert!(ab.contains("pub static ORPHANED_MSI_ROUTES: Mutex<heapless::Vec<MsiRoute, ORPHANED_MSI_ROUTES_MAX>>"));
        assert!(ab.contains("Mutex<[Option<BoundInterrupt>; BOUND_INTERRUPTS_MAX]>"));
        assert!(ab.contains("pub(crate) fn orphan_msi_route(route: MsiRoute)"));
        assert!(ab.contains("pub fn drain_orphaned_msi_routes()"));
        // The drain releases band slot + vector.
        let drain = &ab[ab.find("pub fn drain_orphaned_msi_routes(").unwrap()..];
        let drain = &drain[..drain.find("\n}\n").unwrap_or(drain.len())];
        assert!(drain.contains("release_msi_route(&route)"));
        assert!(drain.contains("MSI_VECTORS.lock().free(route.vector)"));
        // BOTH release paths consume the queue.
        let unbind = &ab[ab.find("pub fn unbind_irq_lines_for_claim(").unwrap()..];
        let unbind = &unbind[..unbind.find("\n}\n").unwrap_or(unbind.len())];
        assert!(unbind.contains("drain_orphaned_msi_routes()"));
        assert!(unbind.contains("release_msi_route(&route)"));
        let reap = &ab[ab.find("pub fn reap_dead_bound_interrupts(").unwrap()..];
        let reap = &reap[..reap.find("\n}\n").unwrap_or(reap.len())];
        assert!(reap.contains("drain_orphaned_msi_routes()"));
        assert!(reap.contains("release_msi_route(&route)"));
    }

    /// R-CLASS2-CORR-1-3 — FIXED at class2-r2: the report carries an
    /// erratum line reconciling the `×7` header against the landed
    /// `corr class-2: ×1` commit title. Re-aim (class2-r2-corr): pin
    /// binds the correction's presence.
    #[test]
    fn r3_report_commit_tally_mismatch() {
        let r = read_anchor("docs/a-class2-corr.md");
        assert!(r.contains("Erratum (class2-r2, R-CLASS2-CORR-1-3)"));
        assert!(r.contains("corr class-2: ×1` (one commit"));
    }

    /// R-CLASS2-CORR-1-4 — FIXED at class2-r2: `alloc_stamped`
    /// refuses at the `u64::MAX` ceiling (honest exhaustion instead
    /// of a saturating alias) and the field doc says saturates, not
    /// wraps. Re-aim (class2-r2-corr): pin binds the refuse shape.
    #[test]
    fn r4_stamp_seq_saturates_not_wraps() {
        let ir = read_anchor(INTEL_IR);
        let alloc = &ir[ir.find("pub fn alloc_stamped(").unwrap()..];
        let alloc = &alloc[..alloc.find("\n    }\n").unwrap_or(alloc.len())];
        assert!(alloc.contains("self.stamp_seq == u64::MAX"));
        assert!(alloc.contains("self.stamp_seq.saturating_add(1)"));
        assert!(ir.contains("SATURATES"));
    }

    /// Verified sound — the band stamps/clears the tag under
    /// SMOKE_MANAGER only: `alloc` delegates to `alloc_stamped` (no
    /// unstamped mint path), `free` clears the owner word, mint sites
    /// are the two wrappers, and the only cross-lock edge is the
    /// documented `BOUND_INTERRUPTS → SMOKE_MANAGER` in reap.
    #[test]
    fn f22_machinery_sound() {
        let ir = read_anchor(INTEL_IR);
        assert!(ir.contains("pub fn alloc_stamped(&mut self) -> Option<(u32, u64)>"));
        assert!(ir.contains("self.alloc_stamped().map(|(index, _)| index)"));
        assert!(ir.contains("self.owner[bit as usize] = stamp;"));
        assert!(ir.contains("self.owner[(index - self.base) as usize] = 0;"));
        assert!(ir.contains("pub fn owner(&self, index: u32) -> Option<u64>"));
        let io = read_anchor(IOMMU);
        assert!(io.contains(".alloc_stamped()"));
        // Re-aim (class2-r3-corr): the wrapper returns the verdict.
        assert!(io.contains("SMOKE_MANAGER.lock().release_msi_route(route)"));
        assert!(io.contains("irte_owner_tag: stamp") || io.contains("irte_owner_tag,"));
    }

    /// Verified sound — `MsiRoute` is kernel-internal (record-class
    /// drift ⇒ §13, not §8): the field is present on the struct, the
    /// struct carries no `repr(C)`, and §13 recorded the amendment.
    #[test]
    fn f22_abi_amendment_correctly_classed() {
        let ab = read_anchor(ABI_RS);
        assert!(ab.contains("pub irte_owner_tag: u64"));
        let at = ab.find("pub struct MsiRoute").unwrap();
        assert!(
            !ab[at.saturating_sub(200)..at].contains("repr(C)"),
            "MsiRoute gained repr(C) — it is on a wire surface"
        );
        let f = read_anchor(FREEZE_MD);
        assert!(f.contains("| a-class2-corr (F-CLASS-2-2/2-4) | corr/class-2 |"));
        assert!(f.contains("irte_owner_tag"));
        let m = read_anchor(MANIFEST);
        assert!(m.contains("irte_owner_tag: u64"));
        assert!(m.contains("body SYS_SEND sha256:2e903b5c5e3977fd" /* Re-aim (merge-corr-ipc-fase3): manifest rows hold no markers — byte-exact freeze compare */ /* Re-aim (ipc-fase2): body sha regenerated by the IPC-FASE2 arm-comment relocation + NB dispatch rows */));
        assert!(m.contains("body SYS_CALL sha256:5a2762cf98eb04bf" /* Re-aim (merge-w13-guest-oom union): body sha regenerated by the w13-guest-oom rustfmt reflow + OutOfMemory leg (w13-guest-oom-2 record) */ /* Re-aim (merge-corr-ipc-fase3): body sha regenerated by the ipc-fase3 envelope consolidation */));
    }

    /// Verified sound — F-CLASS-2-1 closure: 48 unwind edges, all four
    /// phdr consumers gated, four band-edge checks, three tcb_bound
    /// unwinds.
    #[test]
    fn f21_closure_verified() {
        let l = read_anchor(LOADER);
        assert_eq!(
            l.matches("phdr_table_in_bounds(ehdr, elf_data.len())")
                .count(),
            5
        ); // Re-aim (class3-corr): F-C3C-1 shared the helper to the virtio twin — five consumers, one gate.
        let spawn = &l[l.find("pub fn spawn_agent(").unwrap()..];
        let spawn = &spawn[..spawn.find("\n}\n").unwrap_or(spawn.len())];
        assert_eq!(
            spawn
                .matches("agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor,")
                .count(),
            49 /* Re-aim (merge-w13-guest-oom union): 48 -> 49 unwind edges at fused tip */
        );
        assert_eq!(
            spawn
                .matches("current_frame_slot >= frame_band_limit")
                .count(),
            4
        );
        assert_eq!(
            spawn
                .matches(
                    "agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, true)"
                )
                .count(),
            3
        );
    }

    /// Verified sound — F-CLASS-2-3..7 closures, re-derived.
    #[test]
    fn f23_27_closures_verified() {
        let c = read_anchor(CAPSPACE);
        assert!(c.contains("let Some(region_end) = region.start.checked_add(region.size) else {"));
        assert!(!c.contains("window_end <= region.start + region.size"));
        let s = read_anchor(SYSCALL);
        assert_eq!(s.matches(": extra_words must be <= 7").count(), 0);
        assert_eq!(
            s.matches("crate::ipc::message::MAX_MSG_WORDS - 1\n")
                .count(),
            4 /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
        );
        let sh = read_anchor(SHELL);
        assert!(sh.contains("const _: () = assert!(SHELL_VARS_MAX == 16)"));
        assert_eq!(sh.matches(": variable table full (16 vars)").count(), 2);
        let e = read_anchor(ECAM);
        assert!(e.contains("hops >= capchain::MAX_STANDARD_CAP_HOPS"));
        assert!(!e.contains("hops >= 32"));
        assert!(read_anchor(LOADER).contains("same shape as the `spawn_agent` PT_LOAD loop"));
        assert!(read_anchor(SCHED).contains("`mark_dying_commit_pending_exit` flipped the"));
        assert!(c.contains("same liveness gates `cap_names_live_object` applies in the"));
        let t = read_anchor(TOOLCALL_RT);
        assert!(t.contains("const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as usize)"));
    }

    /// Deliverables: this report (verdict + tally + finding ids), the
    /// ledger row at END (or admitted), the sidecar tails, this mod
    /// last in lib.rs (or admitted).
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REVIEW_MD);
        for n in [
            "REVIEW-CLASS2-CORR",
            "REVISE",
            "0c/0M/2m/2n",
            "R-CLASS2-CORR-1-1",
            "R-CLASS2-CORR-1-4",
            "rev/class-2-corr",
            "class2-corr-rev-1",
        ] {
            assert!(r.contains(n), "review report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class2-corr-rev-1 |") || crate::successor_admits(last.trim()),
            "class2-corr-rev-1 row not last"
        );
        assert_eq!(t.matches("| class2-corr-rev-1 |").count(), 1);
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
            last_mod == "pub mod r_class2_corr_rev1;" || crate::successor_admits(last_mod),
            "r_class2_corr_rev1 mod not last"
        );
    }
}
