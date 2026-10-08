//! Lane `corr/class-2` (r_class2_corr): the corrective for
//! audit-class-2's seven findings — `docs/a-class2-corr.md`. Every fix
//! is pinned on its closed shape: the offending code pinned absent, the
//! hardened shape pinned present, plus the report/ledger/sidecar
//! deliverable anchors.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REPORT_MD: &str = "docs/a-class2-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-class2-corr.cmd.txt";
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

    /// F-CLASS-2-1 — spawn_agent carries the sibling-hardened staging
    /// loop: checked table extent, checked per-entry offsets, the
    /// PT_LOAD validator, the band consumption edge, and `agent_unwind`
    /// on every Err/early-return edge.
    #[test]
    fn f21_spawn_agent_staging_hardened() {
        let l = read_anchor(LOADER);
        assert!(l.contains("fn phdr_table_in_bounds(ehdr: &Elf64_Ehdr, elf_len: usize) -> bool"));
        assert!(l.contains("fn agent_unwind("));
        // The shared table verdict gates all four phdr consumers
        // (spawn_agent, agent_staged_pages, elf_load_pages,
        // spawn_driver_domain).
        assert_eq!(
            l.matches("phdr_table_in_bounds(ehdr, elf_data.len())")
                .count(),
            5, // Re-aim (class3-corr): F-C3C-1 shared the helper to the virtio twin — five consumers, one gate.
            "phdr_table_in_bounds coverage drifted"
        );
        // Every spawn_agent failure edge unwinds — count the call sites.
        let spawn = &l[l.find("pub fn spawn_agent(").unwrap()..];
        let spawn = &spawn[..spawn.find("\n}\n").unwrap_or(spawn.len())];
        let n = spawn
            .matches("agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor,")
            .count();
        assert_eq!(
            n, 49, /* Re-aim (merge-w13-guest-oom union): 48 -> 49 unwind edges at fused tip */
            "spawn_agent failure edges must all unwind"
        );
        // Band edge present in every page-staging loop.
        let band = spawn
            .matches("current_frame_slot >= frame_band_limit")
            .count();
        assert_eq!(band, 4, "band consumption edge missing on {band} loops");
        // Post-bind failures delete the bound TCB (the `tcb_bound` arm).
        assert_eq!(
            spawn
                .matches(
                    "agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, true)"
                )
                .count(),
            3,
            "configure/priority/start failures must delete the bound TCB"
        );
    }

    /// F-CLASS-2-2 — quiesce gates the present-bit write on the band
    /// slot's mint-time owner generation, inside the same SMOKE_MANAGER
    /// try-lock that serializes alloc/free. The vector can't serve as
    /// the token (teardown frees it inside the window) — the generation
    /// can't alias.
    #[test]
    fn f22_quiesce_owner_generation() {
        let io = read_anchor(IOMMU);
        for n in [
            "owner(route.irte_index)",
            "Some(route.irte_owner_tag)",
            // Re-aim (class2-r2-corr): R-1 — the verdict AND the write
            // run inside the same SMOKE_MANAGER closure; the bound is
            // now `route.irte_index >= entries` (no tuple escape).
            "route.irte_index >= entries",
            ".alloc_stamped()",
            "irte_owner_tag,",
        ] {
            assert!(
                io.contains(n),
                "F-CLASS-2-2 machinery missing `{n}` in iommu/mod.rs"
            );
        }
        // Re-aim (class2-r2-corr): R-1 — the write is inside the
        // guarded closure (the guard is live at the write).
        let q = &io[io.find("pub fn quiesce_msi_route(").unwrap()..];
        let q = &q[..q.find("\n}\n").unwrap_or(q.len())];
        let map_at = q.find(".map(|manager|").unwrap();
        let close_at = q.find(".unwrap_or(false)").unwrap();
        assert!(q[map_at..close_at].contains("core::ptr::write_volatile("));
        // Re-aim (class2-r3-corr): the sweep now gates drop→park→quiesce
        // on the `evicted` flag (R-CLASS2-R2-1-1) — the route arm moved
        // one block deeper.
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg
        // to `drain_pending_irq_deliveries` in abi.rs; queue item = `entry`.
        let s = read_anchor(ABI_RS);
        let drop_at = s.find("drop(registry);").expect("sweep drop moved");
        let gate_at = s[drop_at..]
            .find("if evicted {")
            .map(|i| drop_at + i)
            .expect("evicted gate moved");
        let route_at = s[gate_at..]
            .find("if let Some(route) = entry.msi {")
            .map(|i| gate_at + i)
            .expect("route arm moved");
        let q_at = s[route_at..]
            .find("quiesce_msi_route(&route)")
            .map(|i| route_at + i)
            .expect("quiesce moved");
        assert!(drop_at < gate_at && gate_at < route_at && route_at < q_at);
        // The band stamps and clears the tag.
        let ir = read_anchor(INTEL_IR);
        for n in [
            "owner: [u64; 64]",
            "stamp_seq: u64",
            "fn alloc_stamped(",
            "fn owner(&self, index: u32) -> Option<u64>",
        ] {
            assert!(ir.contains(n), "IrteBand missing `{n}`");
        }
        assert!(ir.contains("self.owner[(index - self.base) as usize] = 0;"));
        // The route carries the tag (frozen surface — §13-recorded).
        let ab = read_anchor(ABI_RS);
        assert!(ab.contains("pub irte_owner_tag: u64"));
    }

    /// F-CLASS-2-3 — `is_address_in_usable_ram` denies on a wrapped
    /// bootinfo region extent.
    #[test]
    fn f23_region_end_checked() {
        let c = read_anchor(CAPSPACE);
        assert!(c.contains("let Some(region_end) = region.start.checked_add(region.size) else {"));
        assert!(c.contains("window_end <= region_end"));
        assert!(!c.contains("window_end <= region.start + region.size"));
    }

    /// F-CLASS-2-4 — kernel refusal text derives `MAX_MSG_WORDS - 1`
    /// live; the shell's static refusal bytes keep their literal, pinned
    /// to `SHELL_VARS_MAX`.
    #[test]
    fn f24_refusal_counts_owned() {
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
    }

    /// F-CLASS-2-5 — the door's MSI-X walk rides the canonical
    /// standard-list bound.
    #[test]
    fn f25_msix_walk_uses_capchain_bound() {
        let e = read_anchor(ECAM);
        assert!(e.contains("hops >= capchain::MAX_STANDARD_CAP_HOPS"));
        assert!(!e.contains("hops >= 32"));
    }

    /// F-CLASS-2-6 — the three cites name functions, not line numbers.
    #[test]
    fn f26_name_based_cites() {
        assert!(read_anchor(LOADER).contains("same shape as the `spawn_agent` PT_LOAD loop"));
        assert!(!read_anchor(LOADER).contains("the :1115 agent loop"));
        assert!(read_anchor(SCHED).contains("`mark_dying_commit_pending_exit` flipped the"));
        assert!(!read_anchor(SCHED).contains("the :1271 mark flipped"));
        assert!(read_anchor(CAPSPACE)
            .contains("same liveness gates `cap_names_live_object` applies in the"));
        assert!(!read_anchor(CAPSPACE).contains("(:1701)"));
    }

    /// F-CLASS-2-7 — `stage_lines`' `as u16` narrowing is compile-time
    /// tied to `TOOL_WIN_MAX`.
    #[test]
    fn f27_tool_win_max_tie() {
        let t = read_anchor(TOOLCALL_RT);
        assert!(t.contains("const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as usize)"));
    }

    /// The frozen-surface drift (`MsiRoute.irte_owner_tag`, two dispatch
    /// arm bodies) is §13-recorded and the manifest is baked.
    #[test]
    fn abi_amendment_recorded() {
        let f = read_anchor(FREEZE_MD);
        assert!(f.contains("| a-class2-corr (F-CLASS-2-2/2-4) | corr/class-2 |"));
        assert!(f.contains("irte_owner_tag"));
        let m = read_anchor(MANIFEST);
        assert!(m.contains("irte_owner_tag: u64"));
    }

    /// Deliverables: report sections, ledger row last, sidecar tails,
    /// this mod last in lib.rs.
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "a-class2-corr",
            "corr/class-2",
            "F-CLASS-2-1",
            "F-CLASS-2-7",
            "## Closures",
            "## Gates",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| a-class2-corr |") || crate::successor_admits(last.trim()),
            "a-class2-corr row not last"
        );
        assert_eq!(t.matches("| a-class2-corr |").count(), 1);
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
            last_mod == "pub mod r_class2_corr;" || crate::successor_admits(last_mod),
            "r_class2_corr mod not last"
        );
    }
}
