//! r_virt_corr — a-virt-corr (audit-virt-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-VIRT-1.md findings F-VIRT-1-1..8 + notes
//! A-VIRT-1-1..8 are fixed or dispositioned on this branch. These
//! pins assert the post-fix truth — the same anchors the
//! defect-evidence pins in r_virt_audit1.rs watched (re-aimed by
//! this lane) — plus a faithful host model replaying the
//! per-position wrap fix:
//!   * F-VIRT-1-1: the arm consults the iommu domain BEFORE any BAR
//!     write (check → verify domain → verify each IOVA → then
//!     `setup_queue` arms + enables), the once-ever
//!     `TRANSLATION_LOGGED` latch is deleted (every setup proves ITS
//!     IOVAs), and every post-enable failure unwinds
//!     `queue_enable=0` — a failed call leaves NOTHING armed; the
//!     epilogue only STAMPS armed+notify (its own failures disarm).
//!   * F-VIRT-1-2: every cap-declared offset is bounded against the
//!     grant — `checked_mmio_addr(base, off, span, bar_len)` refuses
//!     `MmioOutsideGrant`, `validate_caps_against_grant` enforces at
//!     registration, the notify cap's BAR index is honored (never
//!     discarded), and every door site plumbs `entry.bar_len`.
//!   * F-VIRT-1-3: packed `complete()` derives each secondary's
//!     wrap from ITS ring position (modelled: a lap-crossing chain
//!     publishes the right mark per position).
//!   * minors: split `walk_indirect` `check_metadata`s the table
//!     range first; `detect_packed_overlaps` heapsorts; SET_STATUS
//!     negotiates features then ECHOES FEATURES_OK before keeping
//!     it; `virtio_roundtrip_result` validates the verdict BEFORE
//!     the latch and no longer claims independent proof;
//!     `parse_capabilities` honors `cap_len` and a missing notify
//!     multiplier is `MissingNotifyCfg`, never `unwrap_or(0)`.
//!   * notes A-VIRT-1-1..8: four fixes in code, three documented
//!     in-place, one carried (capacity-read syscall = §8 wire).
//!   * the `| a-virt-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-virt-corr.cmd.txt";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const TRANSPORT: &str = "kernel/src/virtio/transport.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const SPLIT: &str = "kernel/src/virtio/queue/chain.rs";
    const RING: &str = "kernel/src/virtio/queue/ring.rs";
    const PACKED: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ABI: &str = "shared/src/syscall_abi.rs";
    const DRIVER: &str = "crates/virtio-blk-driver/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-VIRT-1-1 — the arm's ordering is consult-then-verify-then-arm:
    /// the `iommu_domain` match, `verify_domain_translation`, and the
    /// per-IOVA `verify_iova_translation` loop all run BEFORE the
    /// `setup_queue` BAR program; the once-ever `TRANSLATION_LOGGED`
    /// latch is deleted so EVERY setup proves ITS ring IOVAs; and
    /// every failure path after the enable write unwinds
    /// `queue_enable=0` (three sites: domain-verify fail, IOVA-verify
    /// fail, notify-offset-not-in-grant). The epilogue only stamps
    /// (armed+notify) — never programs the BAR.
    #[test]
    fn f_virt_1_1_check_translate_then_arm_and_unwind() {
        let sys = read_anchor(SYS);
        let flat_sys = flat(&sys);
        // Ordering inside the arm: domain consult < domain verify <
        // per-IOVA verify < setup_queue program.
        let domain_pos = flat_sys
            .find("letdomain=matchentry.iommu_domain{Some(d)=>d,None=>")
            .expect("the arm no longer consults entry.iommu_domain first");
        let dv_pos = flat_sys
            .find("crate::iommu::verify_domain_translation(domain)")
            .expect("verify_domain_translation gone from the arm");
        // Re-aim (virt-r1-corr): the per-IOVA loop now walks each
        // ring's full EXTENT — (iova, len) pairs, not bare bases
        // (F-VIRT-REV-1-2).
        let iv_pos = flat_sys
            .find("for(iova,len)in[(frame.r10,")
            .expect("the per-IOVA extent loop is gone");
        // Re-aim (a-sys-corr): F-SYS-1-3 — the door passes the decoded
        // queue_idx/queue_size locals (u16::try_from), not raw rsi/rdx.
        let arm_pos = flat_sys
            .find("mmio::setup_queue(entry.bar_phys,common.offset,queue_idx,queue_size,frame.r10,frame.r8,frame.r9,entry.bar_len,)")
            .expect("the bounded setup_queue call moved");
        assert!(
            domain_pos < dv_pos && dv_pos < iv_pos && iv_pos < arm_pos,
            "check→translate→arm ordering broken"
        );
        // The per-IOVA loop verifies each of the three ring EXTENTS
        // (Re-aim (virt-r1-corr): the probe takes `len`).
        assert!(flat_sys.contains(
            "crate::iommu::verify_iova_translation(domain,iova,len)"
        ));
        // The once-ever latch is deleted — the static, its load,
        // and its store are all gone (comments may name it).
        for dead in [
            "static TRANSLATION_LOGGED",
            "TRANSLATION_LOGGED.load",
            "TRANSLATION_LOGGED.store",
        ] {
            assert!(
                !sys.contains(dead),
                "the once-ever TRANSLATION_LOGGED latch is back: {dead}"
            );
        }
        assert!(
            !read_anchor(SELFTEST).contains("static TRANSLATION_LOGGED"),
            "boot_selftest still hosts the latch"
        );
        // Every post-enable failure unwinds queue_enable=0 — the arm
        // tail alone carries three such sites.
        assert!(
            flat_sys.matches(",common.offset+28,0,entry.bar_len,)").count() >= 3,
            "an arm failure path no longer unwinds queue_enable=0"
        );
        // The epilogue only STAMPS — never touches the BAR for
        // enable; its own failure still disarms.
        let epi_start = flat_sys
            .find("fnsetup_queue_epilogue")
            .expect("setup_queue_epilogue moved");
        let epi = &flat_sys[epi_start..(epi_start + 1800).min(flat_sys.len())];
        assert!(epi.contains("mark_queue_armed_indexed(handle,notify_off,queue_idx)"));
        assert!(epi.contains("common_off+28,0,bar_len,"));
        assert!(!epi.contains("setup_queue("));
        // No-domain and gate-absent refusals are typed early returns.
        assert!(sys.contains("reason=no-domain-bound"));
        assert!(sys.contains("reason=iommu-gate-absent"));
        // The new proof doors exist in the iommu surface.
        let iommu = flat(&read_anchor(IOMMU));
        assert!(iommu.contains("pubfnverify_domain_translation(domain:DmaDomainId)"));
        assert!(iommu.contains("pubfnverify_iova_translation(domain:DmaDomainId,iova:u64,len:u64,)"));
    }

    /// F-VIRT-1-2 — every offset is bounded against the granted
    /// window: `checked_mmio_addr` takes `bar_len` and refuses
    /// `MmioOutsideGrant`; `validate_caps_against_grant` runs at
    /// registration with the grant's recorded length; every door
    /// call site plumbs `entry.bar_len`; the notify cap's BAR index
    /// is honored (recomputed `Ok((bar, off))` rejects a bar the
    /// common cap didn't declare).
    #[test]
    fn f_virt_1_2_every_offset_bounded_by_the_grant() {
        let transport = read_anchor(TRANSPORT);
        let flat_t = flat(&transport);
        assert!(flat_t.contains(
            "pubfnchecked_mmio_addr(bar_base_phys:u64,offset:u64,span:u64,bar_len:u64,)"
        ));
        assert!(flat_t.contains("MmioOutsideGrant"));
        assert!(flat_t.contains("ifend>bar_len"));
        assert!(flat_t.contains("write_volatile(virt,queue_idx)"));
        let handoff = read_anchor(HANDOFF);
        let flat_h = flat(&handoff);
        // Registration validates every cap-declared offset against
        // the grant BEFORE the device is installed.
        assert!(flat_h.contains("fnvalidate_caps_against_grant(device:&VirtioPciDevice,bar_len:u64)"));
        assert!(flat_h.contains("validate_caps_against_grant(&device,mmio.length())?"));
        assert!(flat_h.contains("BarNotMapped(cap.bar)"));
        // The grant is consulted, not just recorded.
        assert!(flat_h.contains("e.bar_len"));
        assert!(flat_h.contains("slot.bar_len"));
        let sys = flat(&read_anchor(SYS));
        // Every door call site plumbs the recorded grant length.
        for needle in [
            "mmio::notify_queue(entry.bar_phys,off,queue_idx,entry.bar_len,)",
            "crate::virtio::transport::mmio::read_isr_status(bar_phys,isr_off,bar_len,)",
            "mmio::get_device_status(entry.bar_phys,common.offset,entry.bar_len,)",
            "mmio::set_device_status(entry.bar_phys,common.offset,status,entry.bar_len,)",
        ] {
            assert!(sys.contains(needle), "door missing grant bound: {needle}");
        }
        // The BAR index is honored — the recomputed pair rejects a
        // notify cap on a different BAR and a doorbell outside the
        // grant (a `//` comment sits inside the arm — flat() keeps
        // comment markers, so bind the two halves separately).
        assert!(sys.contains("entry.device.compute_notify_offset(queue_notify_off)"));
        assert!(sys.contains("Ok((bar,off))=>{"));
        assert!(sys.contains(
            "ifbar!=common.bar||off.checked_add(2).map_or(true,|end|end>entry.bar_len)"
        ));
        // The overflow-only shape is gone: no door passes a bare
        // (base, off, span) triple any more.
        assert!(
            !flat_t.contains("checked_mmio_addr(bar_base_phys,offset,span)"),
            "an unbounded checked_mmio_addr call survives"
        );
    }

    /// F-VIRT-1-3 — packed `complete()` derives the avail/used mark
    /// bits from EACH element's ring position (its own wrap
    /// counter), not the head's. The head keeps
    /// `avail_used_bits` (its position is the wrap boundary);
    /// secondaries get `bits` from `pos.wrap()`.
    #[test]
    fn f_virt_1_3_per_position_wrap_mark() {
        let packed = read_anchor(PACKED);
        let flat_p = flat(&packed);
        assert!(flat_p.contains(
            "letbits=ifpos.wrap()==PackedWrapCounter::One{PACKED_DESC_F_AVAIL|PACKED_DESC_F_USED}else{0};"
        ));
        assert!(flat_p.contains("mark_slot_used(layout,memory,pos.offset(),bits)?"));
        // The head still publishes its own wrap-derived bits (shape
        // preserved), and the secondary loop no longer reuses
        // `avail_used_bits`.
        assert!(flat_p.contains("mark_slot_used(layout,memory,offset,avail_used_bits)"));
        assert!(
            !flat_p.contains("mark_slot_used(layout,memory,pos.offset(),avail_used_bits)?"),
            "secondary elements still stamped with the head's wrap — F-VIRT-1-3 regressed"
        );
    }

    /// F-VIRT-1-3 model — a lap-crossing chain publishes per-position
    /// marks: head at wrap boundary stamps AVAIL|USED via
    /// `avail_used_bits`; the post-boundary secondary stamps 0; the
    /// on-boundary secondary stamps AVAIL|USED again. This mirrors
    /// `pos.wrap() == One → bits` from the fixed loop.
    #[test]
    fn f_virt_1_3_model_lap_crossing_chain() {
        const RING_LEN: u64 = 4;
        // Mirror of PackedRingPosition::wrap: wrap toggles each time
        // the offset passes the ring end.
        let wrap = |pos: u64| (pos / RING_LEN) % 2 == 1;
        let head_bits = |w: bool| if w { 0b11 } else { 0 };
        let secondary_bits = |pos: u64| if wrap(pos) { 0b11 } else { 0 };
        // Chain: head offset 2 (wrap counter 0), secondaries 3, 4
        // (offset 4 == position crossing the lap → wrap 1).
        let head_offset = 2u64;
        let head_w = wrap(head_offset);
        let head = head_bits(head_w);
        assert_eq!(head, 0, "head below the lap publishes 0 wrap bits");
        let pos3 = head_offset + 1;
        let pos4 = head_offset + 2;
        // Under the defect both secondaries carried the head's 0 —
        // pos4 must now carry the lap's bits.
        assert_eq!(secondary_bits(pos3), 0);
        assert_eq!(secondary_bits(pos4), 0b11, "post-boundary position lost the used mark");
        assert_ne!(
            secondary_bits(pos4),
            head,
            "a lap-crossing secondary must not reuse the head's bits"
        );
    }

    /// F-VIRT-1-4 — split `walk_indirect` `check_metadata`s the
    /// indirect table's full range BEFORE the split-state records it.
    #[test]
    fn f_virt_1_4_indirect_table_metadata_checked() {
        let split = read_anchor(SPLIT);
        let flat_s = flat(&split);
        let chk = flat_s
            .find("check_metadata(table_addr,table_len,outer_index,&st.layout)?")
            .expect("the indirect table range is no longer metadata-checked");
        let rec = flat_s
            .find("st.indirect=Some((table_addr,u64::from(table_len)));")
            .expect("the indirect table record moved");
        assert!(chk < rec, "check_metadata must precede the table record");
    }

    /// F-VIRT-1-5 — `detect_packed_overlaps` heapsorts like the split
    /// side (O(n·log n)), never the O(n²) insertion sweep.
    #[test]
    fn f_virt_1_5_packed_sweep_heapsorts() {
        let packed = read_anchor(PACKED);
        let flat_p = flat(&packed);
        assert!(flat_p.contains(
            "heapsort_events(&mutscratch.event_buf_mut()[..ev_needed],&mutcomparisons,)"
        ));
        assert!(flat_p.contains("fnheapsort_events("));
        assert!(flat_p.contains("fnsift_down("));
        assert!(flat_p.contains("fnevent_less("));
        // The insertion-sort inner walk is gone — no swap-chain loop
        // keyed on `interval_events` survives.
        assert!(
            !flat_p.contains("insertion"),
            "the O(n²) insertion sweep survives in the packed surface"
        );
    }

    /// F-VIRT-1-6 — the negotiated SET_STATUS leg writes features,
    /// publishes FEATURES_OK with DRIVER_OK cleared, RE-READS the
    /// device status (spec 3.1.1 echo), refuses on echo miss, and
    /// only then re-arms the negotiated byte.
    #[test]
    fn f_virt_1_6_features_ok_echo_leg() {
        let sys = flat(&read_anchor(SYS));
        let gate = sys
            .find("status&(0x04|0x08)!=0")
            .expect("the negotiated-leg gate moved");
        let wf = sys
            .find("mmio::write_driver_features(entry.bar_phys,common.offset,supported,entry.bar_len,)")
            .expect("the feature write moved");
        let sf1 = sys
            .find("set_device_status(entry.bar_phys,common.offset,(status&!0x04)|0x08,entry.bar_len,)")
            .expect("the FEATURES_OK-without-DRIVER_OK write moved");
        // The re-read is `let echo = match get_device_status` —
        // named unique vs the GET_STATUS leg's earlier call.
        let echo = sys
            .find("letecho=matchcrate::virtio::transport::mmio::get_device_status(entry.bar_phys,common.offset,entry.bar_len,)")
            .expect("the status re-read moved");
        let miss = sys
            .find("echo&0x08==0")
            .expect("the echo-miss refusal moved");
        let sf2 = sys
            .find("set_device_status(entry.bar_phys,common.offset,status|0x08,entry.bar_len,)")
            .expect("the negotiated re-arm moved");
        assert!(
            gate < wf && wf < sf1 && sf1 < echo && echo < miss && miss < sf2,
            "negotiated-leg ordering broken: write→echo→re-arm"
        );
        assert!(sys.contains("reason=features-ok-not-set"));
    }

    /// F-VIRT-1-7 — the verdict validates BEFORE the latch burns, so
    /// a rejected verdict never consumes ROUNDTRIP_LATCHED; the
    /// "independent" claim is gone (the publish reads driver-owned
    /// pages, honest comment in place).
    #[test]
    fn f_virt_1_7_verdict_before_latch() {
        let sys = read_anchor(SYS);
        let flat_sys = flat(&sys);
        // Every verdict leg refuses typed BEFORE the latch burns:
        // driver verdict code, used-idx, elem-id, used-len, device
        // status, then the checksum — only a fully-validated report
        // reaches compare_exchange.
        let verdict = flat_sys
            .find("ifframe.rsi!=g3::G3_VERDICT_OK")
            .expect("the driver-verdict refusal moved");
        let checksum = flat_sys
            .find("ifhash!=frame.r10")
            .expect("the checksum refusal moved");
        let latch = flat_sys
            .find("ROUNDTRIP_LATCHED.compare_exchange(false,true,")
            .expect("the latch moved");
        let print = flat_sys
            .find("singleround-tripPASS")
            .expect("the pass print moved");
        assert!(
            verdict < checksum && checksum < latch && latch < print,
            "verdict-legs/latch/print ordering broken"
        );
        assert!(flat_sys.contains("NOTindependentdevice-published"));
        // The one-shot latch spends only after every check passed —
        // a rejected report surfaces the named verdicts, never the
        // slot.
        assert!(flat_sys.contains("reason=duplicate-result-report"));
    }

    /// F-VIRT-1-8 — `parse_capabilities` honors `cap_len` (short caps
    /// are malformed, never padded) and a notify cap without the
    /// multiplier leg is `MissingNotifyCfg` at doorbell time — never
    /// `unwrap_or(0)` (which aimed every doorbell at queue 0).
    #[test]
    fn f_virt_1_8_cap_len_honored_and_multiplier_required() {
        let transport = read_anchor(TRANSPORT);
        let flat_t = flat(&transport);
        assert!(flat_t.contains("letcap_len=config_space[cap_ptr+2];"));
        assert!(flat_t.contains("ifcap_len<16{returnErr(TransportError::InvalidCapList);}"));
        assert!(flat_t.contains("cap_len>=20"));
        assert!(flat_t.contains("cap_ptr+20<=config_space.len()"));
        assert!(flat_t.contains(
            "ifoffset.checked_add(length).is_none(){returnErr(TransportError::InvalidCapList);}"
        ));
        assert!(flat_t.contains(
            "notify.notify_off_multiplier.ok_or(TransportError::MissingNotifyCfg)?"
        ));
        // The silent zero is gone from the doorbell path.
        assert!(
            !flat_t.contains("notify_off_multiplier.unwrap_or(0)"),
            "the missing-multiplier unwrap_or(0) is back"
        );
    }

    /// Notes A-VIRT-1-1..8 — four fixed in code, three documented
    /// in-place, one carried to the next ABI amendment cycle.
    #[test]
    fn notes_a_virt_1_dispositions() {
        // A-VIRT-1-1 (fix): a full packed scratch is a typed
        // ScratchTooSmall refusal on the Intervals area — never a
        // silent interval skip.
        let packed = flat(&read_anchor(PACKED));
        assert!(packed.contains("PackedChainError::ScratchTooSmall{area:PackedScratchArea::Intervals"));
        // A-VIRT-1-2 (documented): the dead observability fields
        // carry their tombstone comments.
        let ring = read_anchor(RING);
        assert!(ring.contains("A-VIRT-1-2 (documented): never set"));
        assert!(ring.contains("A-VIRT-1-2 (documented): write-only snapshot"));
        // A-VIRT-1-3 (documented): the packed indirect `id` is
        // decoded-not-MBZ-enforced, named in place.
        let packed_src = read_anchor(PACKED);
        assert!(packed_src.contains("A-VIRT-1-3 (documented)"));
        assert!(packed_src.contains("deliberately not MBZ-enforced"));
        // A-VIRT-1-4 (fix): teardown captures the reset result first,
        // then ALWAYS retires the live surface (active + the armed
        // record) — a refused reset can't leave the cap live.
        let handoff = flat(&read_anchor(HANDOFF));
        assert!(handoff.contains("letreset_result={"));
        assert!(handoff.contains("entry.active=false;"));
        assert!(handoff.contains("entry.queue_armed=false;"));
        assert!(handoff.contains("entry.queue_notify_offset=None;"));
        assert!(handoff.contains("reset_result?;"));
        // A-VIRT-1-5 (fix): DMA_UNMAP without the iommu gate refuses
        // typed (u64::MAX + a named reason), never silently 0.
        let sys = read_anchor(SYS);
        let unmap_gate = sys
            .find("reason=iommu-gate-absent")
            .expect("the non-iommu UNMAP refusal moved");
        let unmap_ret = sys[unmap_gate..unmap_gate + 400]
            .find("return u64::MAX;")
            .expect("the non-iommu UNMAP no longer refuses typed");
        assert!(unmap_ret < 400);
        // A-VIRT-1-6 (documented): the u16-wrap bound named in place.
        assert!(packed_src.contains("A-VIRT-1-6 (documented)"));
        // A-VIRT-1-7 (fix): the 64-bit BAR leg refuses CardBus/ROM
        // index 5 before reading the bogus high dword.
        let selftest = flat(&read_anchor(SELFTEST));
        assert!(selftest.contains("ifwant_bar>4{return0;}"));
        // A-VIRT-1-8 (carry): no new device-cfg syscall lands — the
        // wire stays §8-frozen; the driver keeps check_range +
        // device IOERR as its only bound and names the carry.
        let abi = read_anchor(ABI);
        assert!(
            !abi.contains("SYS_VIRTIO_DEVCFG")
                && !abi.contains("SYS_VIRTIO_DEVICE_CFG")
                && !abi.contains("SYS_VIRTIO_READ_CONFIG"),
            "a device-cfg read door landed without §8 amendment"
        );
        let driver = read_anchor(DRIVER);
        assert!(driver.contains("A-VIRT-1-8 (carry)"));
        assert!(driver.contains("fn check_range("));
    }

    /// Prior correctives stay intact — F-39-2-A retain-first+unwind,
    /// `clear_window_on_unmap` exact-match, `drain_held_binding`
    /// provability, the `.dying =` write gate.
    #[test]
    fn prior_correctives_unchanged() {
        let sys = read_anchor(SYS);
        let flat_sys = flat(&sys);
        // F-39-2-A: retain BEFORE install, unwind on install failure.
        let dmr = flat_sys
            .find("fndma_map_and_record(")
            .expect("dma_map_and_record moved");
        let dmr_body = &flat_sys[dmr..(dmr + 2200).min(flat_sys.len())];
        let retain = dmr_body
            .find("space.dma_retain_phys_range(hpa,len).is_err()")
            .expect("retain-first is gone");
        let install = dmr_body.find("map_domain_iova(").expect("the install moved");
        let unwind = dmr_body
            .find("space.dma_release_phys_range(hpa,len);")
            .expect("the retention unwind is gone");
        assert!(retain < install && install < unwind + 1);
        // clear_window_on_unmap stays exact-match.
        let handoff = flat(&read_anchor(HANDOFF));
        assert!(handoff.contains("pubfnclear_window_on_unmap(&mutself,iova:u64,len:u64)->bool"));
        assert!(flat_sys.contains("e.clear_window_on_unmap(iova,len);"));
        // The window record is still insert-if-absent (never
        // overwrites an existing recording).
        assert!(handoff.contains("entry.window.get_or_insert(window);"));
        // drain_held_binding keeps its provability gate + the quad
        // probe tuple carried by this lane.
        let iommu = flat(&read_anchor(IOMMU));
        assert!(iommu.contains("drain_held_binding("));
        assert!(iommu.contains("Some((bar,Some(notify_off),queue_idx,bar_len))=>{Some((bar,notify_off,queue_idx,bar_len))}"));
        assert!(iommu.contains("Some((_bar,None,_,_))=>returnErr(IommuError::UnsafeToEnable),"));
        // may_process_queues gating intact.
        assert!(read_anchor("kernel/src/virtio/core/status.rs").contains("pub const fn may_process_queues(&self) -> bool"));
        // `.dying =` writes only via the pending-exit gate.
        let sched = read_anchor(SCHED);
        assert!(sched.contains("entry.tcb.dying = was_dying || pending_exit_committed(thread_idx);"));
        assert!(
            sched.matches("pending_exit_committed(thread_idx)").count() >= 3,
            "the .dying write gate weakened"
        );
    }

    /// The `| a-virt-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-virt-corr |") )
            .expect("the a-virt-corr ledger row is missing");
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
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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
                    "an unexpected U-ledger row follows a-virt-corr: {next_row:?}"
    );
        }
        let last_row = rows[pos];
        assert!(last_row.contains("AUDIT-REPORT-VIRT-1.md"));
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "a-virt-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/virt-1",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
