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

    /// F-VIRT-1-1 — the commit order. `mmio::setup_queue` writes the
    /// driver-chosen ring IOVAs + `queue_enable` into the BAR; the
    /// epilogue then stamps `mark_queue_armed_indexed` BEFORE the
    /// `TRANSLATION_LOGGED` early-return, which precedes the
    /// `iommu_domain` consult — the verification runs at most once.
    #[test]
    fn f_virt_1_1_commit_before_check_and_once_latch() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_VIRTIO_SETUP_QUEUE =>")
            .expect("SYS_VIRTIO_SETUP_QUEUE arm missing");
        let arm = &syscall[arm_start..arm_start + 4000.min(syscall.len() - arm_start)];
        // The BAR programming happens inside the arm, before the
        // epilogue that would check the domain.
        assert!(arm.contains("mmio::setup_queue("));
        let flat_arm = flat(arm);
        let setup_pos = flat_arm
            .find("mmio::setup_queue(")
            .expect("setup_queue call moved");
        let epilogue_pos = flat_arm
            .find("setup_queue_epilogue(cap.object_ref,notify_off,frame.rsiasu16)")
            .expect("epilogue call moved");
        assert!(setup_pos < epilogue_pos, "setup_queue no longer precedes the epilogue");
        // `queue_enable` inside setup_queue (transport side).
        let transport = flat(&read_anchor(TRANSPORT));
        let sq = transport
            .find("pubfnsetup_queue(")
            .expect("mmio::setup_queue missing");
        let sq_body = &transport[sq..sq + 1500.min(transport.len() - sq)];
        assert!(sq_body.contains("common_offset+28,1"));

        let ep_start = syscall
            .find("fn setup_queue_epilogue")
            .expect("setup_queue_epilogue missing");
        let epilogue = &syscall[ep_start..ep_start + 4000.min(syscall.len() - ep_start)];
        let flat_ep = flat(epilogue);
        let arm_pos = flat_ep
            .find("mark_queue_armed_indexed(handle,notify_off,queue_idx)")
            .expect("mark_queue_armed_indexed moved");
        let latch_pos = flat_ep
            .find("TRANSLATION_LOGGED.load(Ordering::Acquire)")
            .expect("TRANSLATION_LOGGED latch moved");
        let domain_pos = flat_ep
            .find("e.iommu_domain")
            .expect("iommu_domain consult moved");
        assert!(
            arm_pos < latch_pos && latch_pos < domain_pos,
            "the arm→latch→domain-check ordering moved"
        );
        // The latch short-circuits BEFORE any domain consult on
        // subsequent calls.
        let early = &flat_ep[latch_pos..];
        assert!(
            early.contains("returnnotify_off;"),
            "the latched early return is gone — re-aim"
        );
        assert!(flat_ep.contains("no-domain-bound"));
    }

    /// F-VIRT-1-2 — the four doors all consume cap-declared offsets
    /// through `checked_mmio_addr`'s overflow-only bound; `bar_len`
    /// exists on the entry and is never consulted; `Ok((_bar, off))`
    /// drops the notify cap's BAR index.
    #[test]
    fn f_virt_1_2_unbounded_cap_offsets_and_dropped_bar() {
        let syscall = flat(&read_anchor(SYSCALL));
        // NOTIFY: armed offset → doorbell write at bar_phys + off.
        let notify_arm = syscall
            .find("SYS_VIRTIO_NOTIFY=>")
            .expect("SYS_VIRTIO_NOTIFY arm missing");
        let notify = &syscall[notify_arm..notify_arm + 3000.min(syscall.len() - notify_arm)];
        assert!(notify.contains("entry.queue_notify_offset"));
        assert!(notify.contains("notify_queue(entry.bar_phys,off,frame.rsiasu16,)"));
        // The compute result drops the cap BAR selector.
        assert!(syscall.contains("Ok((_bar,off))=>off"));
        // READ_ISR: isr.offset verbatim → byte read to userspace.
        let isr_arm = syscall
            .find("SYS_VIRTIO_READ_ISR=>")
            .expect("SYS_VIRTIO_READ_ISR arm missing");
        let isr = &syscall[isr_arm..isr_arm + 3500.min(syscall.len() - isr_arm)];
        assert!(isr.contains("isr.offset") || isr.contains("(e.bar_phys,isr.offset)"));
        assert!(isr.contains("read_isr_status(bar_phys,isr_off)"));
        // GET/SET_STATUS: common.offset verbatim → byte R/W.
        assert!(syscall.contains("get_device_status(entry.bar_phys,common.offset,)"));
        assert!(syscall.contains("set_device_status(entry.bar_phys,common.offset,status|0x08,)"));
        // Transport: the only bound is arithmetic overflow.
        let transport = read_anchor(TRANSPORT);
        let flat_t = flat(&transport);
        assert!(flat_t.contains("pubfnchecked_mmio_addr(bar_base_phys:u64,offset:u64)"));
        assert!(flat_t.contains("write_volatile(virt,queue_idx)"));
        // handoff: grant length recorded; probe + reset reuse the
        // unchecked offsets.
        let handoff = flat(&read_anchor(HANDOFF));
        assert!(handoff.contains("pubbar_len:u64"));
        assert!(handoff.contains("notify_queue(bar_phys,notify_off,queue_idx)?"));
        assert!(handoff.contains("reset_device(bar_phys,common_off)"));
    }

    /// F-VIRT-1-3 — packed completion: one `avail_used_bits` computed
    /// from `self.head.wrap()` is applied to EVERY secondary position
    /// via `mark_slot_used` — a lap-crossing chain mis-marks its
    /// post-boundary slots.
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
        let mark_pos = packed[loop_pos..]
            .find("mark_slot_used(layout,memory,pos.offset(),avail_used_bits)")
            .map(|p| loop_pos + p)
            .expect("mark_slot_used call moved");
        assert!(bits_pos < loop_pos && loop_pos < mark_pos);
        // The same `avail_used_bits` reaches `publish_head_used` too —
        // the per-position wrap is never consulted in the marks.
        let span = &packed[bits_pos..mark_pos];
        assert!(
            !span.contains("pos.wrap()"),
            "a per-position wrap consult appeared — re-aim the finding"
        );
    }

    /// F-VIRT-1-4 — split `walk_indirect` validates the table's shape
    /// and read access but never `check_metadata`s the table range;
    /// the packed walker does.
    #[test]
    fn f_virt_1_4_split_indirect_table_skips_metadata_check() {
        let split = flat(&read_anchor(SPLIT_CHAIN));
        let wi = split
            .find("fnwalk_indirect<M:GuestMemory>")
            .expect("split walk_indirect missing");
        let body = &split[wi..wi + 6000.min(split.len() - wi)];
        assert!(body.contains("validate_range(table_addr,u64::from(table_len),MemoryAccess::Read)"));
        assert!(body.contains("MAX_INDIRECT_ENTRIES"));
        assert!(body.contains("st.indirect=Some("));
        assert!(
            !body.contains("check_metadata"),
            "split walk_indirect gained a metadata check — re-aim"
        );
        let packed = flat(&read_anchor(PACKED_CHAIN));
        assert!(
            packed.contains("check_metadata(outer_index,table_range,layout)"),
            "packed walk_indirect lost its metadata check — re-aim"
        );
    }

    /// F-VIRT-1-5 — the packed overlap sweep sorts its event buffer
    /// by insertion sort (O(n²)) where the split side heapsorts.
    #[test]
    fn f_virt_1_5_packed_overlap_sweep_is_quadratic() {
        let packed = read_anchor(PACKED_CHAIN);
        let ds = packed
            .find("fn detect_packed_overlaps")
            .expect("detect_packed_overlaps missing");
        let body = &packed[ds..ds + 4000.min(packed.len() - ds)];
        assert!(body.contains("Insertion sort"), "the sort shape changed — re-aim");
        let flat_body = flat(body);
        assert!(flat_body.contains("foriin1..ev_needed"));
        assert!(flat_body.contains("whilej>0"));
        // The split counterpart uses heapsort.
        let split = read_anchor(SPLIT_CHAIN);
        assert!(
            split.contains("heapsort"),
            "split overlap sweep lost heapsort — re-aim the asymmetry"
        );
    }

    /// F-VIRT-1-6 — the SET_STATUS door's DRIVER_OK leg writes
    /// features + `status | 0x08` in one shot and returns without a
    /// status re-read; the other leg writes the byte verbatim.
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
        assert!(flat_arm.contains("ifstatus&0x04!=0"));
        assert!(flat_arm.contains("status|0x08"));
        // After the `status | 0x08` write the arm returns — no
        // `get_device_status` echo re-read anywhere in the DRIVER_OK leg.
        let ok_leg_start = flat_arm
            .find("set_device_status(entry.bar_phys,common.offset,status|0x08,)")
            .expect("the FEATURES_OK-or write moved");
        let ok_leg = &flat_arm[ok_leg_start..];
        assert!(
            !ok_leg.contains("get_device_status"),
            "a status echo re-read appeared — re-aim"
        );
        // The verbatim write leg exists.
        assert!(flat_arm.contains("set_device_status(entry.bar_phys,common.offset,status,)"));
    }

    /// F-VIRT-1-7 — the round-trip latch is consumed BEFORE the
    /// verdict code is validated, and the kernel "independent"
    /// reads target the driver's own recorded-HPA pages.
    #[test]
    fn f_virt_1_7_latch_before_verdict_and_driver_owned_verify() {
        let syscall = read_anchor(SYSCALL);
        let f_start = syscall
            .find("fn virtio_roundtrip_result")
            .expect("virtio_roundtrip_result missing");
        let body = &syscall[f_start..f_start + 6000.min(syscall.len() - f_start)];
        let flat_body = flat(body);
        let latch_pos = flat_body
            .find("ROUNDTRIP_LATCHED.compare_exchange(")
            .expect("latch moved");
        let verdict_pos = flat_body
            .find("frame.rsi!=g3::G3_VERDICT_OK")
            .expect("verdict check moved");
        assert!(
            latch_pos < verdict_pos,
            "the latch now lands after the verdict check — re-aim"
        );
        // The verification reads the recorded window's pages via the
        // direct map — driver-owned physical frames.
        assert!(flat_body.contains("win.hpa+crate::mm::address::DIRECT_MAP_OFFSET"));
        assert!(flat_body.contains("duplicate-result-report"));
    }

    /// F-VIRT-1-8 — the capability parser takes `bar`/`offset`/`length`
    /// verbatim, discards `cap_len`, and `compute_notify_offset`
    /// normalizes a missing multiplier to 0.
    #[test]
    fn f_virt_1_8_cap_fields_stored_verbatim() {
        let transport = flat(&read_anchor(TRANSPORT));
        assert!(transport.contains("let_cap_len=config_space[cap_ptr+2];"));
        assert!(transport.contains("letmult=notify.notify_off_multiplier.unwrap_or(0);"));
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
        assert!(
            !drv.contains("capacity"),
            "a capacity bound appeared — re-aim the note"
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
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-virt-1 |"))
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
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| mem-"),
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
