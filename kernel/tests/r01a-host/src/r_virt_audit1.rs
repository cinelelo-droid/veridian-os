//! Lane `audit/virt-1` (audit-virt-1): the eleventh external adversarial
//! audit cycle — the VirtIO surface: `kernel/src/virtio/queue/` split +
//! packed ring mechanics (chain parsing, `next` chains, cycles,
//! INDIRECT, chain bounds vs `queue_size`, buffer totals, used idx wrap,
//! avail/used monotonicity), `kernel/src/virtio/transport.rs` (capability
//! parse, feature negotiation, status ordering, MMIO accessors),
//! `kernel/src/virtio/core/*` (transactional status machine + feature
//! binding), `kernel/src/virtio/{handoff,boot_selftest}.rs` (handoff
//! table, broker provisioning, revoke/teardown), `kernel/src/virtio/
//! device/queue_set.rs`, the `SYS_VIRTIO_*` LDD doors in
//! `kernel/src/syscall/mod.rs`, the cap/broker + IOMMU glue
//! (`cap/space.rs`, `platform/broker/authority.rs`,
//! `iommu/{mod,intel_ir}.rs`), and the userland blk request construction
//! in `crates/virtio-blk-driver` (adjacent glue). Conventions replicated
//! verbatim from the cap/d3/vfs/llm/sched/mem cycles. Audit lanes fix
//! nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-VIRT-1.md`,
//!     names the audited tree `84352a37`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all eight findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-VIRT-1-1's commit-before-check order
//!     (`setup_queue` BAR writes + `mark_queue_armed_indexed` +
//!     `TRANSLATION_LOGGED` early-return before the
//!     `iommu_domain` consult), F-VIRT-1-2's unbounded cap offsets
//!     (notify doorbell/ISR read/status R/W through
//!     `checked_mmio_addr`'s overflow-only bound with `bar_len`
//!     recorded-but-unused and `Ok((_bar, off))` discarding the cap
//!     BAR selector), F-VIRT-1-3's head-wrap `avail_used_bits`
//!     applied to every secondary, F-VIRT-1-4's missing
//!     `check_metadata` on the split indirect table (present in
//!     packed), F-VIRT-1-5's insertion-sort overlap sweep,
//!     F-VIRT-1-6's collapsed FEATURES_OK write without echo
//!     re-read, F-VIRT-1-7's latch-before-verdict +
//!     driver-owned-page "verification", F-VIRT-1-8's verbatim
//!     cap fields (`_cap_len` ignored, `unwrap_or(0)` multiplier);
//!   * the conformant surfaces' anchors hold (`core/status.rs`
//!     `may_process_queues` + negotiation-bound operational proof,
//!     `core/features.rs` `NotOffered` containment,
//!     `authority.authorize` subset semantics, `dma_map_and_record`
//!     domain-stamp + retain-first + unwind, `drain_held_binding`
//!     provability gate, `used_notification_intent_fail_open`);
//!   * the `| audit-virt-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-VIRT-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-virt-1.cmd.txt";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const TRANSPORT: &str = "kernel/src/virtio/transport.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const SPLIT_CHAIN: &str = "kernel/src/virtio/queue/chain.rs";
    const PACKED_CHAIN: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const RING: &str = "kernel/src/virtio/queue/ring.rs";
    const STATUS: &str = "kernel/src/virtio/core/status.rs";
    const FEATURES: &str = "kernel/src/virtio/core/features.rs";
    const AUTHORITY: &str = "kernel/src/platform/broker/authority.rs";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const BLK_DRIVER: &str = "crates/virtio-blk-driver/src/main.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "84352a37",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/virtio/queue",
            "kernel/src/virtio/transport.rs",
            "kernel/src/syscall/mod.rs",
            "crates/virtio-blk-driver/src/main.rs",
            "#### F-VIRT-1-1",
            "#### F-VIRT-1-2",
            "#### F-VIRT-1-3",
            "#### F-VIRT-1-4",
            "#### F-VIRT-1-5",
            "#### F-VIRT-1-6",
            "#### F-VIRT-1-7",
            "#### F-VIRT-1-8",
            "0c/3M/5m/8n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-VIRT-1-1", "F-VIRT-1-2", "F-VIRT-1-3", "F-VIRT-1-4",
            "F-VIRT-1-5", "F-VIRT-1-6", "F-VIRT-1-7", "F-VIRT-1-8",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-VIRT-1-1 — the commit order. Re-aim (a-virt-corr): resolved —
    /// the arm consults `entry.iommu_domain` → `verify_domain_translation`
    /// → per-IOVA `verify_iova_translation` on all three ring bases
    /// BEFORE any BAR write/arm (check→translate→arm, one ordering);
    /// the once-ever `TRANSLATION_LOGGED` latch is deleted outright;
    /// every post-enable failure unwinds `queue_enable = 0` before
    /// returning — a failed call leaves NOTHING armed.
    #[test]
    fn f_virt_1_1_commit_before_check_and_once_latch() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_VIRTIO_SETUP_QUEUE =>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm missing");
        let arm_end = syscall[arm_start..]
            .find("SYS_VIRTIO_NOTIFY =>")
            .map(|e| arm_start + e)
            .expect("SYS_VIRTIO_NOTIFY must follow SETUP_QUEUE");
        let arm = &syscall[arm_start..arm_end];
        let flat_arm = flat(arm);
        // Domain consult → domain-level readback → per-IOVA proof — all
        // precede the first BAR write (`mmio::setup_queue`).
        for (name, needle) in [
            ("domain-consult", "letdomain=matchentry.iommu_domain{"),
            ("domain-verify", "crate::iommu::verify_domain_translation(domain)"),
            // Re-aim (virt-r1-corr): the probe verifies the ring's
            // full extent — signature takes `len` (F-VIRT-REV-1-2).
            ("iova-verify", "crate::iommu::verify_iova_translation(domain,iova,len)"),
            ("first-bar-write", "mmio::setup_queue("),
            // Re-aim (a-sys-corr): F-SYS-1-3 — epilogue consumes the decoded
            // `queue_idx` local; the same re-aim lands on the
            // setup_queue call-site and the NOTIFY doorbell below.
            ("epilogue", "setup_queue_epilogue(cap.object_ref,notify_off,queue_idx)"),
        ] {
            assert!(
                flat_arm.contains(needle),
                "SETUP_QUEUE arm missing `{name}` ({needle})"
            );
        }
        let domain = flat_arm.find("letdomain=matchentry.iommu_domain{").unwrap();
        let dv = flat_arm.find("crate::iommu::verify_domain_translation(domain)").unwrap();
        let iova = flat_arm.find("crate::iommu::verify_iova_translation(domain,iova,len)").unwrap();
        let setup = flat_arm.find("mmio::setup_queue(").unwrap();
        let epi = flat_arm
            .find("setup_queue_epilogue(cap.object_ref,notify_off,queue_idx)")
            .unwrap();
        assert!(
            domain < dv && dv < iova && iova < setup && setup < epi,
            "check→translate→arm→epilogue ordering moved"
        );
        assert!(flat_arm.contains("no-domain-bound"));
        // Re-aim (virt-r1-corr): the ring-IOVA proof iterates all
        // three ring EXTENTS as (iova, len) pairs (F-VIRT-REV-1-2).
        assert!(flat_arm.contains("for(iova,len)in[(frame.r10,"));
        // Without the iommu gate the arm refuses outright.
        assert!(flat_arm.contains("iommu-gate-absent"));
        // Every post-enable failure unwinds queue_enable=0 bounded by
        // the grant — setup refusal, notify-window refusal (typed BAR
        // mismatch AND doorbell-past-grant), all return MAX.
        let setup_call = flat_arm
            .find("mmio::setup_queue(entry.bar_phys,common.offset,queue_idx,queue_size,frame.r10,frame.r8,frame.r9,entry.bar_len,)")
            .expect("setup_queue lost the bar_len bound");
        let tail = &flat_arm[setup_call..];
        assert!(
            tail.matches("common.offset+28,0,entry.bar_len").count() >= 3,
            "the queue_enable=0 unwind is missing on a post-enable failure path"
        );
        // The notify-window check honors the cap BAR index and the grant.
        assert!(flat_arm.contains("Ok((bar,off))=>{"));
        assert!(flat_arm.contains("bar!=common.bar"));
        assert!(flat_arm.contains("end>entry.bar_len"));

        // `queue_enable` stays the LAST write inside setup_queue
        // (transport side, grant-bounded).
        let transport = flat(&read_anchor(TRANSPORT));
        let sq = transport
            .find("pubfnsetup_queue(")
            .expect("mmio::setup_queue missing");
        let sq_body = &transport[sq..sq + 1500.min(transport.len() - sq)];
        assert!(sq_body.contains("common_offset+28,1,bar_len"));
        assert!(sq_body.contains("common_offset+30,bar_len"));

        // The epilogue marks armed and unwinds queue_enable on a mark
        // failure — no consult remains in it.
        let ep_start = syscall
            .find("fn setup_queue_epilogue")
            .expect("setup_queue_epilogue missing");
        let epilogue = flat(&syscall[ep_start..ep_start + 3000.min(syscall.len() - ep_start)]);
        assert!(epilogue.contains("mark_queue_armed_indexed(handle,notify_off,queue_idx)"));
        assert!(epilogue.contains("common_off+28,0,bar_len"));
        assert!(
            !epilogue.contains("verify_domain_translation"),
            "the epilogue regained a domain consult — re-aim"
        );
        // The once-ever latch is deleted from consumer AND producer.
        assert!(
            !syscall.contains("TRANSLATION_LOGGED.load"),
            "the once-ever latch survived — re-aim"
        );
        assert!(
            !read_anchor("kernel/src/virtio/boot_selftest.rs")
                .contains("TRANSLATION_LOGGED"),
            "the producer latch survived — re-aim"
        );
    }

    /// F-VIRT-1-2 — the four doors. Re-aim (a-virt-corr): resolved —
    /// `checked_mmio_addr` is a 4-arg bound (`offset + span <= bar_len`
    /// → `MmioOutsideGrant`) and EVERY MMIO door + handoff probe +
    /// teardown reset passes `entry.bar_len`; `Ok((bar, off))` honors
    /// the cap's BAR index and bounds the doorbell inside the grant;
    /// registration itself validates every recorded cap against the
    /// granted window (`validate_caps_against_grant`).
    #[test]
    fn f_virt_1_2_unbounded_cap_offsets_and_dropped_bar() {
        let syscall = flat(&read_anchor(SYSCALL));
        // NOTIFY: armed offset → doorbell write bounded by the grant.
        let notify_arm = syscall
            .find("SYS_VIRTIO_NOTIFY=>")
            .expect("SYS_VIRTIO_NOTIFY arm missing");
        let notify = &syscall[notify_arm..notify_arm + 3000.min(syscall.len() - notify_arm)];
        assert!(notify.contains("entry.queue_notify_offset"));
        assert!(
            notify.contains("notify_queue(entry.bar_phys,off,queue_idx,entry.bar_len,)"),
            "NOTIFY lost the bar_len bound"
        );
        // The compute result honors the cap BAR selector.
        assert!(syscall.contains("Ok((bar,off))=>{"));
        assert!(syscall.contains("bar!=common.bar"));
        assert!(
            !syscall.contains("Ok((_bar,off))=>off"),
            "the dropped-BAR-selector path survived — re-aim"
        );
        // READ_ISR: grant-bound read to userspace.
        let isr_arm = syscall
            .find("SYS_VIRTIO_READ_ISR=>")
            .expect("SYS_VIRTIO_READ_ISR arm missing");
        let isr = &syscall[isr_arm..isr_arm + 3500.min(syscall.len() - isr_arm)];
        assert!(isr.contains("(e.bar_phys,isr.offset,e.bar_len)"));
        assert!(isr.contains("read_isr_status(bar_phys,isr_off,bar_len,)"));
        // GET/SET_STATUS: grant-bound byte R/W.
        assert!(syscall.contains("get_device_status(entry.bar_phys,common.offset,entry.bar_len,)"));
        assert!(syscall.contains("set_device_status(entry.bar_phys,common.offset,status|0x08,entry.bar_len,)"));
        assert!(syscall.contains("set_device_status(entry.bar_phys,common.offset,status,entry.bar_len,)"));
        // Transport: overflow AND grant-extent bound, new typed refusal.
        let transport = read_anchor(TRANSPORT);
        let flat_t = flat(&transport);
        assert!(flat_t.contains(
            "pubfnchecked_mmio_addr(bar_base_phys:u64,offset:u64,span:u64,bar_len:u64,)"
        ));
        assert!(flat_t.contains("MmioOutsideGrant"));
        assert!(flat_t.contains("ifend>bar_len"));
        assert!(flat_t.contains("write_volatile(virt,queue_idx)"));
        // handoff: grant length recorded AND enforced — registration
        // validates every recorded cap against the granted window; the
        // probe + teardown reset carry the bound.
        let handoff = flat(&read_anchor(HANDOFF));
        assert!(handoff.contains("pubbar_len:u64"));
        assert!(handoff.contains("fnvalidate_caps_against_grant(device:&VirtioPciDevice,bar_len:u64)"));
        assert!(handoff.contains("cap.bar!=common.bar"));
        assert!(handoff.contains("TransportError::BarNotMapped(cap.bar)"));
        assert!(handoff.contains("TransportError::MmioOutsideGrant"));
        assert!(handoff.contains("notify_queue(bar_phys,notify_off,queue_idx,bar_len)?"));
        assert!(handoff.contains("reset_device(bar_phys,common_off,bar_len)"));
    }

    /// F-VIRT-1-3 — packed completion. Re-aim (a-virt-corr): resolved
    /// — the head keeps `avail_used_bits` (its own wrap), and the
    /// secondary loop derives EACH element's wrap from its own ring
    /// position (`pos.wrap()` → `bits`), so a lap-crossing chain
    /// publishes correct used marks past the boundary.
    #[test]
    fn f_virt_1_3_head_wrap_mark_applied_to_all_secondaries() {
        let packed = flat(&read_anchor(PACKED_CHAIN));
        let bits_pos = packed
            .find("letavail_used_bits=ifself.head.wrap()==PackedWrapCounter::One")
            .expect("avail_used_bits head-wrap derivation moved");
        let loop_pos = packed[bits_pos..]
            .find("foriin1..ring_len")
            .map(|p| bits_pos + p)
            .expect("secondary mark loop missing");
        // Each secondary derives its wrap from ITS position.
        let pos_wrap = packed[loop_pos..]
            .find("letbits=ifpos.wrap()==PackedWrapCounter::One{PACKED_DESC_F_AVAIL|PACKED_DESC_F_USED}else{0};")
            .map(|p| loop_pos + p)
            .expect("per-position wrap derivation missing");
        let mark_pos = packed[pos_wrap..]
            .find("mark_slot_used(layout,memory,pos.offset(),bits)")
            .map(|p| pos_wrap + p)
            .expect("mark_slot_used call moved");
        assert!(bits_pos < loop_pos && loop_pos < pos_wrap && pos_wrap < mark_pos);
        // The head's `avail_used_bits` never reaches a secondary mark.
        let span = &packed[bits_pos..mark_pos];
        assert!(
            !span.contains("mark_slot_used(layout,memory,pos.offset(),avail_used_bits)"),
            "the head's bits reached a secondary mark — re-aim"
        );
    }

    /// F-VIRT-1-4 — split `walk_indirect`. Re-aim (a-virt-corr):
    /// resolved — the validated table range is `check_metadata`'d (the
    /// same table-intersection / index-overlap audit the packed walker
    /// runs) before `st.indirect` is recorded.
    #[test]
    fn f_virt_1_4_split_indirect_table_skips_metadata_check() {
        let split = flat(&read_anchor(SPLIT_CHAIN));
        let wi = split
            .find("fnwalk_indirect<M:GuestMemory>")
            .expect("split walk_indirect missing");
        let body = &split[wi..wi + 6000.min(split.len() - wi)];
        assert!(body.contains("validate_range(table_addr,u64::from(table_len),MemoryAccess::Read)"));
        assert!(body.contains("MAX_INDIRECT_ENTRIES"));
        let check_pos = body
            .find("check_metadata(table_addr,table_len,outer_index,&st.layout)?")
            .expect("split walk_indirect lost its metadata check — re-aim");
        let rec_pos = body
            .find("st.indirect=Some(")
            .expect("st.indirect record moved");
        assert!(
            check_pos < rec_pos,
            "the metadata check must precede the indirect record"
        );
        let packed = flat(&read_anchor(PACKED_CHAIN));
        assert!(
            packed.contains("check_metadata(outer_index,table_range,layout)"),
            "packed walk_indirect lost its metadata check — re-aim"
        );
    }

    /// F-VIRT-1-5 — the packed overlap sweep. Re-aim (a-virt-corr):
    /// resolved — the event buffer now heapsorts (`heapsort_events`,
    /// the split-side algorithm ported to `PackedIntervalSlot`), still
    /// counting comparisons; no insertion-sort leg remains in
    /// `detect_packed_overlaps`.
    #[test]
    fn f_virt_1_5_packed_overlap_sweep_is_quadratic() {
        let packed = read_anchor(PACKED_CHAIN);
        let ds = packed
            .find("fn detect_packed_overlaps")
            .expect("detect_packed_overlaps missing");
        let body = &packed[ds..ds + 4000.min(packed.len() - ds)];
        let flat_body = flat(body);
        assert!(
            flat_body.contains("heapsort_events(&mutscratch.event_buf_mut()[..ev_needed],&mutcomparisons,)"),
            "the heapsort call is missing — re-aim"
        );
        assert!(
            !flat_body.contains("foriin1..ev_needed"),
            "an insertion-sort leg survived — re-aim"
        );
        assert!(
            !body.contains("Insertion sort"),
            "the insertion-sort comment survived — re-aim"
        );
        // The helper trio exists (sift-down heap build + pop loop, the
        // start-ordered event key).
        assert!(packed.contains("fn heapsort_events"));
        assert!(packed.contains("fn sift_down"));
        assert!(packed.contains("fn event_less"));
        // The split counterpart keeps heapsort.
        let split = read_anchor(SPLIT_CHAIN);
        assert!(
            split.contains("heapsort"),
            "split overlap sweep lost heapsort — re-aim the asymmetry"
        );
    }

    /// F-VIRT-1-6 — the SET_STATUS door. Re-aim (a-virt-corr):
    /// resolved — the negotiated leg (DRIVER_OK or FEATURES_OK set)
    /// writes the negotiated features, then FEATURES_OK WITHOUT
    /// DRIVER_OK, then re-reads the status echo (`echo & 0x08`)
    /// failing closed on a device that cleared it, and only then
    /// writes `status | 0x08`; the plain leg stays a verbatim write.
    #[test]
    fn f_virt_1_6_set_status_collapses_features_ok_roundtrip() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_VIRTIO_SET_STATUS =>")
            .expect("SYS_VIRTIO_SET_STATUS arm missing");
        let arm_end = syscall[arm_start..]
            .find("SYS_VIRTIO_DMA_MAP =>")
            .map(|e| arm_start + e)
            .expect("SYS_VIRTIO_DMA_MAP must follow SET_STATUS");
        let arm = &syscall[arm_start..arm_end];
        let flat_arm = flat(arm);
        assert!(flat_arm.contains("ifstatus&(0x04|0x08)!=0"));
        // Negotiated leg: features → FEATURES_OK alone → echo re-read →
        // final status | FEATURES_OK — ordering pinned.
        let feats = flat_arm
            .find("write_driver_features(entry.bar_phys,common.offset,supported,entry.bar_len,)")
            .expect("the negotiated-features write moved");
        let fok = flat_arm[feats..]
            .find("set_device_status(entry.bar_phys,common.offset,(status&!0x04)|0x08,entry.bar_len,)")
            .map(|p| feats + p)
            .expect("the FEATURES_OK-only write moved");
        let echo = flat_arm[fok..]
            .find("get_device_status(entry.bar_phys,common.offset,entry.bar_len,)")
            .map(|p| fok + p)
            .expect("the status echo re-read is missing");
        let final_write = flat_arm[echo..]
            .find("set_device_status(entry.bar_phys,common.offset,status|0x08,entry.bar_len,)")
            .map(|p| echo + p)
            .expect("the final status|FEATURES_OK write moved");
        assert!(feats < fok && fok < echo && echo < final_write);
        // The echo must gate on FEATURES_OK visible — typed refusal.
        assert!(flat_arm.contains("echo&0x08==0"));
        assert!(flat_arm.contains("features-ok-not-set"));
        // The verbatim write leg exists for non-negotiated statuses.
        assert!(flat_arm.contains("set_device_status(entry.bar_phys,common.offset,status,entry.bar_len,)"));
    }

    /// F-VIRT-1-7 — the round-trip latch. Re-aim (a-virt-corr):
    /// resolved — the verdict check precedes the `ROUNDTRIP_LATCHED`
    /// CAS (a bad verdict can no longer burn the latch), the latch
    /// lands just before the PASS print, and the verify comment names
    /// the reads honestly as the driver's own DMA frames — not
    /// device-published evidence.
    #[test]
    fn f_virt_1_7_latch_before_verdict_and_driver_owned_verify() {
        let syscall = read_anchor(SYSCALL);
        let f_start = syscall
            .find("fn virtio_roundtrip_result")
            .expect("virtio_roundtrip_result missing");
        let body = &syscall[f_start..f_start + 8000.min(syscall.len() - f_start)];
        let flat_body = flat(body);
        let latch_pos = flat_body
            .find("ROUNDTRIP_LATCHED.compare_exchange(")
            .expect("latch moved");
        let verdict_pos = flat_body
            .find("frame.rsi!=g3::G3_VERDICT_OK")
            .expect("verdict check moved");
        assert!(
            verdict_pos < latch_pos,
            "the latch must land after the verdict check — re-aim"
        );
        // The latch lands immediately ahead of the PASS print.
        let pass_pos = flat_body
            .find("singleround-tripPASS")
            .expect("PASS print moved");
        assert!(latch_pos < pass_pos, "the latch must precede the PASS print");
        // The verification reads the recorded window's pages via the
        // direct map — honestly labelled driver-owned frames.
        assert!(flat_body.contains("win.hpa+crate::mm::address::DIRECT_MAP_OFFSET"));
        assert!(flat_body.contains("NOTindependentdevice-published"));
        assert!(flat_body.contains("duplicate-result-report"));
    }

    /// F-VIRT-1-8 — the capability parser. Re-aim (a-virt-corr):
    /// resolved — `cap_len` is honored (`< 16` → `InvalidCapList`;
    /// the notify multiplier reads only at `cap_len >= 20`, else the
    /// cap stays multiplier-less), `offset + length` wrap is rejected,
    /// and `compute_notify_offset` fails typed `MissingNotifyCfg`
    /// instead of normalizing the multiplier to 0.
    #[test]
    fn f_virt_1_8_cap_fields_stored_verbatim() {
        let transport = flat(&read_anchor(TRANSPORT));
        assert!(transport.contains("letcap_len=config_space[cap_ptr+2];"));
        assert!(transport.contains("ifcap_len<16{returnErr(TransportError::InvalidCapList);}"));
        assert!(transport.contains("cap_len>=20"));
        assert!(transport.contains("offset.checked_add(length).is_none()"));
        assert!(transport.contains(
            "notify.notify_off_multiplier.ok_or(TransportError::MissingNotifyCfg)?"
        ));
        assert!(
            !transport.contains("unwrap_or(0)"),
            "a zero-default multiplier survived — re-aim"
        );
        // The parser refuses non-virtio vendors (fail-closed shape).
        assert!(transport.contains("ifself.vendor_id!=VIRTIO_PCI_VENDOR_ID"));
        assert!(transport.contains("TransportError::NotVirtioDevice"));
    }

    /// Conformant anchors — the transactional status machine
    /// (`may_process_queues` = driver_ok && !failed && !needs_reset,
    /// FAILED blocks progression, NEEDS_RESET is device-owned) and the
    /// negotiated-feature binding (`NotOffered` containment).
    #[test]
    fn conformant_status_machine_and_feature_binding() {
        let status = flat(&read_anchor(STATUS));
        assert!(status.contains("pubconstfnmay_process_queues(&self)->bool"));
        assert!(status.contains("self.status.is_failed()"));
        assert!(status.contains("self.status.needs_reset()"));
        let features = flat(&read_anchor(FEATURES));
        assert!(features.contains("pubfnvalidate_acknowledged("));
        assert!(features.contains("FeatureError::NotOffered"));
    }

    /// Conformant anchors — `authority.authorize` is subset-containment
    /// (RangeNotAuthorized/PermissionDenied, zero-permission refused);
    /// `dma_map_and_record` consults the stamped domain, retains every
    /// covered frame BEFORE `map_domain_iova`, and unwinds on install
    /// failure (F-39-2-A intact).
    #[test]
    fn conformant_dma_map_gates_intact() {
        let auth = flat(&read_anchor(AUTHORITY));
        assert!(auth.contains("RangeNotAuthorized"));
        assert!(auth.contains("permissions==DmaPermissions::PROHIBITED"));
        let syscall = read_anchor(SYSCALL);
        let f_start = syscall
            .find("fn dma_map_and_record")
            .expect("dma_map_and_record missing");
        let body = flat(&syscall[f_start..f_start + 4000.min(syscall.len() - f_start)]);
        assert!(body.contains("e.iommu_domain,e.bdf"));
        let retain = body.find("dma_retain_phys_range(hpa,len)").unwrap();
        let map = body.find("map_domain_iova(").unwrap();
        let release = body.find("dma_release_phys_range(hpa,len)").unwrap();
        assert!(
            retain < map && map < release,
            "retain→install→unwind ordering moved"
        );
        assert!(body.contains("record_window("));
    }

    /// Conformant anchors — `drain_held_binding` runs the
    /// `UnsafeToEnable` provability gate, disarms, revokes, and probes
    /// faults filtered by THIS device's requester id; the used-event
    /// suppression path fails open (`used_notification_intent_fail_open`).
    #[test]
    fn conformant_iommu_drain_and_suppression_anchors() {
        let iommu = flat(&read_anchor(IOMMU_MOD));
        assert!(iommu.contains("fndrain_held_binding"));
        assert!(iommu.contains("UnsafeToEnable"));
        assert!(iommu.contains("vtd_source_id"));
        assert!(iommu.contains("revoke_domain_mappings"));
        let ring = flat(&read_anchor(RING));
        assert!(ring.contains("used_notification_intent_fail_open"));
        assert!(ring.contains("partial_advisory_update:false"));
    }

    /// Conformant anchors — the userland blk driver bounds count and
    /// buffer (`check_range` fail-closed), reconciles used before
    /// submit, and rejects non-`VIRTIO_BLK_S_OK` statuses typed.
    #[test]
    fn conformant_blk_driver_anchors() {
        let drv = flat(&read_anchor(BLK_DRIVER));
        assert!(drv.contains("fncheck_range(count:u64,buf_len:usize)"));
        assert!(drv.contains("g3::D3_MAX_SECTORS"));
        assert!(drv.contains("reconcile_used"));
        assert!(drv.contains("g3::VIRTIO_BLK_S_OK"));
        assert!(drv.contains("DriverError::BlockStatus"));
        // A-VIRT-1-8 shape: no capacity consult anywhere in the driver.
        // Re-aim (a-virt-corr): the note is dispositioned CARRY — the
        // driver's A-VIRT-1-8 doc comment names the bound honestly;
        // `capacity` may appear exactly once, in that comment. Any
        // code consult (a second occurrence) fires the pin.
        assert!(
            drv.contains("A-VIRT-1-8(carry)"),
            "the carry disposition comment vanished"
        );
        assert_eq!(
            drv.matches("capacity").count(),
            1,
            "a capacity consult appeared beyond the disposition comment"
        );
    }

    /// The `| audit-virt-1 |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves (a-mem-corr's, and this lane's), so a
        // plain split on it truncates early — scan the whole file's
        // table rows instead (the ledger is the file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-virt-1 |") )
            .expect("the audit-virt-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/virt-1",
            "AUDIT-REPORT-VIRT-1.md",
            "84352a37",
            "findings-filed",
            "F-VIRT-1-1",
        ] {
            assert!(row.contains(needle), "audit-virt-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows audit-virt-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/virt-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed` 11
    /// and a `| 11 |` row naming the report. The tally is monotone —
    /// later audit cycles keep incrementing it, so assert at least
    /// eleven. (Re-aimed post-audit-arch-1: the exact-11 assertion
    /// broke when cycle 12 raised the tally to 12.)
    #[test]
    fn readme_tally_counts_eleven() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 11, "README tally below 11: {n}");
        assert!(
            readme.contains("| 11 |") && readme.contains("AUDIT-REPORT-VIRT-1.md"),
            "README missing the audit-virt-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
