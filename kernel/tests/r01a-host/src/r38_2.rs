//! Phase 38.2 — the TCG `ptgpu` milestone pins (ratified
//! PLAN-PHASE38.md row 38.2):
//!
//! - **(i) grown claim span** — the `ptgpu` profile's vmm spec adds
//!   three EXCLUSIVE `DomainDeviceRequest`s (records `0x2000`/
//!   `0x2800`/`0x3000` — GPU 00:04.0, keyboard 00:05.0, tablet
//!   00:06.0) at `base_slot` ≥128, and `VMM_CLAIM_SPAN` re-declares
//!   to `32..160` so the span covers every declared request
//!   (36.2's contract — preflight refusals stay typed).
//! - **(ii) DDENV v2 consumption** — `MAX_CLAIM_WINDOWS` bounds the
//!   declared window RECORDS (= `INVENTORY_MAX_MMIO`), and
//!   `DdenvMmio.chunk_count` is the occupancy unit consumers walk
//!   via `for_each_chunk` — the 38.1 flag-2 fix.
//! - **(iii) the ptgpu arc** — per-device shared legs ride
//!   `E1000_DESC`/`PTGPU_DEVICES` descriptors so the e1000 byte
//!   stream is the non-regression floor; the cfg shadow carries the
//!   ROM row (`SLOT_COUNT` = 7, index `ROM_BAR_INDEX` = 6) and the
//!   prefetchable cells; `barmirror` maps minted chunks
//!   (leaf-granular: large chunks land as PS leaves where aligned);
//!   MSI-X rides the authored cap through claimed IoMem.
//! - **(vi) gen-2 re-claim verdicts** — the init choreo revokes and
//!   re-claims all four records (`anchor_base + len + ridx`),
//!   printing `re-claim gen=`/`re-claim FAILED` verbatim.
//!
//! The legs themselves run under TCG only (the runner's marker
//! chains are the ground truth) — these pins are structural where
//! the host can't reach.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    // Re-aim (wave-a-c4): the pt choreo sweep moved to bootcheck.
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const PT_MOD: &str = "vmm_smoke/src/pt/mod.rs";
    const CFGSHADOW: &str = "vmm_smoke/src/pt/cfgshadow.rs";
    const BARMIRROR: &str = "vmm_smoke/src/pt/barmirror.rs";
    const RUNNER: &str = "tools/run-r38-2-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── (i) the grown request set + span ─────────────────────────

    /// The three ptgpu `DomainDeviceRequest` records: PCI-BDF
    /// namespace, generic class, tag 0x30, EXCLUSIVE, base_slots
    /// above the e1000/pt/ptvblk bands — and declared in request
    /// order gpu < kbd < tab so the gen-1 anchors land 401/402/403.
    #[test]
    fn r38_2_ptgpu_request_records_source_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        for (rid, base) in [("0x2000", "136"), ("0x2800", "144"), ("0x3000", "152")] {
            let needle = format!(
                "DomainDeviceRequest{{namespace:DEVICE_NS_PCI_BDFasu8,record_id:{rid},class:DDENV_CLASS_GENERIC,class_tag:0x30,access:CLAIM_ACCESS_EXCLUSIVEasu8,base_slot:{base},}},"
            );
            assert!(src.contains(&needle), "ptgpu request {rid} missing: {needle}");
        }
        // Request order pins the anchor band: e1000 idx 0, gpu idx 1,
        // kbd idx 2, tab idx 3.
        let gpu = src.find("record_id:0x2000").expect("gpu record");
        let kbd = src.find("record_id:0x2800").expect("kbd record");
        let tab = src.find("record_id:0x3000").expect("tab record");
        let e1000 = src.find("record_id:0x1000").expect("e1000 record");
        assert!(
            e1000 < gpu && gpu < kbd && kbd < tab,
            "request order must be e1000 < gpu < kbd < tab"
        );
        // All three entries are gated on the ptgpu feature.
        let gates = src.matches("#[cfg(feature=\"ptgpu\")]").count();
        assert!(
            gates >= 3,
            "the three ptgpu request entries are feature-gated ({gates} gates)"
        );
        // The grown rung: 32..160 covers every declared window
        // (136..144 gpu, 144..151 kbd, 152..159 tab) — the 36.2
        // contract keeps the span honest.
        assert!(
            src.contains("SlotSpan{base:32,limit:160,}"),
            "the ptgpu claim-span rung is 32..160"
        );
    }

    // ── (ii) DDENV v2 consumption (38.1 flag 2) ─────────────────

    /// `MAX_CLAIM_WINDOWS` bounds the declared window RECORDS —
    /// `INVENTORY_MAX_MMIO`, not the minted chunk count — and the
    /// consumers walk `chunk_count` via `for_each_chunk`, never a
    /// per-page `len / 4096` expansion.
    #[test]
    fn r38_2_ddenv_v2_consumption_source_pin() {
        let src = flat(&read_anchor(PT_MOD));
        for needle in [
            "pubconstMAX_CLAIM_WINDOWS:usize=INVENTORY_MAX_MMIO;",
            "pubchunk_count:u16,",
            "pubfnfor_each_chunk(",
            "usize::from(w.chunk_count)",
        ] {
            assert!(src.contains(needle), "pt/mod.rs must carry `{needle}`");
        }
        let leg = flat(&read_anchor(PT_LEG));
        // The corroborate line walks records' chunks, not pages.
        assert!(
            leg.contains("u64::from(w.chunk_count)") && leg.contains("for_each_chunk"),
            "ddenv corroborate walks chunk records"
        );
        // The 38.1-flagged per-page OCCUPANCY expansion is gone — the
        // only surviving `len/0x1000` is the inventory bound's
        // page-count conversion inside `declared_extent` (the guest-
        // advertised extent's fail-CLOSED cap, not a mint occupancy).
        assert_eq!(
            leg.matches("len/0x1000").count() + leg.matches("len/4096").count(),
            1,
            "only the inventory-bound conversion survives"
        );
    }

    // ── (iii) cfg shadow — ROM row + prefetch cells ─────────────

    /// The shadow's seventh cell: `SLOT_COUNT` = `BAR_COUNT + 1`,
    /// index `ROM_BAR_INDEX` = 6 decodes dword `0x30` as
    /// `BarKind::Rom`; the prefetchable bit (BAR bit 3) lands in
    /// `bar_prefetchable`/`prefetch_mask`; `rom_dword` reports the
    /// row verbatim.
    #[test]
    fn r38_2_cfgshadow_rom_row_source_pin() {
        let src = flat(&read_anchor(CFGSHADOW));
        for needle in [
            "pubconstROM_OFF:usize=0x30;",
            "pubconstROM_BAR_INDEX:usize=BAR_COUNT;",
            "pubconstSLOT_COUNT:usize=BAR_COUNT+1;",
            "BarKind::Rom",
            "bar_prefetchable:[bool;SLOT_COUNT]",
            "declared_len:[u32;SLOT_COUNT]",
            "fnbar_prefetchable_of(",
            "pubfnprefetch_mask(",
            "pubfnrom_dword(",
        ] {
            assert!(src.contains(needle), "cfgshadow.rs must carry `{needle}`");
        }
        // The leg decodes the ROM dword and reports the row.
        let leg = flat(&read_anchor(PT_LEG));
        for needle in [
            "fnrom_declared(",
            "declared_len[SLOT_COUNT-1]",
            "fnshadow_built_line(",
            "\"rom=\"",
            "\"pref=\"",
        ] {
            assert!(leg.contains(needle), "pt_leg.rs must carry `{needle}`");
        }
    }

    // ── (iii) barmirror — chunk-granular leaf selection ──────────

    /// The mirror consumes the claim's CHUNK set: `for_span_chunks`
    /// flattens each window's enumerated chunks and `leaf_count` /
    /// `installed_leaves` report leaf arity — large chunks ride the
    /// 30/21-bit leaves where aligned (the NPT/EPT PS-bit machinery
    /// is pinned in r38_1; here the mirror's chunk walk is pinned).
    #[test]
    fn r38_2_barmirror_chunk_leaves_source_pin() {
        let src = flat(&read_anchor(BARMIRROR));
        for needle in [
            "fnfor_span_chunks(",
            "for_each_chunk(w,",
            "pubfnleaf_count(&self,bar:usize)",
            "pubfninstalled_leaves(",
            "size_bits",
        ] {
            assert!(src.contains(needle), "barmirror.rs must carry `{needle}`");
        }
        // One GMEM_MAP_IOMEM door per minted chunk — the doc's
        // contract pinned as text.
        assert!(
            src.contains("SYS_GMEM_MAP_IOMEM") && src.contains("chunk"),
            "barmirror maps per minted chunk"
        );
    }

    // ── (iii) the shared-leg arc + marker family ─────────────────

    /// The ptgpu arc rides the shared per-device legs —
    /// `E1000_DESC` keeps the e1000 byte stream identical while
    /// `PTGPU_DEVICES` carries the three virtio descriptors; the
    /// marker family `pt {tag} …` is the runner's check surface.
    #[test]
    fn r38_2_ptgpu_marker_family_source_pin() {
        let src = flat(&read_anchor(PT_LEG));
        for needle in [
            "structPtGpuDesc{",
            "constE1000_DESC:",
            "tag:\"gpu\"",
            "tag:\"inpkbd\"",
            "tag:\"inptab\"",
            "record_id:0x2000",
            "record_id:0x2800",
            "record_id:0x3000",
            "fnptp(tag:&str)",
            "fndev_cfg_leg(",
            "fndev_iomem_leg(",
            "fndev_mirror_leg(",
            "fndev_dma_leg(",
            "fndev_teardown_leg(",
            "fnptgpu_msi_leg(",
            "\"attach=Ok\\n\"",
            "\"capsdead(cfg+iomem+irqrefused)\\n\"",
            "\"gen2livegen=\"",
            "\"gmem_map_iomemforeign-windowUNREACHABLE(own-rootcapsonly)\\n\"",
            // The e1000 anomaly verdict rides the descriptor.
            "\"attachCOMMITTED(unexpected)\\n\"",
        ] {
            assert!(src.contains(needle), "pt_leg.rs must carry `{needle}`");
        }
        // The per-device arc order: cfg → iomem → mirror → dma →
        // msi → teardown, run for each device in descriptor order.
        let arc = flat(&between_marker(&read_anchor(PT_LEG), "fn ptgpu_dev_arc"));
        for (i, leg) in [
            "dev_cfg_leg",
            "dev_iomem_leg",
            "dev_mirror_leg",
            "dev_dma_leg",
            "ptgpu_msi_leg",
            "dev_teardown_leg",
        ]
        .iter()
        .enumerate()
        {
            let here = arc.find(leg).unwrap_or_else(|| panic!("{leg} in arc"));
            if i > 0 {
                let prev = arc
                    .find([
                        "dev_cfg_leg",
                        "dev_iomem_leg",
                        "dev_mirror_leg",
                        "dev_dma_leg",
                        "ptgpu_msi_leg",
                        "dev_teardown_leg",
                    ][i - 1])
                    .expect("prev leg");
                assert!(prev < here, "arc order: {leg} out of sequence");
            }
        }
    }

    /// Slice `src[start..]` — the arc body's tail (fn-body extract
    /// for pin purposes only needs the containing suffix).
    fn between_marker(src: &str, marker: &str) -> String {
        let start = src
            .find(marker)
            .unwrap_or_else(|| panic!("{marker} not found"));
        src[start..].to_string()
    }

    // ── (vi) gen-2 re-claim verdicts ─────────────────────────────

    /// The choreo's grown sweep: anchors revoked for gpu/kbd/
    /// tab alongside the e1000, then each re-claims at
    /// `anchor_base + len + ridx` under the bounded 64-try loop —
    /// `re-claim gen=`/`re-claim FAILED` verbatim.
    /// Re-aim (wave-a-c4): the sweep moved to bootcheck/src/choreo.rs.
    #[test]
    fn r38_2_gen2_reclaim_verdicts_source_pin() {
        let src = flat(&read_anchor(CHOREO));
        for needle in [
            "(\"gpu\",0x2000u64)",
            "(\"kbd\",0x2800)",
            "(\"tab\",0x3000)",
            "anchorrevoked\\n",
            "re-claimgen=",
            "re-claimFAILED\\n",
            "spec.anchor_base+spec.requests.len()asu64+ridxasu64",
            "for_in0..64",
            "cnode_revoke(PT_DRAIN_SLOT)",
            "PT_I2D_RECLAIMED",
            "device_claim_target(",
            "spec.cnode_slot",
            "rreq.base_slotasu64",
        ] {
            assert!(src.contains(needle), "choreo.rs must carry `{needle}`");
        }
        // Both the revoke sweep and the re-claim sweep iterate the
        // same (name, rid) table — gpu before kbd before tab.
        let revokes = src.match_indices("anchorrevoked\\n").count();
        assert!(
            revokes >= 1,
            "the revoke print exists ({revokes} sites)"
        );
        let reclaim_gen = src.match_indices("re-claimgen=").count();
        assert!(
            reclaim_gen >= 3,
            "e1000 + ptgpu re-claim sites present ({reclaim_gen})"
        );
    }

    // ── (v) the runner ───────────────────────────────────────────

    /// The cloned grid runner: the three virtio devices pinned at
    /// 4.0/5.0/6.0 under q35 + TCG qemu64,+svm,+npt, the
    /// intremap={0,1} posture split, the `ptgpu` feature select, the
    /// marker-chain checker and the designed timeout-124 exit.
    #[test]
    fn r38_2_runner_source_pin() {
        let src = read_anchor(RUNNER);
        for needle in [
            "virtio-gpu-pci",
            "addr=4.0",
            "virtio-keyboard-pci",
            "addr=5.0",
            "virtio-tablet-pci",
            "addr=6.0",
            "iommu_platform=on",
            "disable-legacy=on",
            "-display none",
            "qemu64,+svm,+npt",
            "intremap",
            "--init-features",
            "ptgpu",
            "check_chain",
            "iter",
        ] {
            assert!(src.contains(needle), "run-r38-2-tcg.sh must carry `{needle}`");
        }
        // The ir0 cell is the typed-refusal variant — zero sever on
        // the grown BDF set.
        assert!(
            src.contains("ir0") && src.contains("ir1"),
            "the intremap grid carries both postures"
        );
    }
}
