//! r_wave4_corr_rev1 — wave4-corr-rev-1 adversarial-review pins
//! (rev/wave4-corr): review of corrective `a-wave4-corr`
//! (`5827844b`, merged `38e57139`) against
//! `docs/reviews/REVIEW-WAVE4-2026-09-26.md`, examined at merged head
//! `79b8b9ae`.
//! Verdict REVISE — 0c/1M/0m/0n (`docs/reviews/REVIEW-WAVE4-CORR.md`).
//!
//! W4CR-1 (major): the U-4 claim invariant's enforcement is absent at
//! head — `uart_claim_poll` survives at exactly 2 scheduler sites
//! (`configure_user_thread` polls a just-cleared table;
//! `delete_thread_impl`), zero in syscall/mod.rs: the fused
//! SYS_IOPORT_ENABLE success arm and `recompute_ioport_ranges` carry
//! no re-poll, so a runtime COM1 grant leaves the kernel printing on
//! a driven wire unmarked, and a revoke leaves the claim stuck true.
//! Merge `5034c8e9` resolved mod.rs to the class-rrc branch (written
//! pre-U4), discarding all five sites; the re-aimed census pins
//! ratified the loss with a false "maintained inside the recompute
//! hold" justification.
//!
//! Verified closures (pins assert the fixed shapes): m-WAVE4-1
//! classify ordered inside `!armed` before DONE/err-word with the
//! armed window lapse-free; m-WAVE4-2 intersection predicate +
//! covers-helper extinct; m-WAVE4-3 Option-forward read-only probe;
//! n-WAVE4-1 real-tid marker; n-WAVE4-2 bounded-wrap verbatim;
//! m-38-2 DDENV single-source + resolve ⊆ mint + honest deferred
//! cell.
//!
//! Pins assert CURRENT truth — W4CR-1's evidence needles bind the
//! regressed census so a corrective fix drifts them and re-arms.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASCONTRACT: &str = "shared/src/assist_contract.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const A_U5_1: &str = "docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md";
    const DDENV: &str = "shared/src/ddenv.rs";
    const INVENTORY: &str = "shared/src/inventory.rs";
    const INV_FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_wave4_corr.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REVIEW-WAVE4-CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave4_corr_rev1.cmd.txt";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists with the verdict, tally, and the finding id.
    #[test]
    fn report_shape() {
        let r = read_anchor(REPORT);
        for needle in [
            "REVIEW-WAVE4-CORR",
            "wave4-corr-rev-1",
            "REVISE",
            "0c/1M/0m/0n",
            "W4CR-1",
            "5827844b",
            "a-wave4-corr",
        ] {
            assert!(r.contains(needle), "report missing {needle}");
        }
    }

    /// W4CR-1 closure pin — Re-aim (wave4-r2-corr): this test
    /// truth-bound the REGRESSION at the reviewed head (mod.rs 0
    /// sites, arm/recompute free of poll). The corrective landed the
    /// restoration it described, so the polarity flips to the
    /// CLOSED shape: the claim gate's enforcement is present —
    /// mod.rs carries 4 `uart_claim_poll` sites (ENABLE arm, the
    /// recompute post-hold exit, both self-test sites), sched/mod.rs
    /// carries the probe's 1, scheduler.rs keeps its 2 — the same
    /// census r_u4::hook_site_census now asserts mechanically.
    #[test]
    fn w4cr1_enforcement_absent_at_head() {
        const CALL: &str = "crate::serial::uart_claim_poll()";
        let modrs = read_anchor(MODRS);
        let sched = read_anchor(SCHED);
        let sched_mod = read_anchor("kernel/src/sched/mod.rs");
        // Re-aim (wave4-r2-corr): W4CR-1 closed — the regressed census
        // asserted here (0/2) is now the fixed census (4/1/2).
        assert_eq!(
            modrs.matches(CALL).count(),
            4,
            "W4CR-1 closed: mod.rs poll-site census drifted"
        );
        assert_eq!(
            sched.matches(CALL).count(),
            2,
            "W4CR-1: scheduler poll-site census drifted"
        );
        assert_eq!(
            sched_mod.matches(CALL).count(),
            1,
            "W4CR-1 closed: sched/mod.rs probe poll lost"
        );
        // The ENABLE arm now re-derives the claim post-hold, before
        // the TSS bitmap makes the granted ports drivable.
        let arm = modrs.split_once("SYS_IOPORT_ENABLE =>").expect("arm lost").1;
        let arm = arm
            .split_once("SYS_INTERRUPT_BIND =>")
            .expect("next arm lost")
            .0;
        let drop_at = arm.find("drop(space)").expect("space drop lost");
        let poll_at = arm.find(CALL).expect("poll lost");
        let refresh_at = arm.find("scheduler::refresh_current_ioport_ranges();")
            .expect("TSS refresh lost");
        assert!(
            drop_at < poll_at && poll_at < refresh_at,
            "W4CR-1 closed: SYS_IOPORT_ENABLE arm must mark the claim post-hold before ports are drivable"
        );
        crate::r_u4::assert_ioport_enable_refresh(arm);
        // Recompute must publish UART ownership before installing the current table.
        let sweep = modrs.split_once("pub(crate) fn recompute_ioport_ranges()")
            .expect("sweep lost").1;
        let sweep = sweep.split_once("\n}").expect("sweep end lost").0;
        assert!(
            sweep.contains("allowed_io_ranges") && flat(sweep).ends_with(
                "drop(space);crate::serial::uart_claim_poll();scheduler::refresh_current_ioport_ranges();"
            ),
            "W4CR-1 closed: recompute_ioport_ranges lost its post-hold poll/refresh tail"
        );
        assert_eq!(sweep.matches(CALL).count(), 1, "sweep must poll exactly once");
        // The intersection predicate + tid-carrying poll body are
        // still the live shapes (the mechanism is right; only the
        // enforcement is gone).
        let ser = read_anchor(SERIAL);
        let f = flat(&ser);
        for needle in [
            "start<=COM1_PORT_LAST&&end>=COM1_PORT_FIRST",
            "any(|&(start,end)|ioport_range_intersects_com1(start,end))",
            ".then_some(tcb.tid)",
            "holder=Some(tid)",
        ] {
            assert!(
                f.contains(needle),
                "poll mechanism drifted — re-derive wave4-corr-rev1: {needle}"
            );
        }
    }

    /// m-WAVE4-1 verified: classify ordering bound → !armed →
    /// BAD_SID → DONE → err-word; armed window lapse-free.
    #[test]
    fn m_wave4_1_classify_inside_gate_verified() {
        let tc = read_anchor(TOOLCALL);
        let drain = tc.find("if out.pulled >= bound").expect("bound lost");
        let gate = tc[drain..]
            .find("if !armed")
            .map(|i| drain + i)
            .expect("gate lost");
        let bad_sid = tc[gate..]
            .find("== ac::ASSIST_ERR_BAD_SID")
            .map(|i| gate + i)
            .expect("BAD_SID lost");
        let done = tc[bad_sid..]
            .find("ac::ASSIST_OP_DONE")
            .map(|i| bad_sid + i)
            .expect("DONE lost");
        let err_word = tc[done..]
            .find("is_err_word(w)")
            .map(|i| done + i)
            .expect("err-word lost");
        assert!(
            drain < gate && gate < bad_sid && bad_sid < done && done < err_word,
            "m-WAVE4-1: classify order drifted — fix reverted?"
        );
        let window = flat(&tc[drain..gate]);
        assert!(
            !window.contains("ASSIST_ERR_BAD_SID") && !window.contains("drain_lapsed=true"),
            "m-WAVE4-1: a lapse classify survives inside the armed window"
        );
        // The unarmed drain keeps its bounded termination: stale
        // counter + ASK_STALE_MAX + one ABORT + drain_lapsed.
        let unarmed = flat(&tc[gate..]);
        for needle in [
            "stale+=1;",
            "stale>ASK_STALE_MAX",
            "ac::ASSIST_OP_ABORT",
            "out.drain_lapsed=true;",
        ] {
            assert!(
                unarmed.contains(needle),
                "unarmed drain bound drifted: {needle}"
            );
        }
    }

    /// m-WAVE4-3 verified: bind arms forward `configured_priority()`
    /// and apply only on `Some`; retype leaves the flag false; only
    /// `set_priority` flips it; probe call-site census unchanged.
    #[test]
    fn m_wave4_3_read_only_probe_verified() {
        let f = flat(&read_anchor(MODRS));
        for needle in [
            "Ok((tcb_obj.configured_priority(),bind_gen))",
            "Ok((tcb_obj.configured_priority(),bound_gen))",
            "set_thread_priority(target_idx,priority,Some(bound_gen),",
            "set_thread_priority(current_idx,priority,Some(bound_gen))",
        ] {
            assert!(f.contains(needle), "m-WAVE4-3 gate drifted: {needle}");
        }
        assert!(
            !f.contains("Ok((tcb_obj.priority(),"),
            "m-WAVE4-3: always-apply priority forward survived"
        );
        for needle in [
            "tcb_obj.bind_thread(target_idx,bind_gen)",
            "tcb_obj.bind_thread(current_idx,bound_gen)",
        ] {
            assert!(f.contains(needle), "m-WAVE4-3 bind path drifted: {needle}");
        }
        let s = flat(&read_anchor(SPACE));
        for needle in [
            "priority_configured:bool",
            "priority_configured:false",
            "self.priority_configured=true;",
            "fnconfigured_priority(&self)->Option<u8>",
            "priority:128,",
        ] {
            assert!(s.contains(needle), "TcbObject surface drifted: {needle}");
        }
        // Probe call-site census (per-site bind calls on the named
        // scratch slot). Re-aim (corr-probe-death-siblings): the
        // tmpfs and spawn_door R|W|G scratch probes are retired —
        // they read AUTHORITY, not death; only the registry's
        // init-minted WRITE|REVOKE probe survives.
        for (path, slot, calls) in [
            (REGISTRY, "REGISTRY_PROBE_TCB_SLOT", 6usize), /* Re-aim (registry-lease): +1 NOTIFY_EXIT verify probe */
            /* Re-aim (corr-vfs-reap): F-AVS-1 retired vfs's probe —
             * no confirmed-dead oracle exists for a foreign tid on
             * this wire, so the sweep (and the row) is gone. */
            (TMPFS, "DOMAIN_SERVICE_PROBE_TCB_SLOT", 0),
            (SPAWN_DOOR, "SPAWN_DOOR_PROBE_TCB_SLOT", 0), /* Re-aim (corr-probe-death-siblings): sweep + stale-binding + HELLO reclaim retired */
        ] {
            let sf = flat(&read_anchor(path));
            assert_eq!(
                sf.matches(&format!("tcb_bind_thread({slot}")).count(),
                calls,
                "{path} probe census drifted"
            );
        }
        // Tids are monotonic — the probe→release TOCTOU can never
        // name a recycled live thread.
        assert!(
            flat(&read_anchor(TCB)).contains("NEXT_TID.fetch_add(1,"),
            "tid monotonicity mechanism drifted"
        );
    }

    /// n-WAVE4-1/-2 verified: real-tid marker; bounded wrap verbatim
    /// at every stale-sid claim site.
    #[test]
    fn notes_closed_verified() {
        let ser = read_anchor(SERIAL);
        assert!(
            !ser.contains("holder = Some(idx)"),
            "n-WAVE4-1: slot-index marker survived"
        );
        for (path, bound_needles) in [
            (
                ASCONTRACT,
                &["within the epoch horizon", "the sid MAY collide", "2^24"][..],
            ),
            (
                A_U5_1,
                &["within 2^24 mints of a slot", "the sid MAY collide"][..],
            ),
            (ASSISTANT, &["2^24-mint", "horizon"][..]),
            (ASK, &["2^24 mints per slot"][..]),
            (TOOLCALL, &["2^24 mints per slot"][..]),
        ] {
            let src = read_anchor(path);
            for n in bound_needles {
                assert!(
                    src.contains(n),
                    "n-WAVE4-2 bound wording lost in {path}: {n}"
                );
            }
            let f = flat(&src);
            assert!(
                !f.contains("re-mintedtwin.") && !f.contains("resolvesthetwin."),
                "n-WAVE4-2: unqualified overclaim survives in {path}"
            );
        }
    }

    /// m-38-2 DDENV dispositions hold: budget single-sourced, the
    /// mint consults window_mintable + cumulative chunk census,
    /// resolve consults mint_precondition, and the deferred
    /// has_dma_scope cell stays declared-vs-effective honest.
    #[test]
    fn m38_2_ddenv_dispositions_hold() {
        let space = read_anchor(SPACE);
        for needle in [
            "veridian_shared::ddenv::CLAIM_IOMEM_MINT_BUDGET as usize",
            "veridian_shared::ddenv::window_mintable(",
            "veridian_shared::ddenv::window_chunk_count(",
            "mmio_mints > MAX_CLAIM_IOMEM_MINTS",
            "resources.dma_scope().is_some() && dma_covered",
        ] {
            assert!(space.contains(needle), "m-38-2 mint side drifted: {needle}");
        }
        assert!(
            read_anchor(INVENTORY).contains("crate::ddenv::mint_precondition("),
            "resolve no longer consults mint_precondition"
        );
        let fill = flat(&read_anchor(INV_FILL));
        assert!(
            fill.contains("entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id()))asu8") /* Re-aim (merge-corr-w10-ddenv-effective-scope): row-13 cell consumed — effective verdict join, per rev F-W10D-REV-2 integrator-owned re-aim */,
            "m-38-2 deferred cell drifted off the declared bit"
        );
        let dd = read_anchor(DDENV);
        for needle in ["CLAIM_IOMEM_MINT_BUDGET", "pub const fn mint_precondition"] {
            assert!(dd.contains(needle), "ddenv surface drifted: {needle}");
        }
    }

    /// The corrective's own pin file is present and non-vacuous: it
    /// pins each fix by mechanism, not by name alone.
    #[test]
    fn corr_pins_present_non_vacuous() {
        let p = read_anchor(CORR_PINS);
        for needle in [
            "fix_m_wave4_1_classify_inside_unarmed_gate",
            "fix_m_wave4_2_intersection_bound_and_census",
            "fix_m_wave4_3_read_only_probe_by_construction",
            "fix_n_wave4_1_marker_prints_real_tid",
            "fix_n_wave4_2_bounded_wrap_named_verbatim",
            "ioport_range_intersects_com1",
            "configured_priority()",
        ] {
            assert!(p.contains(needle), "r_wave4_corr drifted: {needle}");
        }
        // The review pins were re-aimed with the marked convention.
        let rev = read_anchor("kernel/tests/r01a-host/src/r_wave4_rev.rs");
        assert!(
            rev.matches("Re-aim (a-wave4-corr)").count() >= 4,
            "a-wave4-corr re-aim markers missing on r_wave4_rev"
        );
        // The §13 record row names the drift it legitimized.
        let doc = read_anchor(FREEZE_DOC);
        for needle in [
            "| a-wave4-corr ",
            "SYS_TCB_BIND_THREAD",
            "configured_priority",
        ] {
            assert!(doc.contains(needle), "§13 record row drifted: {needle}");
        }
    }

    /// Lane discipline: own mod at lib.rs END, MODS/ROWS sorted
    /// inserts, ledger row at END, sidecar fields, re-aim markers.
    #[test]
    fn own_mod_ledger_sidecar_reaims() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_wave4_corr_rev1;"
                || crate::successor_admits(last_mod.trim()), /* Re-aim (wave4-r2-corr): the corrective's mod lands at END after this one */
            "r_wave4_corr_rev1 is not the last mod in lib.rs"
        );
        assert!(
            lib.contains("\"r_wave4_corr_rev1\""),
            "successor_admits MODS missing r_wave4_corr_rev1"
        );
        assert!(
            lib.contains("\"| wave4-corr-rev-1 |\""),
            "successor_admits ROWS missing the lane row"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.rfind("## U-ledger").expect("U-ledger missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| wave4-corr-rev-1 |") || crate::successor_admits(last_row), /* Re-aim (wave4-r2-corr): the corrective's row lands at END after this one */
            "wave4-corr-rev-1 is not the U-ledger END row: {last_row:.60}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "lane=wave4-corr-rev-1",
            "BRANCH=rev/wave4-corr",
            "BASE=79b8b9ae",
            "VERDICT=",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        // This lane's own re-aim markers exist where asserts were
        // extended (r_contrib4 last-row admit).
        let contrib = read_anchor("kernel/tests/r01a-host/src/r_contrib4.rs");
        assert!(
            contrib.contains("Re-aim (wave4-corr-rev1)"),
            "contrib4 last-row admit lacks the re-aim marker"
        );
    }
}
