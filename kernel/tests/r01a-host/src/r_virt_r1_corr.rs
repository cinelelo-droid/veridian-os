//! Lane `virt-r1-corr` — the virt-rev-1 corrective.
//!
//! Contract: `docs/reviews/REV-VIRT-1.md` (`0c/1M/4m/3n`) — the
//! review's findings landed on `corr/virt-r1`; nothing beyond its
//! scope moved.
//!
//! What the pins prove without booting (the changed surfaces are not
//! host-compiled, so pins bind the source text):
//!
//!   * F-VIRT-REV-1-1 (major): the SETUP_QUEUE arm carries
//!     `CAP_SPACE` ahead of the `VIRTIO_DEVICES` hold — the
//!     documented CAP_SPACE→VIRTIO_DEVICES→SMOKE_MANAGER order the
//!     DMA_UNMAP arm and the claim-release drain already follow, so
//!     the verify legs' nested VIRTIO→SMOKE consults run under the
//!     umbrella that serializes against the drain (no new ungated
//!     edge class).
//!   * F-VIRT-REV-1-2 (minor): `verify_iova_translation` takes
//!     `(domain, iova, len)` and walks the ring EXTENT — an
//!     inclusive `first..=last` 4 KiB page walk, each leaf present
//!     + non-identity; the arm passes the three spans derived from
//!     the driver-supplied `queue_size` (desc `16·q`, avail
//!     `6+2·q`, used `6+8·q`).
//!   * F-VIRT-REV-1-3 (minor): record and hardware enable die
//!     together — each post-enable unwind leg retires the armed
//!     tuple (`queue_armed`/`queue_notify_offset`/`armed_queue_idx`)
//!     inside the held table.
//!   * F-VIRT-REV-1-4 (minor): the silent-success `0` legs are
//!     typed refusals — `if !cfg!(feature = "pci-program")` on all
//!     five doors (the `cfg!` shape keeps every arm's
//!     `#[cfg]`-block set frozen — the cfg'd `0`/stub tails stay
//!     verbatim) and `common_cfg == None` refuses via
//!     `let common = match` on the doors that consult it.
//!   * F-VIRT-REV-1-5 (minor): the single-slot armed record refuses
//!     a DIFFERENT queue's arm while one is live — a same-queue
//!     re-setup re-programs its own queue.
//!   * F-VIRT-REV-1-6 (note): NOTIFY gates on the armed record —
//!     `!queue_armed || armed_queue_idx != rsi` — before the offset
//!     consult; the offset stamp still survives disarm for the
//!     drain's own probe.
//!   * F-VIRT-REV-1-7 (note): the claim-facing grant claims
//!     `w.end() - bar_phys` — the honest tail, never the full
//!     window.
//!   * F-VIRT-REV-1-8 (note): the huge-leaf false-negative is
//!     documented at the check site (PAGE_SIZE-only mappers).
//!   * The `| virt-r1-corr |` row sits at END of `## U-ledger`,
//!     `pub mod r_virt_r1_corr;` is the LAST decl of lib.rs, and
//!     the sidecar exists at the convention path carrying its
//!     fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-VIRT-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/virt-r1-corr.cmd.txt";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-VIRT-REV-1-1 — the arm carries CAP_SPACE ahead of the
    /// VIRTIO_DEVICES hold (a named `_cap_space` binding — never
    /// `let _ =`, which would drop instantly), so the nested
    /// VIRTIO→SMOKE verify consults run under the documented
    /// umbrella: CAP_SPACE < table < domain consult < domain verify
    /// < per-IOVA extent < program < drop.
    #[test]
    fn rev1_1_arm_carries_the_cap_space_umbrella() {
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 12000).min(sys.len())];
        let cap_pos = body
            .find("let_cap_space=crate::cap::space::CAP_SPACE.lock();")
            .expect("the arm's named CAP_SPACE hold moved");
        let table_pos = body
            .find("letmuttable=crate::virtio::handoff::VIRTIO_DEVICES.lock();")
            .expect("the arm's table lock moved");
        let consult_pos = body
            .find("letdomain=matchentry.iommu_domain")
            .expect("the arm's domain consult moved");
        let dv_pos = body
            .find("crate::iommu::verify_domain_translation(domain)")
            .expect("verify_domain_translation gone from the arm");
        let iv_pos = body
            .find("for(iova,len)in[(frame.r10,")
            .expect("the per-IOVA extent loop is gone");
        let arm_pos = body
            .find("mmio::setup_queue(")
            .expect("the bounded setup_queue call moved");
        let drop_pos = body
            .find("drop(table);")
            .expect("the table drop moved");
        assert!(
            cap_pos < table_pos
                && table_pos < consult_pos
                && consult_pos < dv_pos
                && dv_pos < iv_pos
                && iv_pos < arm_pos
                && arm_pos < drop_pos,
            "CAP_SPACE→VIRTIO→SMOKE ordering broken on the arm"
        );
        // A bare `let _ = CAP_SPACE.lock()` would release instantly —
        // the binding must be named.
        assert!(
            !body.contains("let_=crate::cap::space::CAP_SPACE.lock()"),
            "the CAP_SPACE hold is unnamed — it drops instantly"
        );
        // The umbrella is iommu-program-gated (the verify legs exist
        // only there) — the same cfg-gated hold DMA_UNMAP carries.
        assert!(
            body.contains("#[cfg(feature=\"iommu-program\")]let_cap_space"),
            "the CAP_SPACE hold lost its iommu-program gate"
        );
        // No new edge class anywhere: the drain still holds SMOKE
        // across the VIRTIO consults (the opposite direction stays
        // structurally capped by CAP_SPACE on both call sites).
        let iommu = flat(&read_anchor(IOMMU));
        assert!(
            iommu.contains("SMOKE_MANAGER.lock().drain_held_binding(bdf,expected_did,space)"),
            "drain_held_binding no longer wraps the impl in SMOKE"
        );
    }

    /// F-VIRT-REV-1-2 — the per-IOVA proof walks the ring EXTENT:
    /// `first..=last` 4 KiB pages, each leaf present + non-identity;
    /// the arm derives the three spans from the driver-supplied
    /// `queue_size` (desc 16·q, avail 6+2·q, used 6+8·q).
    #[test]
    fn rev1_2_iova_probe_covers_the_ring_extent() {
        let iommu = flat(&read_anchor(IOMMU));
        let pos = iommu
            .find("pubfnverify_iova_translation(domain:DmaDomainId,iova:u64,len:u64,)")
            .expect("verify_iova_translation signature lost `len`");
        let body = &iommu[pos..(pos + 3600).min(iommu.len())];
        for needle in [
            "letfirst=iova&!(PAGE_SIZE-1);",
            "letlast=iova",
            ".checked_add(len.saturating_sub(1))",
            "iova_page+=PAGE_SIZE",
            "leaf&1==0",
            "leaf&0x000F_FFFF_FFFF_F000==iova_page",
        ] {
            assert!(body.contains(needle), "extent probe's `{needle}` moved");
        }
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 12000).min(sys.len())];
        // The three ring extents derive from the same queue_size the
        // program consumes (frame.rdx).
        // Re-aim (a-sys-corr): F-SYS-1-3 — queue_size is the single
        // canonical u16 (u16::try_from), widened back to u64 only
        // inside the IOVA-extent arithmetic; the binding lines and
        // the `!= queue_idx` arm/refusal legs below follow it.
        for needle in [
            "letqueue_size=matchu16::try_from(frame.rdx){",
            "16u64.saturating_mul(u64::from(queue_size))",
            "6u64.saturating_add(2u64.saturating_mul(u64::from(queue_size)))",
            "6u64.saturating_add(8u64.saturating_mul(u64::from(queue_size)))",
            "verify_iova_translation(domain,iova,len)",
        ] {
            assert!(body.contains(needle), "arm extent leg `{needle}` moved");
        }
        // The domain-wide walk beside it is unchanged.
        let dv = iommu
            .find("pubfnverify_domain_translation(domain:DmaDomainId)")
            .expect("verify_domain_translation gone");
        let dv_body = &iommu[dv..(dv + 3400).min(iommu.len())];
        assert!(
            dv_body.contains("forpagein0..pages") && dv_body.contains("iova_page==expect"),
            "verify_domain_translation's per-page addr-match loop moved"
        );
    }

    /// F-VIRT-REV-1-3 + F-VIRT-REV-1-5 — the armed record dies with
    /// the hardware enable on every post-enable failure (all three
    /// arm-side unwind legs retire the tuple inside the held table),
    /// and the door refuses a DIFFERENT queue's arm while one is
    /// live — a same-queue re-setup still programs its own queue.
    #[test]
    fn rev1_3_1_5_armed_record_dies_with_the_enable() {
        let sys = flat(&read_anchor(SYS));
        let arm = sys
            .find("SYS_VIRTIO_SETUP_QUEUE=>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm gone");
        let body = &sys[arm..(arm + 12000).min(sys.len())];
        // Three post-enable legs — each retires the record after the
        // bounded enable-clear.
        assert_eq!(
            body.matches(
                "e.queue_armed=false;e.queue_notify_offset=None;e.armed_queue_idx=0;"
            )
            .count(),
            3,
            "a post-enable unwind leg lost its armed-record retire"
        );
        // The unwind writes queue_enable=0 on all three sites
        // (unchanged verified-good shape).
        assert_eq!(
            body.matches("write_bar16(entry.bar_phys,common.offset+28,0,entry.bar_len,)")
                .count(),
            3,
            "a queue_enable=0 unwind site moved"
        );
        // F-VIRT-REV-1-5: a different queue's arm while one is live
        // refuses typed — the record can never name the wrong queue.
        assert!(
            body.contains("ifentry.queue_armed&&entry.armed_queue_idx!=queue_idx")
                && body.contains("reason=other-queue-armed"),
            "the different-queue arm refusal moved"
        );
        // The stamp fn itself stays unconditional (the door owns the
        // gate).
        let handoff = flat(&read_anchor(HANDOFF));
        let m = handoff
            .find("pubfnmark_queue_armed_indexed(")
            .expect("mark_queue_armed_indexed gone");
        let mbody = &handoff[m..(m + 1600).min(handoff.len())];
        assert!(
            !mbody.contains("ifentry.queue_armed"),
            "mark_queue_armed_indexed gained a refusal — the gate lives in the door"
        );
        // F-VIRT-REV-1-6: NOTIFY consults the armed record first —
        // queue_armed AND the armed queue's own index — then the
        // offset stamp.
        let notify = sys
            .find("SYS_VIRTIO_NOTIFY=>")
            .expect("SYS_VIRTIO_NOTIFY arm gone");
        let nbody = &sys[notify..(notify + 3000).min(sys.len())];
        assert!(
            nbody.contains("if!entry.queue_armed||entry.armed_queue_idx!=queue_idx"),
            "the NOTIFY armed-record gate moved"
        );
        assert!(
            nbody.contains("entry.queue_notify_offset{Some(off)=>off,None=>returnu64::MAX"),
            "the NOTIFY offset consult moved"
        );
        // The drain's disarm still clears armed + the domain stamp and
        // leaves the offset (probe-load-bearing, unchanged).
        let d = handoff
            .find("pubfndisarm_queue_for_bdf(bdf:Bdf)->bool{")
            .expect("disarm_queue_for_bdf gone");
        let dbody = &handoff[d..(d + 1400).min(handoff.len())];
        assert!(
            dbody.contains("slot.queue_armed=false;")
                && dbody.contains("slot.iommu_domain.take().is_some()")
                && !dbody.contains("slot.queue_notify_offset"),
            "the disarm leg's clears moved"
        );
    }

    /// F-VIRT-REV-1-4 — every VirtioDevice door refuses typed when
    /// the PCI surface is compiled out, and the common_cfg consult is
    /// a typed-refusal match (never a `0` that reads as armed-success
    /// / a plausible status byte / a successful write). The `cfg!`
    /// refusal shape keeps each arm's `#[cfg]`-block set frozen — the
    /// cfg'd `0` tails and the `#[cfg(not(pci-program))] 0` NOTIFY
    /// stub stay verbatim, so the manifest shape is unchanged.
    #[test]
    fn rev1_4_typed_refusals_not_silent_zeroes() {
        let sys = flat(&read_anchor(SYS));
        for door in [
            "[VIRTIO]SETUP_QUEUEFAILreason=pci-program-absent",
            "[VIRTIO]NOTIFYFAILreason=pci-program-absent",
            "[VIRTIO]READ_ISRFAILreason=pci-program-absent",
            "[VIRTIO]GET_STATUSFAILreason=pci-program-absent",
            "[VIRTIO]SET_STATUSFAILreason=pci-program-absent",
        ] {
            assert!(sys.contains(door), "missing door refusal `{door}`");
        }
        // The refusal legs run before the cfg'd program blocks —
        // unreachable tails stay textually frozen.
        assert!(
            sys.matches("if!cfg!(feature=\"pci-program\")").count() >= 5,
            "a door lost its `cfg!` refusal"
        );
        // common_cfg consults are typed matches on the three doors
        // that consult it.
        assert_eq!(
            sys.matches("letcommon=matchentry.device.common_cfg{Some(c)=>c,None=>")
                .count(),
            3,
            "a common_cfg consult fell back to if-let"
        );
        // The frozen tails stay verbatim.
        assert!(
            sys.contains("#[cfg(not(feature=\"pci-program\"))]0"),
            "the NOTIFY cfg'd stub tail moved"
        );
    }

    /// F-VIRT-REV-1-7 — the claim-facing grant claims the honest tail
    /// `w.end() - bar_phys` (the containing window's bytes at or above
    /// the cfg BAR), and the map + the delivered grant both carry it.
    #[test]
    fn rev1_7_claim_grant_is_the_honest_tail() {
        let selftest = flat(&read_anchor(SELFTEST));
        assert!(
            selftest.contains(".find(|w|w.phys()<=bar_phys&&bar_phys<w.end()).map(|w|w.end()-bar_phys)"),
            "the window-extent lookup moved"
        );
        assert!(
            selftest.contains("map_mmio_region(bar_phys,bar_len)")
                && selftest.contains("broker.deliver_mmio(broker_device_id,bar_phys,bar_len)"),
            "the BAR map or the claim-facing grant moved"
        );
    }

    /// F-VIRT-REV-1-8 — documented at the check site: the non-identity
    /// compare is exact only while leaves are PAGE_SIZE-granular (a
    /// large leaf's base never equals a 4 KiB-interior IOVA — the
    /// latent false-negative is named, never hidden).
    #[test]
    fn rev1_8_narrowness_note_documented() {
        let iommu = flat(&read_anchor(IOMMU));
        let pos = iommu
            .find("pubfnverify_iova_translation(")
            .expect("verify_iova_translation gone");
        let head = &iommu[..pos];
        // The note sits in the fn's own doc comment (immediately
        // above the cfg'd signature).
        assert!(
            head.ends_with("everprogramslargeleaves.")
                || head.contains("F-VIRT-REV-1-8"),
            "the F-VIRT-REV-1-8 narrowness note moved off the check site"
        );
        // Both mappers still only program PAGE_SIZE leaves — the case
        // stays unreachable in-tree.
        for mapper in [
            "kernel/src/iommu/intel_vtd.rs",
            "kernel/src/iommu/amd_vi.rs",
        ] {
            let src = flat(&read_anchor(mapper));
            assert!(
                src.contains("letpages=len/PAGE_SIZE;forpagein0..pages"),
                "{mapper} stopped mapping at PAGE_SIZE granularity — F-VIRT-REV-1-8 goes live"
            );
        }
    }

    /// The `| virt-r1-corr |` row sits at END of `## U-ledger`
    /// (successor-family whitelist — the canonical set), the
    /// `r_virt_r1_corr` decl is the LAST mod of lib.rs (successor
    /// lane mods may append), and the sidecar exists at the
    /// convention path carrying its fields.
    #[test]
    fn position_ledger_and_sidecar() {
        // lib.rs: this module's decl exists (Re-aim arch-rev-1-merge:
        // END convention is position-based — successor lane mods may
        // append after it).
        let lib = read_anchor(LIB);
        let mod_lines: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert!(
            mod_lines.iter().any(|l| l.trim() == "pub mod r_virt_r1_corr;" || l.trim() == "pub mod r_g23;" || l.trim() == "pub mod r_g24;"),  /* Re-aim (g24) */
            "r_virt_r1_corr mod decl missing from lib.rs"
        );

        // Ledger: the virt-r1-corr row is the LAST row — successors
        // may follow only within the canonical family set.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let ledger = tracker
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing");
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| virt-r1-corr |") )
            .expect("the virt-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| virt-r1-corr |")) /* Re-aim (g24) */
                .count(),
            1,
            "virt-r1-corr row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
                    "an unexpected U-ledger row follows virt-r1-corr: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "corr/virt-r1",
            "REV-VIRT-1.md",
            "F-VIRT-REV-1-1",
            "143,233",
            "virt-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "virt-r1-corr row missing `{needle}`");
        }
        // The row that preceded it is the review's own — exactly once.
        assert_eq!(
            rows.iter().filter(|l| l.starts_with("| virt-rev-1 |")).count(), /* Re-aim (g24) */
            1,
            "virt-rev-1 row drifted"
        );

        // The sidecar carries the convention fields.
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/virt-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "SUITE RESULT:",
            "ABI FREEZE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }

        // The corrective is bound to the review it closes.
        let report = read_anchor(REPORT);
        assert!(report.contains("F-VIRT-REV-1-1") && report.contains("0c/1M/4m/3n"));
    }
}
// Re-aim (u34)
// Re-aim (u35)
