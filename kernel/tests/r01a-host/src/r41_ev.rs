//! Phase 41-ev (p41/ev-unmap) — the TCG unmap→re-claim consumer leg.
//!
//! The first in-tree `SYS_VIRTIO_DMA_UNMAP` consumer, discharging two
//! named bounds verbatim:
//!
//!   * 41-corr's TCG bound — at its census "zero in-tree
//!     `virtio_dma_unmap` callers — libveridian wrapper only; virtio-blk
//!     teardown delegates unmap+IOTLB to the broker revoke"; the TCG leg
//!     was a named carry for a lane that authors a consumer.
//!   * 39.2-corr's visibility bound — F-39-2-A's retention release
//!     (`dma_release_phys_range(m.hpa.0, m.len)` inside the UNMAP arm's
//!     single `CAP_SPACE`+`VIRTIO_DEVICES` hold) had no in-tree TCG
//!     visibility: no consumer ever reached the arm.
//!
//! The consumer is the vmm_smoke pt live leg's `vblk_ev_unmap_reclaim`
//! arc — issued between the live map and the queue arm so the binding's
//! downstream posture is unchanged: UNMAP of the mapped `(iova,len)`
//! retires the SLPT record + releases the frame retention + clears
//! `entry.window` in the one hold; the re-claim's `get_or_insert` then
//! admits the fresh record — the retire ran live, not just host-pinned.
//! The edge legs record the arm's other verdicts verbatim: a
//! never-mapped valid range answers `Ok` (`domain.mappings` exact-match
//! removal finds no record — idempotent, NOT a refusal) and a
//! zero-length range answers the typed `AddressOverflow` refusal — the
//! kernel's actual answers, never fabricated.
//!
//! OBSTRUCTION (recorded verbatim): the leg's text grew vmm_smoke.elf
//! 53→54 PT_LOAD pages — `stage_demand` 59 > the exact-fit declared
//! `stage_span 832..890` (58) → `[loader] staging demand 59 exceeds
//! declared span 832..890; denied`. The band is wedged shut at both
//! ends (the assistant stage tail's `limit:832` below; the console
//! objects at 890/891 above) and no ≥59-slot window remains below the
//! pool, so the declared span relocated to the root map's free top
//! `3888..3947` — the U.8-relocation precedent verbatim (whoever grows
//! an ELF's demand re-declares its span to real demand). Audit pins
//! re-aimed: the `stage_span:SlotSpan` needles and band tuples across
//! r26_2/r26_8/r27_3/r28_1/r29_5/fx_provision and the r29_5 stage-base
//! model list.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const WRAPPER: &str = "libveridian/src/syscalls.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PLAN: &str = "PLAN-PHASE41.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-ev.cmd.txt";
    const LOG_CELL: &str = "kernel/logs/r41-ev/ptvblk-ir1";

    // ── the wrapper + the consumer leg in source ──────────────────────

    /// `virtio_dma_unmap` exists at the cited line in libveridian —
    /// the wrapper the leg rides (frozen row 46, zero new ops).
    #[test]
    fn wrapper_at_cited_line() {
        let src = read_anchor(WRAPPER);
        let line = src
            .lines()
            .position(|l| l.contains("pub fn virtio_dma_unmap(cap_cptr: u64, iova: u64, len: u64)"))
            .expect("the virtio_dma_unmap wrapper is gone");
        // Re-aim (a-ulib-corr): the device_claim/virtio_setup_queue
        // widening comments shifted the wrapper +3 — the cited line is
        // now :538.
        // Re-aim (a-init-corr): the F-INIT-1-1 shared helper + refuse
        // legs shifted the wrapper +21 — the cited line is now :684. /* Re-aim (ipc-fase2): NB arms grew mod.rs — :684 */
        assert_eq!(
            line + 1,
            684, /* Re-aim (sweep-w16-census): virtio_dma_unmap wrapper at :684 */
            /* Re-aim (merge-w13-guest-oom union): ipc-fase4 grew syscalls.rs -- wrapper at :664 */ /* Re-aim (ipc-fase2) */
            "virtio_dma_unmap drifted off the cited line :684"
        );
    }

    /// The consumer leg's source shape: the unmap→re-claim arc on the
    /// live window plus both edge legs, in source order (the unmap call
    /// precedes the re-claim; the edge legs follow the arc).
    #[test]
    fn consumer_leg_source_probe() {
        let src = read_anchor(PT_LEG);
        for needle in [
            "fn vblk_ev_unmap_reclaim(handle: u64)",
            "virtio_dma_unmap(handle, PT_LIVE_VADDR, PT_LIVE_LEN)",
            "virtio_dma_map(handle, PT_LIVE_VADDR, PT_LIVE_LEN, PT_LIVE_PERMS)",
            "virtio_dma_unmap(handle, PT_EV_STALE_IOVA, PT_LIVE_LEN)",
            "virtio_dma_unmap(handle, PT_LIVE_VADDR, 0)",
            "pt vblk ev unmap",
            "pt vblk ev remap",
            "pt vblk ev unmap-stale",
            "pt vblk ev unmap-zero",
        ] {
            assert!(src.contains(needle), "the ev leg drifted: {needle}");
        }
        let unmap_at = src
            .find("virtio_dma_unmap(handle, PT_LIVE_VADDR, PT_LIVE_LEN)")
            .unwrap();
        let remap_at = src
            .find("virtio_dma_unmap(handle, PT_EV_STALE_IOVA, PT_LIVE_LEN)")
            .unwrap();
        assert!(
            unmap_at < remap_at,
            "the arc's unmap must precede its re-claim and edge legs"
        );
        // The leg rides the live leg's window — issued between the live
        // map and the queue arm inside `vblk_live`.
        let live = src
            .find("fn vblk_live(v: DdenvDevice)")
            .expect("vblk_live missing");
        let call = src.find("vblk_ev_unmap_reclaim(handle);").unwrap();
        let arm = src.find("pt vblk live armed").unwrap();
        assert!(
            live < call && call < arm,
            "the ev arc must sit between vblk_live's map and its arm"
        );
    }

    /// The 41-corr census re-aimed: three `virtio_dma_unmap(` call
    /// sites exist in the carrier (the arc + the two edge legs) — the
    /// "zero in-tree consumers" bound is discharged, not edited away.
    #[test]
    fn consumer_census_reaimed() {
        let src = read_anchor(PT_LEG);
        assert_eq!(
            src.matches("virtio_dma_unmap(").count(),
            3,
            "the ev leg's call-site census drifted — re-check the bound's discharge"
        );
    }

    // ── the anchor: UNMAP-success ordering in the kernel arm ──────────

    /// The arm's success path keeps the anchor order verbatim: the
    /// domain unmap + flush, then the retention release
    /// (`removed.hpa.0/.len`), then `clear_window_on_unmap` — the
    /// release + clear retire inside the same `VIRTIO_DEVICES` hold;
    /// every `return u64::MAX` failure arm precedes the release.
    #[test]
    fn unmap_success_ordering_source_probe() {
        let src = read_anchor(SYSCALL);
        let arm_at = src
            .find("SYS_VIRTIO_DMA_UNMAP")
            .expect("the UNMAP arm is gone");
        let arm = &src[arm_at..];
        let unmap = arm
            .find("unmap_domain_iova(")
            .expect("unmap_domain_iova drifted");
        let release = arm
            .find("space.dma_release_phys_range(m.hpa.0, m.len)")
            .expect("the retention release drifted");
        let clear = arm
            .find(".clear_window_on_unmap(iova, len)")
            .expect("clear_window_on_unmap drifted");
        assert!(
            unmap < release && release < clear,
            "the arm's retire order drifted: unmap {unmap} < release {release} < clear {clear}"
        );
        // Every `u64::MAX` failure arm inside the arm precedes the
        // release — a failed unmap never frees the frame retention.
        let first_fail = arm.find("return u64::MAX").expect("no failure arm");
        assert!(
            first_fail < release,
            "a failure arm must precede the retention release"
        );
    }

    // ── the committed TCG evidence ───────────────────────────────────

    /// The verbatim logs: every iteration carries the marker chain in
    /// order — live map → ev unmap ok → ev remap ok → unmap-stale ok →
    /// unmap-zero refused → live armed — and the cell's cmd.txt closes
    /// with `exit_status=0`.
    #[test]
    fn ev_markers_in_committed_log() {
        for iter in 1..=3 {
            let path = format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log");
            let log = read_anchor(&path);
            let mut cursor = 0usize;
            for needle in [
                "pt vblk live map iova=",
                "pt vblk ev unmap iova=0x40020000 ok",
                "pt vblk ev remap iova=0x40020000 ok",
                "pt vblk ev unmap-stale iova=0x40021000 ok",
                "pt vblk ev unmap-zero refused",
                "pt vblk live armed",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: marker missing: {needle}"));
                cursor += at + needle.len();
            }
        }
        let cmd = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        for needle in [
            "iter1_marker_chains=",
            "iter2_marker_chains=",
            "iter3_marker_chains=",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "the cell cmd.txt drifted: {needle}");
        }
    }

    // ── the staging-span relocation (the recorded obstruction) ────────

    /// The vmm staging window's relocated declared span + its 41-ev
    /// provenance line — the demand-growth contract's own mechanism.
    #[test]
    fn staging_span_relocation_probe() {
        let src = read_anchor(LOADER);
        // Re-aim (w4-bzimage-consumer): the consumer's staging demand
        // grew the band's exclusive limit to 3954 (vmm ELF + payload
        // info + authored frames); the relocation mechanism itself is
        // unchanged.
        assert!(
            src.contains("base: 3840,") && src.contains("limit: 4096," /* Re-aim (sweep-w16-census): stage_span limit -> 3989 */ /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) *//* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): stage_span 3964->3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-w12-virtio-net union): stage_span 3960->3964 -- net+pit-rtc union demand 76 */) /* Re-aim (merge-corr-w11-virtio-blk): stage_span 3956->3960 (+4 vblk legs) */ /* Re-aim (w9-native-halt-console): 3952 -> 3954 */ /* Re-aim (merge-corr-w11-hpet-ioapic): 3954 -> 3956 -- hpet/ioapic/insn staged slots */,
            "the vmm stage_span relocation drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L751): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            src.contains("41-ev:") && src.contains("SYS_VIRTIO_DMA_UNMAP consumer"),
            "the relocation's provenance comment drifted"
        );
    }

    // ── the carry dispositions + ledger row + sidecar ─────────────────

    /// Both bounds' discharge dispositions live verbatim in `## Carries`
    /// — appended at the table's END per P41-R7.
    #[test]
    fn carry_dispositions_verbatim() {
        let plan = read_anchor(PLAN);
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("carries missing")
            .split("## Ledger")
            .next()
            .expect("ledger missing");
        for needle in [
            "41-corr's TCG leg",
            "zero in-tree `SYS_VIRTIO_DMA_UNMAP` consumers",
            "Discharged at 41-ev",
            "39.2-corr's retention-release bound",
            "dma_release_phys_range",
            "vblk_ev_unmap_reclaim",
        ] {
            assert!(
                carries.contains(needle),
                "the carry disposition drifted: {needle}"
            );
        }
    }

    /// One `| 41-ev | ... | done |` row at the END of `## Ledger`, and
    /// the sidecar exists with the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r41-ev.cmd.txt sidecar is absent");
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "bounds_discharged",
            "marker_lines",
            "iterations",
            "staging_obstruction",
        ] {
            assert!(
                sidecar.contains(needle),
                "the sidecar field is absent: {needle}"
            );
        }
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41-ev |"))
            .expect("ledger missing the 41-ev row");
        assert!(
            row.contains("done") && row.contains("phase41 41-ev:"),
            "the 41-ev ledger row is incomplete: {row}"
        );
        // The row lands at the ledger's END — nothing follows it yet;
        // the next lane's row re-aims this tail set (the e5206a64
        // convention).
        let tail_after = ledger.split("| 41-ev |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            panic!("unexpected ledger row after 41-ev's: {row_id}");
        }
    }
}
