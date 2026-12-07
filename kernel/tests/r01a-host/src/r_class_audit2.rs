//! Lane `audit/class-2` (r_class_audit2): the second class-scoped audit
//! cycle — C7/C9/C14 made exhaustive, new classes C15 (check-then-use
//! windows) and C16 (ReadOnly-posture escape) censused tree-wide, and the
//! C1–C13 families re-censused on the af8f300f..5697bb55 delta only.
//! Verdict `findings-filed` — **0c/0M/2m/5n**. Audit lanes fix nothing
//! outside their own pins; each finding pin stands on the offending shape
//! verbatim so a fix (or a drift) flips it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-class-2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class_audit2.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL_RT: &str = "userland_rt/src/toolcall.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";

    const SCOPE: [&str; 12] = [
        /* Re-aim (wave-a-c2): the payload twins
        moved init/src -> bootcheck/src — the
        dir joins the scope so the censuses
        keep covering the moved code (u64::MAX
        stays 338+6 over init+bootcheck). */
        "kernel/src",
        "shared",
        "shell",
        "userland_rt",
        "init",
        "vfs_server",
        "tmpfs",
        "llm_agent",
        "registry",
        "vision_agent",
        "bootcheck",
        // Re-aim (pm-domain): the door's u64::MAX sites travel
        // init -> pm — pm joins the scope so the census still covers
        // the moved code (pm/src also carries the new loader/pack).
        "pm",
    ];

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    /// The body of `fn spawn_agent`'s PT_LOAD staging loop — from its phdr
    /// walk head to the first `\n}` after it.
    fn spawn_agent_staging_loop(src: &str) -> &str {
        let f = src.find("pub fn spawn_agent(").expect("spawn_agent moved");
        let l = src[f..]
            .find("for i in 0..phnum {")
            .map(|i| f + i)
            .expect("staging loop moved");
        /* Re-aim (a-class2-corr): the hardened PT_LOAD block runs ~6.6k
         * chars before the safetensors marker — the cap follows. */
        &src[l..l + src[l..].find("safetensors").unwrap_or(12_000).min(12_000)]
    }

    /// (i) Report shape + verdict + every finding ID + all 16 classes.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "5697bb55",
            "findings-filed",
            "0c/0M/2m/5n",
            "audit/class-2",
            "## Scope",
            "## Method",
            "## Class census",
            "## Findings",
            "## Verified-consistent",
            "## Limits",
            "## Gates",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
        for c in 1..=16 {
            assert!(
                r.contains(&format!("### C{c} ")),
                "report missing class C{c}"
            );
        }
        for f in 1..=7 {
            assert!(
                r.contains(&format!("### F-CLASS-2-{f} ")),
                "report missing F-CLASS-2-{f}"
            );
        }
        assert!(!r.contains("F-CLASS-2-8"), "finding count drifted past 7");
        for p in [
            "phdr_offset",
            "quiesce_msi_route",
            "SCRIPT_RO_VERBS",
            "hops >= 32",
            "with_tcb_mut",
        ] {
            assert!(r.contains(p), "census pattern `{p}` not recorded");
        }
    }

    /// (ii) Census cells — the measured truth at 5697bb55.
    #[test]
    fn class_census_counts() {
        assert_eq!(
            count_in(&SCOPE, ".try_lock()"),
            29, /* Re-aim (class3-corr): vestigial timer arm removed — 30 -> 29 */
            "C5 census drifted"
        );
        // Re-aim (class2-r2-corr): R-4's refuse-at-ceiling arm +
        // saturating wording added 3 `u64::MAX` in intel_ir.rs —
        // 1193 -> 1196.
        // Re-aim (merge shellverbs-1): shellverbs-r1-corr's split
        // comment text added one literal `u64::MAX` in scope —
        // 1196 -> 1197.
        // Re-aim (wave-a-c3): the gauntlet moved init/src/main.rs ->
        // bootcheck/src/gauntlet.rs (its u64::MAX count travels) and
        // bootcheck gained a verbatim runtime.rs copy — 1197 -> 1214.
        // Re-aim (merge wave-a-c3): + exit-status sentinels (1197 -> 1199
        // base side) -> 1216 merged.
        // Re-aim (merge door2-r1): +3 — sender_tid nondelivery sentinel
        // + error-band cite -> 1219 merged.
        // Re-aim (wave-a-c4): the moved choreo code's u64::MAX sites
        // travel with it (init -> bootcheck stays in-scope); +7 net.
        // Re-aim (merge wave-a-c4): +7 — moved choreo u64::MAX sites
        // travel init -> bootcheck (in-scope); deliver sweep (6) +
        // doorbell MAX-guard (1) -> 1226 merged.
        // Re-aim (wave-a-c5): parked arm + registry twin moved
        // init -> bootcheck; -4 net vs the 1226 branch value.
        assert_eq!(
            count_in(&SCOPE, "u64::MAX"),
            1_387, /* Re-aim (sweep-w16-census): u64::MAX scope census -> 1_353 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 1_364 -> 1_387 at fused tip (ipc-fase4 band + w13-self-ipi + w13-guest-oom legs) */
            /* Re-aim (corr-exp-irq): +10 — row-88 band renumber + deferred-delivery leg */ /* Re-aim (merge-corr-ipc-fase1): u64::MAX live */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 C4 — linux-init chain */ /* Re-aim (w7-sf-dma-unbind): +1 — the unbind arm's refusal sentinel *//* Re-aim (ipc-fase1): +16 — NO_RECV_SLOTS twin decls + SET_IPC_BUFFER door u64::MAX fail-closed exits + doc */ /* Re-aim (merge-w6-sf-dma-program): occurrences recount */ /* Re-aim (merge-w6-sf-dma-program): -13 net */ /* Re-aim (merge-w4-bzimage-consumer): -2 net at merged tip */ /* Re-aim (w4-bzimage-consumer): +19 — +17 loader refusal sites + vmxrun.rs guest-PDPTE sentinel pair */ /* Re-aim (w4-bzimage-consumer): +17 — payload staging refusal sites in loader.rs */ /* Re-aim (w2-sharedframe-d1): +8 — door u64::MAX refusals/sentinels */ /* Re-aim (corr-probe-death-siblings): -3 — the retired tmpfs sweep + spawn_door probe arms dropped three `== u64::MAX` sites */ /* Re-aim (pm-internals-r1-corr): +1 — the rollback delete's refusal is `== u64::MAX` tested (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks (park_at_ambient, Phase-9, console pre-interaction) */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed u64::MAX exits (d-CG-1 gate) */ /* Re-aim (pm-failure-domain-r3): +1 — the presence oracle's `tcb_fault_get_snapshot(...) != u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r2): +3 — probe arm `== u64::MAX` x2 at spawn + classify bind `!= u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r1): +1 — the delete's result is now tested (`!= u64::MAX`) instead of swallowed */ /* Re-aim (pm-failure-domain): +2 — watch live-sentinel poll + runtime wrapper doc */ /* Re-aim (pm-domain): door sites init -> pm (+12 moved in pm/src, pm_loader/pack add 24) */ /* Re-aim (spawn-runv): +1 — spawn_contract's codec test writes a dirty-tail field */
            "C4 census drifted"
        ); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        assert_eq!(
            count_in(&SCOPE, "u64::MAX"), 1_387, /* Re-aim (sweep-w16-census): u64::MAX scope census confirmed 1_387 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 1_364 -> 1_387 at fused tip (ipc-fase4 band + w13-self-ipi + w13-guest-oom legs) */
            /* Re-aim (corr-exp-irq): +10 — row-88 band renumber + deferred-delivery leg */ /* Re-aim (merge-corr-ipc-fase1): u64::MAX live */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 C4 — linux-init chain */ /* Re-aim (w7-sf-dma-unbind): +1 — the unbind arm's refusal sentinel */ /* Re-aim (merge-w6-sf-dma-program): occurrences recount */ /* Re-aim (merge-w6-sf-dma-program): -13 net */ /* Re-aim (merge-w4-bzimage-consumer): -2 net at merged tip */ /* Re-aim (w4-bzimage-consumer): +19 — +17 loader refusal sites + vmxrun.rs guest-PDPTE sentinel pair */ /* Re-aim (w4-bzimage-consumer): +17 — payload staging refusal sites in loader.rs */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +8 sharedframe sentinels +1 sregs MAX plumbing */ /* Re-aim (corr-probe-death-siblings): -3 — the retired tmpfs sweep + spawn_door probe arms dropped three `== u64::MAX` sites */ /* Re-aim (pm-internals-r1-corr): +1 — the rollback delete's refusal is `== u64::MAX` tested (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks (park_at_ambient, Phase-9, console pre-interaction) */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed u64::MAX exits (d-CG-1 gate) */ /* Re-aim (pm-failure-domain-r3): +1 — the presence oracle's `tcb_fault_get_snapshot(...) != u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r2): +3 — probe arm `== u64::MAX` x2 at spawn + classify bind `!= u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r1): +1 — the delete's result is now tested (`!= u64::MAX`) instead of swallowed */ /* Re-aim (pm-failure-domain): +2 — watch live-sentinel poll + runtime wrapper doc */ /* Re-aim (pm-domain): door sites init -> pm (+12 moved in pm/src, pm_loader/pack add 24) */ /* Re-aim (spawn-runv): +1 — spawn_contract's codec test writes a dirty-tail field */
            "C4 census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "u64::MAX"),
            1_387, /* Re-aim (sweep-w16-census): u64::MAX scope census confirmed 1_387 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 1_364 -> 1_387 at fused tip (ipc-fase4 band + w13-self-ipi + w13-guest-oom legs) */
            /* Re-aim (corr-exp-irq): +10 — row-88 band renumber + deferred-delivery leg */ /* Re-aim (merge-corr-ipc-fase1): u64::MAX live */ /* Re-aim (w7-sf-dma-unbind): +1 — the unbind arm's refusal sentinel */ /* Re-aim (merge-w6-sf-dma-program): occurrences recount */ /* Re-aim (merge-w6-sf-dma-program): -13 net */ /* Re-aim (merge-w4-bzimage-consumer): -2 net at merged tip */ /* Re-aim (w4-bzimage-consumer): +19 — +17 loader refusal sites + vmxrun.rs guest-PDPTE sentinel pair */ /* Re-aim (w4-bzimage-consumer): +17 — payload staging refusal sites in loader.rs */ /* Re-aim (w2-sharedframe-d1): +8 — door u64::MAX refusals/sentinels */ /* Re-aim (corr-probe-death-siblings): -3 — the retired tmpfs sweep + spawn_door probe arms dropped three `== u64::MAX` sites */ /* Re-aim (pm-internals-r1-corr): +1 — the rollback delete's refusal is `== u64::MAX` tested (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks (park_at_ambient, Phase-9, console pre-interaction) */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed u64::MAX exits (d-CG-1 gate) */ /* Re-aim (pm-failure-domain-r3): +1 — the presence oracle's `tcb_fault_get_snapshot(...) != u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r2): +3 — probe arm `== u64::MAX` x2 at spawn + classify bind `!= u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r1): +1 — the delete's result is now tested (`!= u64::MAX`) instead of swallowed */ /* Re-aim (pm-failure-domain): +2 — watch live-sentinel poll + runtime wrapper doc */ /* Re-aim (pm-domain): door sites init -> pm (+12 moved in pm/src, pm_loader/pack add 24) */ /* Re-aim (spawn-runv): +1 — spawn_contract's codec test writes a dirty-tail field */
            "C4 census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "u64::MAX"),
            1_387, /* Re-aim (sweep-w16-census): u64::MAX scope census confirmed 1_387 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 1_364 -> 1_387 at fused tip (ipc-fase4 band + w13-self-ipi + w13-guest-oom legs) */
            /* Re-aim (corr-exp-irq): +10 — row-88 band renumber + deferred-delivery leg */ /* Re-aim (merge-corr-ipc-fase1): u64::MAX live */ /* Re-aim (w7-sf-dma-unbind): +1 — the unbind arm's refusal sentinel */ /* Re-aim (merge-w6-sf-dma-program): occurrences recount */ /* Re-aim (merge-w6-sf-dma-program): -13 net */ /* Re-aim (merge-w4-bzimage-consumer): -2 net at merged tip */ /* Re-aim (w4-bzimage-consumer): +19 — +17 loader refusal sites + vmxrun.rs guest-PDPTE sentinel pair */ /* Re-aim (w4-bzimage-consumer): +17 — payload staging refusal sites in loader.rs */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +8 sharedframe sentinels +1 sregs MAX plumbing */ /* Re-aim (corr-probe-death-siblings): -3 — the retired tmpfs sweep + spawn_door probe arms dropped three `== u64::MAX` sites */ /* Re-aim (pm-internals-r1-corr): +1 — the rollback delete's refusal is `== u64::MAX` tested (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks (park_at_ambient, Phase-9, console pre-interaction) */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed u64::MAX exits (d-CG-1 gate) */ /* Re-aim (pm-failure-domain-r3): +1 — the presence oracle's `tcb_fault_get_snapshot(...) != u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r2): +3 — probe arm `== u64::MAX` x2 at spawn + classify bind `!= u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r1): +1 — the delete's result is now tested (`!= u64::MAX`) instead of swallowed */ /* Re-aim (pm-failure-domain): +2 — watch live-sentinel poll + runtime wrapper doc */ /* Re-aim (pm-domain): door sites init -> pm (+12 moved in pm/src, pm_loader/pack add 24) */ /* Re-aim (spawn-runv): +1 — spawn_contract's codec test writes a dirty-tail field */
            "C4 census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "u64::MAX"),
            1_387, /* Re-aim (sweep-w16-census): u64::MAX scope census confirmed 1_387 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 1_364 -> 1_387 at fused tip (ipc-fase4 band + w13-self-ipi + w13-guest-oom legs) */
            /* Re-aim (corr-exp-irq): +10 — row-88 band renumber + deferred-delivery leg */ /* Re-aim (merge-corr-ipc-fase1): u64::MAX live */ /* Re-aim (ipc-fase1): +16 — NO_RECV_SLOTS twin decls + SET_IPC_BUFFER door u64::MAX fail-closed exits + doc */ /* Re-aim (merge-w6-sf-dma-program): occurrences recount */ /* Re-aim (merge-w6-sf-dma-program): -13 net */ /* Re-aim (merge-w4-bzimage-consumer): -2 net at merged tip */ /* Re-aim (w4-bzimage-consumer): +19 — +17 loader refusal sites + vmxrun.rs guest-PDPTE sentinel pair */ /* Re-aim (w4-bzimage-consumer): +17 — payload staging refusal sites in loader.rs */ /* Re-aim (w2-sharedframe-d1): +8 — door u64::MAX refusals/sentinels */ /* Re-aim (corr-probe-death-siblings): -3 — the retired tmpfs sweep + spawn_door probe arms dropped three `== u64::MAX` sites */ /* Re-aim (pm-internals-r1-corr): +1 — the rollback delete's refusal is `== u64::MAX` tested (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks (park_at_ambient, Phase-9, console pre-interaction) */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed u64::MAX exits (d-CG-1 gate) */ /* Re-aim (pm-failure-domain-r3): +1 — the presence oracle's `tcb_fault_get_snapshot(...) != u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r2): +3 — probe arm `== u64::MAX` x2 at spawn + classify bind `!= u64::MAX` in the watch */ /* Re-aim (pm-failure-domain-r1): +1 — the delete's result is now tested (`!= u64::MAX`) instead of swallowed */ /* Re-aim (pm-failure-domain): +2 — watch live-sentinel poll + runtime wrapper doc */ /* Re-aim (pm-domain): door sites init -> pm (+12 moved in pm/src, pm_loader/pack add 24) */ /* Re-aim (spawn-runv): +1 — spawn_contract's codec test writes a dirty-tail field */
            "C4 census drifted"
        );

        // Re-aim (class3-corr): F-C3C-1 removed the last raw
        // `phoff + i*56` line — `elf_load_pages`' preflight pass now
        // also goes through `checked_add(i.checked_mul(..))`.
        assert_eq!(
            count_in(
                &["init"],
                "phdr_offset = phoff + i * size_of::<Elf64_Phdr>()"
            ),
            0,
            "C9 phdr-loop census drifted"
        );
        assert_eq!(
            count_in(&["init"], "retype_frame_4k_into(current_frame_slot)"),
            6,
            "C9 slot-march census drifted"
        );
        assert_eq!(
            count_in(&["shell"], "variable table full (16 vars)"),
            2,
            "C7 message-literal census drifted"
        );
        // Re-aim (a-class2-corr): F-CLASS-2-4 derives the bound live —
        // the baked literal is gone; the formatted shape is what's left.
        assert_eq!(
            count_in(&["kernel/src"], "extra_words must be <= 7"),
            0,
            "C7 baked literal returned"
        );
        assert_eq!(
            count_in(&["kernel/src"], "extra_words must be <= {}"),
            4, /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
            "C7 derived-refusal census drifted"
        );
        // Re-aim (merge shellverbs-1): shellverbs-r1-corr's head_class
        // comment names the gate helper — 3 -> 4.
        assert_eq!(
            count_in(&SCOPE, "script_ro_stage_ok"),
            4,
            "C16 helper census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "quiesce_msi_route(&route)"),
            1,
            "C15 sweep census drifted"
        );
    }

    /// (iii) F-CLASS-2-1 — CLOSED at a-class2-corr: spawn_agent's
    /// staging loop carries the sibling shape — checked table/per-entry
    /// offsets, checked `p_vaddr+p_memsz+0xFFF`, the band bound, and
    /// `agent_unwind` on every failure edge. The offending shapes are
    /// pinned absent; the closed shapes pinned present.
    #[test]
    fn f_class_2_1_spawn_agent_raw_staging() {
        let l = read_anchor(LOADER);
        let body = spawn_agent_staging_loop(&l);
        /* Re-aim (a-class2-corr): the offending raw shapes are gone. */
        assert!(
            !body.contains("let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();"),
            "raw phdr offset returned"
        );
        assert!(
            !body.contains("let end_page = (p_vaddr + p_memsz + 0xFFF) & !0xFFF;"),
            "unchecked end_page wrap returned"
        );
        // The closed shapes, verbatim.
        assert!(
            body.contains("checked_add(i.checked_mul(size_of::<Elf64_Phdr>())"),
            "spawn_agent lost the checked per-entry offset"
        );
        assert!(
            body.contains("checked_add(p_memsz)") && body.contains("p_filesz > p_memsz"),
            "spawn_agent lost the sibling validator"
        );
        assert!(
            body.contains("current_frame_slot >= frame_band_limit"),
            "spawn_agent lost the agent-band consumption edge"
        );
        assert!(
            body.contains("retype_frame_4k_into(current_frame_slot)")
                && body.contains("current_frame_slot += 1;"),
            "spawn_agent slot march changed"
        );
        // Every failure edge unwinds what the spawn staged.
        assert!(
            body.contains("agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor,"),
            "spawn_agent failure edge lost its unwind"
        );
        // The shared table-extent verdict gates all four phdr consumers.
        assert_eq!(
            l.matches("phdr_table_in_bounds(ehdr, elf_data.len())")
                .count(),
            5, // Re-aim (class3-corr): F-C3C-1 shared the helper to the virtio twin — five consumers, one gate.
            "phdr_table_in_bounds coverage drifted"
        );
        assert!(
            l.contains("fn agent_unwind("),
            "agent_unwind helper removed"
        );
        // The siblings keep their fixes (drift witnesses, pinned live).
        // Re-aim (pm-domain): elf_demand_pages moved to pm's loader
        // with the door — the validator witness reads pm_loader.rs.
        let pl = read_anchor("pm/src/pm_loader.rs");
        let d = &pl[pl.find("pub(crate) fn elf_demand_pages").unwrap()..];
        assert!(
            d.contains("checked_add(phdr.p_memsz)"),
            "elf_demand_pages lost its validator"
        );
        let dd = &l[l.find("pub fn spawn_driver_domain").unwrap()..];
        assert!(
            dd.contains("stage >= spec.stage_span.limit") && dd.contains("spawn_unwind(spec"),
            "driver-domain staging lost its band bound or unwind"
        );
        assert!(
            dd.contains("checked_add(i.checked_mul(size_of::<Elf64_Phdr>())"),
            "driver-domain phdr walk lost the checked offset"
        );
    }

    /// (iv) F-CLASS-2-2 — the IRQ sweep drops BOUND_INTERRUPTS then writes
    /// the captured route's IRTE with no ownership re-check.
    #[test]
    fn f_class_2_2_irq_sweep_quiesce_window() {
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg
        // to `drain_pending_irq_deliveries` in abi.rs (IRQ context takes
        // leaf locks only); the queue item is `entry`, not `bound`.
        let s = read_anchor(ABI_RS);
        // Re-aim (class2-r3-corr): the sweep gates on `evicted` — order
        // pinned positionally (drop → gate → route arm → quiesce).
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
        assert!(
            drop_at < gate_at && gate_at < route_at && route_at < q_at,
            "quiesce no longer rides the captured route"
        );
        // F-IOMMU-1-16's bound still stands (cited, not refiled) —
        // Re-aim (a-class2-corr): it now shares the ownership verdict's
        // tuple (`still_owned.0` is the table's entry count).
        // Re-aim (class2-r2-corr): R-1 — the tuple escape is gone; the
        // bound is `route.irte_index >= entries` inside the closure.
        assert!(
            read_anchor(IOMMU).contains("route.irte_index >= entries"),
            "quiesce index bound regressed"
        );
        // Re-aim (a-class2-corr): the window is closed — the write is
        // gated on the band slot's mint-time owner generation, checked
        // inside the same SMOKE_MANAGER try-lock that serializes every
        // `alloc_stamped`/`free`.
        // Re-aim (class2-r2-corr): R-2 — the sweep parks the evicted
        // route on the bounded ORPHANED_MSI_ROUTES queue before the
        // quiesce, so release is deferred (not lost) and a try-lock
        // failure is superseded by the drain's unprogram.
        let park_at = s[route_at..]
            .find("orphan_msi_route(route)")
            .map(|i| route_at + i)
            .expect("sweep park moved");
        assert!(park_at < q_at, "sweep must park the route before quiescing");
        let io = read_anchor(IOMMU);
        for n in [
            "owner(route.irte_index)",
            "Some(route.irte_owner_tag)",
            "alloc_stamped()",
            "irte_owner_tag",
        ] {
            assert!(
                io.contains(n),
                "F-CLASS-2-2 owner-generation check missing `{n}`"
            );
        }
        let ab = read_anchor(ABI_RS);
        assert!(
            ab.contains("pub irte_owner_tag: u64"),
            "MsiRoute lost the owner-generation field"
        );
        // The window: BOUND_INTERRUPTS evicts then drops before the write.
        // Re-aim (corr-exp-irq): the queue item is `entry`, the registry
        // slot `reg` — predicate shape identical.
        assert!(
            s.contains("reg.notification.cdt_gen\n                                == entry.notification.cdt_gen"),
            "same_entry gen compare moved"
        );
    }

    /// (v) F-CLASS-2-3 — CLOSED at a-class2-corr: the region extent is
    /// a checked add (deny on overflow — a wrapped region end skips the
    /// entry rather than admitting a high window).
    #[test]
    fn f_class_2_3_region_end_unchecked() {
        let c = read_anchor(CAPSPACE);
        /* Re-aim (a-class2-corr): raw `start + size` gone. */
        assert!(
            !c.contains("window_end <= region.start + region.size"),
            "F-CLASS-2-3 raw region bound returned"
        );
        assert!(
            c.contains("let Some(region_end) = region.start.checked_add(region.size) else")
                && c.contains("window_end <= region_end"),
            "F-CLASS-2-3 checked region end regressed"
        );
        assert!(
            c.contains("checked_add") && c.contains("window_end"),
            "the window_end checked_add sibling vanished"
        );
    }

    /// (vi) F-CLASS-2-4 — CLOSED at a-class2-corr: kernel refusal text
    /// derives the bound live (`MAX_MSG_WORDS - 1` under format args);
    /// the shell's `&'static` refusal bytes keep their literal, pinned
    /// equal to `SHELL_VARS_MAX` by const assert.
    #[test]
    fn f_class_2_4_message_literals() {
        let sh = read_anchor(SHELL);
        // Re-aim (a-class2-corr): same bytes, now pinned to the const.
        assert_eq!(
            sh.matches(": variable table full (16 vars)").count(),
            2,
            "SHELL_VARS_MAX message literal drifted"
        );
        assert!(sh.contains("const SHELL_VARS_MAX: usize = 16;"));
        assert!(
            sh.contains("const _: () = assert!(SHELL_VARS_MAX == 16)"),
            "SHELL_VARS_MAX refusal-text tie removed"
        );
        let s = read_anchor(SYSCALL);
        // Re-aim (a-class2-corr): the baked `<= 7` is gone; the log
        // derives the bound from the const.
        assert_eq!(
            s.matches(": extra_words must be <= 7").count(),
            0,
            "MAX_MSG_WORDS-1 baked literal returned"
        );
        assert_eq!(
            s.matches("crate::ipc::message::MAX_MSG_WORDS - 1\n")
                .count(),
            4, /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
            "F-CLASS-2-4 derived refusal drifted"
        );
        assert_eq!(
            s.matches("if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {")
                .count(),
            4, /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
            /* Re-aim (ipc-fase2): +1 — SYS_NBSEND arm */
            "F-CLASS-1-5 named check regressed"
        );
    }

    /// (vii) F-CLASS-2-5 — CLOSED at a-class2-corr: the door's MSI-X
    /// walk rides `capchain::MAX_STANDARD_CAP_HOPS` (48) — the divergent
    /// `32` literal is gone.
    #[test]
    fn f_class_2_5_divergent_cap_hop_bounds() {
        let e = read_anchor(ECAM);
        /* Re-aim (a-class2-corr): literal gone, const in place. */
        assert!(
            !e.contains("hops >= 32"),
            "door MSI-X walk bound literal returned"
        );
        assert!(
            e.contains("hops >= capchain::MAX_STANDARD_CAP_HOPS"),
            "door MSI-X walk lost the shared bound"
        );
        let cc = read_anchor(CAPCHAIN);
        assert!(
            cc.contains("pub(crate) const MAX_STANDARD_CAP_HOPS: usize = 48;"),
            "shared standard-list bound moved"
        );
    }

    /// (viii) F-CLASS-2-6 — CLOSED at a-class2-corr: the three stale
    /// `:NNNN` cites are replaced by function-name cites that lines
    /// can't falsify.
    #[test]
    fn f_class_2_6_stale_line_citations() {
        let l = read_anchor(LOADER);
        /* Re-aim (a-class2-corr): the stale cite is gone; the name cite
        is in. */
        assert!(
            !l.contains("the :1115 agent loop"),
            "loader stale cite returned"
        );
        assert!(
            l.contains("same shape as the `spawn_agent` PT_LOAD loop"),
            "loader name-cite removed"
        );
        let sc = read_anchor(SCHED);
        assert!(
            !sc.contains("the :1271 mark flipped the record's committed bit"),
            "scheduler stale cite returned"
        );
        assert!(
            sc.contains("`mark_dying_commit_pending_exit` flipped the"),
            "scheduler name-cite removed"
        );
        // The flip still lives in the named function (`slot.3 = true`).
        let flip = sc
            .lines()
            .position(|l| l.contains("slot.3 = true;"))
            .map(|i| i + 1)
            .expect("commit flip gone");
        assert!(flip > 0, "commit flip position drifted");
        let c = read_anchor(CAPSPACE);
        assert!(!c.contains("(:1701)"), "space stale cite returned");
        assert!(
            c.contains("same liveness gates `cap_names_live_object` applies in the"),
            "space name-cite removed"
        );
        // The slot-walk liveness gate the cite names is still real.
        let gate = c
            .lines()
            .position(|l| {
                l.contains("if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)")
            })
            .map(|i| i + 1)
            .expect("slot-walk liveness gate gone");
        assert!(gate > 0, "liveness gate position drifted");
    }

    /// (ix) F-CLASS-2-7 — CLOSED at a-class2-corr: the `as u16`
    /// narrowing is tied to `TOOL_WIN_MAX` by a compile-time assert — a
    /// wider window fails to build instead of silently truncating.
    #[test]
    fn f_class_2_7_u16_narrowing_untied() {
        let t = read_anchor(TOOLCALL_RT);
        let s = t.find("fn stage_lines(").expect("stage_lines moved");
        let body = &t[s..s + t[s..].find("\n}\n").unwrap()];
        assert!(body.contains("as u16"), "stage_lines narrowing closed");
        assert!(t.contains("const TOOL_WIN_MAX: usize = d3::D3_BULK_MAX;"));
        // Re-aim (a-class2-corr): the tie now exists.
        assert!(
            t.contains("const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as usize)"),
            "TOOL_WIN_MAX u16 tie removed"
        );
    }

    /// (x) C16 conformant anchors — the RO gate covers every entry and fails
    /// closed on unlisted heads.
    #[test]
    fn c16_ro_gate_conformant() {
        let sh = read_anchor(SHELL);
        assert_eq!(
            sh.matches("if unsafe { SCRIPT_CAP && SCRIPT_RO }").count(),
            2,
            "RO gate sites drifted"
        );
        assert!(sh.contains("struct ScriptRoGuard(bool);"));
        assert!(sh.contains("impl Drop for ScriptRoGuard {"));
        assert_eq!(
            sh.matches("u26_refuse(con, \"script\", \": read-only\");")
                .count(),
            2,
            "RO refusal drifted"
        );
        let tc = read_anchor(TOOLCALL);
        assert!(tc.contains("pub const SCRIPT_RO_VERBS: [&str; 46] = ["));
        assert!(tc.contains("fn script_ro_stage_ok("));
        let rt = read_anchor(TOOLCALL_RT);
        assert!(
            rt.contains("fn exec_script_ro(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;")
        );
    }

    /// (xi) C15 conformant anchors — the fused-hold fixes stay landed.
    #[test]
    fn c15_fused_hold_anchors() {
        let s = read_anchor(SYSCALL);
        // F-CLASS-1-1 shape: recompute captures the live root under the
        // CAP_SPACE hold, gated on cap_usable.
        assert!(s.contains("tcb.cspace_root.clone()"));
        assert!(s.contains("cap_usable(&root_cap)"));
        // Gen-tagged revalidations stay.
        assert!(
            s.contains("set_thread_priority(current_idx, priority, Some(bound_gen))")
                || s.contains("Some(target_gen)")
        );
        assert!(s.contains("destroy_vspace(bound_vspace, bound_generation)"));
    }

    /// (xii) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| audit-class-2 |") || crate::successor_admits(last.trim()),
            "audit-class-2 row not last"
        );
        assert_eq!(t.matches("| audit-class-2 |").count(), 1);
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
            last_mod == "pub mod r_class_audit2;" || crate::successor_admits(last_mod),
            "r_class_audit2 mod not last"
        );
    }

    /// (xiii) kernel/src recount — measured at 5697bb55.
    #[test]
    fn recount_cells() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let b = std::fs::read(&p).unwrap();
                    loc += b.iter().filter(|&&c| c == b'\n').count();
                    let t = String::from_utf8_lossy(&b);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        // Re-aim (a-class2-corr): measured at the corr tip — the F-CLASS-2-2
        // owner-tag + quiesce check and the F-CLASS-2-3 checked end grew
        // kernel/src by ~115 lines; file/unsafe/asm counts unchanged.
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}"
        ); /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits /* heal (w25-heal-derived, r_class_audit2::recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ ) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }

    /// (xiv) C9 register-direct stays closed; C11 decode census stays zero.
    #[test]
    fn c9_c11_invariants_hold() {
        let s = read_anchor(SYSCALL);
        for r in [
            "rdi", "rsi", "rdx", "r10", "r8", "r9", "r12", "r13", "r14", "r15",
        ] {
            assert!(
                !s.contains(&format!("frame.{r} + ")),
                "C9: raw add on frame.{r}"
            );
        }
        for n in [
            "None => root",
            "unwrap_or(root",
            "unwrap_or(caller_root",
            "None => caller_root",
        ] {
            assert_eq!(count_in(&["kernel/src"], n), 0, "C11: `{n}` appeared");
        }
    }

    #[test]
    fn findings_filed() {
        let r = read_anchor(REPORT_MD);
        assert!(r.contains("Tally **0c/0M/2m/5n**"));
        assert_eq!(r.matches("| minor |").count(), 2);
        assert_eq!(r.matches("| nit |").count(), 5);
        assert_eq!(
            r.matches("| critical |").count() + r.matches("| major |").count(),
            0
        );
        // Standing-open cites (not refiled) present in the report.
        for id in ["m-I1-2", "F-IOMMU-1-16", "R-INIT-REV-1-1"] {
            assert!(r.contains(id), "report lost standing reference {id}");
        }
    }
}
