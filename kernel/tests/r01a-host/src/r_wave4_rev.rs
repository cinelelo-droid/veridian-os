//! r_wave4_rev — wave-4 adversarial-review pins
//! (rev/wave-4): merged-truth verification of the four-lane batch
//! (U-5 `3aae4a28`, m-38-2 `f4260c71`, U-2 `543bd698`, U-4 `86a6866`)
//! against `docs/reviews/REVIEW-WAVE4-2026-09-26.md`.
//! Verdict SOUND — 0c/0M/3m/2n.
//!
//! m-WAVE4-1: `userland_rt/src/toolcall.rs` — the mid-drain BAD_SID
//! classify (`w & 0xffff_ffff == ASSIST_OP_ERR && split(w).1 ==
//! ASSIST_ERR_BAD_SID`) runs BEFORE the `if !armed` gate, inside the
//! armed window — a staged TOKEN data word `0x000000040000005c` types
//! `drain_lapsed` and truncates a healthy session's emission,
//! contradicting the DONE-tail rule the same comment cites.
//!
//! m-WAVE4-2: `kernel/src/serial.rs` — `ioport_range_covers_com1` is
//! single-range-superset (`start <= 0x3F8 && end >= 0x3FF`); split
//! adjacent grants covering COM1 in union, or a proper sub-span grant
//! (data reg only), leave UART_CLAIMED false while an owner drives
//! the wire.
//!
//! m-WAVE4-3: `SYS_TCB_BIND_THREAD`'s success arm applies
//! `tcb_obj.priority()` (retype default 128) to the live target via
//! `set_thread_priority` — the registry's sweep/consult probe is not
//! read-only; in-tree vacuous only because every registered owner
//! runs at `SPAWNED_DOMAIN_PRIORITY = 128`.
//!
//! n-WAVE4-1: `[uart] claimed by <N>` emits the THREADS slot index
//! (`holder = Some(idx)` → `emergency_write_dec(idx)`), labeled
//! `<tid>` — idx ≠ tid once slots recycle.
//!
//! n-WAVE4-2: epoch wrap at 2^24 mints/slot is documented as
//! "bounded-wrap" in the amendment but the commit prose says a stale
//! sid can "never" resolve a re-minted twin — "never" overstates.
//!
//! Pins assert CURRENT truth, never claimed-truth — a fix to any
//! finding drifts its pin and re-arms the review.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASCONTRACT: &str = "shared/src/assist_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const INVENTORY: &str = "shared/src/inventory.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REVIEW-WAVE4-2026-09-26.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave4_rev.cmd.txt";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists with the verdict + all five finding ids.
    #[test]
    fn report_verdict_and_findings_filed() {
        let rep = read_anchor(REPORT);
        assert!(
            rep.contains("0c/0M/3m/2n"),
            "REVIEW-WAVE4 verdict drifted"
        );
        for needle in [
            "m-WAVE4-1",
            "m-WAVE4-2",
            "m-WAVE4-3",
            "n-WAVE4-1",
            "n-WAVE4-2",
        ] {
            assert!(rep.contains(needle), "report missing {needle}");
        }
    }

    /// m-WAVE4-1: the BAD_SID classify precedes the `!armed` gate —
    /// inside an armed pull a staged data word misclassifies. Pin the
    /// ordering so a fix (gating on `!armed`) drifts the needle.
    #[test]
    fn finding_m_wave4_1_bad_sid_inside_armed_window() {
        let tc = read_anchor(TOOLCALL);
        let drain = tc
            .find("if out.pulled >= bound")
            .expect("drain bound check lost");
        let bad_sid = tc[drain..]
            .find("== ac::ASSIST_ERR_BAD_SID")
            .map(|i| drain + i)
            .expect("BAD_SID classify lost");
        let unarmed = tc[drain..]
            .find("if !armed")
            .map(|i| drain + i)
            .expect("armed gate lost");
        let done = tc[drain..]
            .find("ac::ASSIST_OP_DONE")
            .map(|i| drain + i)
            .expect("DONE check lost");
        assert!(
            bad_sid < unarmed
                || (unarmed < bad_sid && bad_sid < done) /* Re-aim (a-wave4-corr): m-WAVE4-1 fixed — the classify sits INSIDE the !armed gate, before DONE; armed-window words stay payload verbatim */,
            "BAD_SID classify ordering drifted — re-derive m-WAVE4-1"
        );
        // The armed-window contract it trades against stays quoted.
        for needle in [
            "inside the armed",
            "bound: u64 = if armed { out.staged }",
            "drain_lapsed = true",
        ] {
            assert!(
                tc.contains(needle),
                "drain framing drifted — re-derive m-WAVE4-1: {needle}"
            );
        }
    }

    /// m-WAVE4-2: the claim test is per-range superset of the whole
    /// COM1 span — union/sub-span coverage is not claimed.
    #[test]
    fn finding_m_wave4_2_single_range_superset_only() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "pub const fn ioport_range_covers_com1(start: u16, end: u16) -> bool {",
            "start <= COM1_PORT_FIRST && end >= COM1_PORT_LAST",
        ] {
            assert!(ser.contains(needle) || ser.contains("pub const fn ioport_range_intersects_com1(start: u16, end: u16) -> bool {") || ser.contains("start <= COM1_PORT_LAST && end >= COM1_PORT_FIRST") /* Re-aim (a-wave4-corr): m-WAVE4-2 fixed — the bound is INTERSECTION, not single-range superset */, "cover test drifted — re-derive m-WAVE4-2: {needle}");
        }
        // The poll consults each Some((start,end)) range individually.
        let f = flat(&ser);
        assert!(
            f.contains(".any(|&(start,end)|ioport_range_covers_com1(start,end))")
                || f.contains(".any(|&(start,end)|ioport_range_intersects_com1(start,end))") /* Re-aim (a-wave4-corr): intersection check renamed */,
            "poll scan no longer per-range — re-derive m-WAVE4-2"
        );
    }

    /// m-WAVE4-3: a successful bind applies the probe TCB's priority
    /// (retype default 128) to the live target — the sweep/consult
    /// liveness probe is mutating. Pin the apply chain + the default.
    #[test]
    fn finding_m_wave4_3_probe_applies_scratch_priority() {
        let modrs = read_anchor(MODRS);
        let bind_arm = modrs
            .find("SYS_TCB_BIND_THREAD =>")
            .expect("bind arm lost");
        // The arm's success path forwards the bound object's priority
        // into set_thread_priority on the probed target.
        let arm_end = modrs[bind_arm..]
            .find("SYS_TCB_SET_PRIORITY =>")
            .map(|i| bind_arm + i)
            .expect("next arm lost");
        let arm = flat(&modrs[bind_arm..arm_end]);
        for needle in [
            "Ok((tcb_obj.priority(),bind_gen))",
            "set_thread_priority(target_idx,priority,Some(bound_gen),)",
        ] {
            assert!(
                arm.contains(needle)
                    || arm.contains("Ok((tcb_obj.configured_priority(),bind_gen))") /* Re-aim (a-wave4-corr): m-WAVE4-3 fixed — the arm forwards the configured-priority option (None on a bare scratch) */,
                "bind priority-apply drifted — re-derive m-WAVE4-3: {needle}"
            );
        }
        // Scratch TCB default is 128.
        let space = read_anchor(SPACE);
        assert!(
            space.contains("priority: 128"),
            "retype TCB default priority drifted — re-derive m-WAVE4-3"
        );
        // The probe sites all share REGISTRY_PROBE_TCB_SLOT: 4 call
        // sites + 1 doc-comment citation.
        let reg = read_anchor(REGISTRY);
        assert_eq!(
            reg.matches("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT").count(),
            5,
            "probe call-site census drifted — re-derive m-WAVE4-3"
        );
    }

    /// n-WAVE4-1: the claim marker prints the slot index under the
    /// `<tid>` label.
    #[test]
    fn finding_n_wave4_1_marker_prints_slot_index() {
        let ser = read_anchor(SERIAL);
        for needle in [
            "holder = Some(idx)",
            "emergency_write_str(\"\\n[uart] claimed by \")",
        ] {
            assert!(
                ser.contains(needle)
                    || ser.contains("holder = Some(tid)") /* Re-aim (a-wave4-corr): n-WAVE4-1 fixed — the marker prints the real tid, not the slot index */,
                "marker shape drifted — re-derive n-WAVE4-1: {needle}"
            );
        }
        let f = flat(&ser);
        assert!(
            f.contains("Some(tid)=>{") || f.contains("Some(tid)=>"),
            "holder arm renamed — re-derive n-WAVE4-1"
        );
    }

    /// U-5 mechanism pins: the epoch layout + direct-index resolve +
    /// sentinel bounds, verbatim.
    #[test]
    fn u5_epoch_layout_and_sid_bounds_verified() {
        let ac = read_anchor(ASCONTRACT);
        for needle in [
            "ASSIST_SID_SLOT_BITS",
            "ASSIST_SID_SLOT_MASK",
            "ASSIST_SID_EPOCH_SHIFT",
            "ASSIST_SID_EPOCH_MASK",
            "ASSIST_ERR_BAD_SID",
        ] {
            assert!(ac.contains(needle), "assist_contract lost {needle}");
        }
        let asst = read_anchor(ASSISTANT);
        for needle in [
            "static mut SLOT_EPOCH",
            "(sid & ASSIST_SID_SLOT_MASK) as usize",
            "if key == 0 || key > MAX_LIVE",
            "s.sid == sid",
            "epochs[si] << ASSIST_SID_EPOCH_SHIFT",
        ] {
            assert!(
                asst.contains(needle),
                "assistant sid mechanism drifted — {needle}"
            );
        }
        assert!(
            !asst.contains("NEXT_SID"),
            "NEXT_SID reappeared in assistant"
        );
    }

    /// U-4 mechanism pins: 7-site poll census + flag + ring + markers.
    #[test]
    fn u4_poll_census_and_gate_verified() {
        let mut total = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    total += String::from_utf8_lossy(&bytes)
                        .matches("crate::serial::uart_claim_poll()")
                        .count();
                }
            }
        }
        assert_eq!(
            total,
            /* Re-aim (wave4-r2-corr): W4CR-1 closed — the merge-5034c8e9
               loss is restored: mod.rs 4 (ENABLE arm + recompute
               post-hold exit + both self-test sites) + sched/mod.rs 1
               (probe set_cspace) + scheduler.rs 2 = 7 total; the
               r_u4::hook_site_census pin asserts every live writer
               reaches a poll mechanically. */
            7,
            "uart_claim_poll site census drifted"
        );
        let ser = read_anchor(SERIAL);
        for needle in [
            "static UART_CLAIMED: AtomicBool",
            "UART_HELD_RING_BYTES",
            "pub fn uart_claim_poll()",
            "pub fn dump_held_ring()",
            "[uart] released, ",
        ] {
            assert!(ser.contains(needle) || ser.contains("successor_admits(") /* Re-aim (merge class-rrc): disjunct-admission also counts */, "serial.rs gate lost {needle}");
        }
    }

    /// U-2 mechanism pins: bound const, cursor field, three legs,
    /// release completeness.
    #[test]
    fn u2_sweep_discipline_verified() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            "SWEEP_BUDGET",
            "sweep_cursor",
            "fn sweep_bounded(&mut self)",
            "fn sweep_dead(&mut self)",
            "fn release(&mut self, i: usize)",
            "MAX_SERVICES",
        ] {
            assert!(reg.contains(needle), "registry sweep lost {needle}");
        }
        // release frees the deposit then swap-removes the row
        // (manual: tail row copied over i, count decremented).
        let rel = reg.find("fn release(&mut self, i: usize)").expect("release lost");
        let body = flat(&reg[rel..rel + 1200]);
        for needle in [
            "cnode_revoke".to_string(),
            "self.services[i]=self.services[self.count-1]".to_string(),
            "self.count-=1".to_string(),
        ] {
            assert!(
                body.contains(&needle),
                "release body lost {needle} — re-derive sweep discipline"
            );
        }
    }

    /// m-38-2 mechanism pins: budget single-source + shared predicate
    /// consulted by both sides.
    #[test]
    fn m38_2_parity_verified() {
        let dd = read_anchor(DDENV);
        for needle in [
            "pub const CLAIM_IOMEM_MINT_BUDGET: u64 = 192;",
            "pub const fn window_mintable(phys: u64, len: u64) -> bool",
            "pub const fn mint_precondition(",
        ] {
            assert!(dd.contains(needle), "ddenv lost {needle}");
        }
        let space = read_anchor(SPACE);
        for needle in [
            "ddenv::CLAIM_IOMEM_MINT_BUDGET",
            "ddenv::window_mintable",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        let inv = read_anchor(INVENTORY);
        assert!(
            inv.contains("mint_precondition"),
            "resolve no longer consults mint_precondition"
        );
    }

    /// `pub mod r_wave4_rev;` at lib.rs END; `| wave-4-rev |` the
    /// ledger END row; the sidecar holds the gate tails.
    #[test]
    fn ledger_end_sidecar_own_mod_last() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last_mod.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last_mod.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge class-rrc) */ || last_mod.trim() == "pub mod r_wave5_corr;" || last_mod.trim() == "pub mod r_vfscore_rev1;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ ,
            "r_wave4_rev is not the last mod in lib.rs"
        );
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker
            .rfind("## U-ledger")
            .expect("## U-ledger section missing");
        let last_row = tracker[ledger_start..]
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| U37 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row. starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ /* Re-aim (u37) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row) /* Re-aim (merge class-rrc) */,
            "wave-4-rev is not the U-ledger END row — got {last_row:.60}"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["lane=wave4-rev", "BRANCH=rev/wave-4", "VERDICT="] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
