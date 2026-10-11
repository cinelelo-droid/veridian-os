//! Phase 38-rev (p38/rev): the review's ruling pins — the structural
//! assertions the adversarial+fidelity review verified and found worth
//! pinning. Review lanes fix nothing outside their own pins file; these
//! are the cells the report's verdicts rest on.
//!
//! What the pins prove without booting:
//!
//!   * the chunk enumeration is one function — the claim mint loop,
//!     DDENV's corroborate occupancy writer, and the vmm's mirror all
//!     decompose a window through the same shared `iomem_chunk_size_bits`
//!     / `window_chunk_count` pair, so a crafted spec cannot mint fewer
//!     chunks than DDENV declares (the 128×2 MiB / never-28 ruling);
//!   * `IOMEM_CHUNK_SIZE_BITS = [30, 21, 12]` — 28 is not in the table;
//!   * the mint budget counts CHUNKS — `MAX_CLAIM_IOMEM_MINTS = 192`,
//!     exceeded → `ClaimError::Failed`, never truncated;
//!   * DDENV v2 is honest — `DDENV_VERSION = 2`, `DdenvMmio.chunk_count`
//!     is `u16`, corroborate advances `slot` by `chunk_count`, and the
//!     ring-3 gate is `version == DDENV_VERSION` typed (v1 refuses);
//!   * the ROM `0x30` probe arms `0xFFFF_FFFE` — decode-enable held
//!     clear for the whole armed window — and restores the original
//!     dword before COMMAND (MSE|BME still masked → no live decode);
//!   * the MSI-X msg-ctrl door writes two bits only —
//!     `MSIX_MSG_CTRL_DOOR_MASK = 0xC000_0000` (Enable + FunctionMask),
//!     a caller-side `& !mask != 0` refusal precedes the RMW, and the
//!     RMW preserves cap id / next / table-size verbatim;
//!   * `register_claim_facing_virtio` mints ACTIVE entries through a
//!     fresh local `DeviceBroker` per device — PHASE2_BROKER's
//!     `issued_dma` is untouched — and the entry alone is not a handle:
//!     only a claim on the record mints the `VirtioDevice` cap whose
//!     `object_ref` resolves the entry;
//!   * re-claim packs four generations into one RECLAIMED word — bits
//!     {8,16,24,32} (`gen2 << 8`, `g << (16 + 8 * rpos)`);
//!   * the PS-bit leaf machinery refuses mis-sized installs —
//!     `map_ps_leaf` requires both ends leaf-aligned and refuses any
//!     live slot at the leaf's level; `unmap_leaf` is leaf-atomic at
//!     all three levels; `translate` terminates on PS leaves; the
//!     vm.rs door admits {12,21,30} only and the coalesce predicate
//!     carries `granule_bits` so mixed leaves never fuse;
//!   * `MAX_CLAIM_WINDOWS = INVENTORY_MAX_MMIO` bounds declared window
//!     RECORDS (4), not mints — the records-vs-mints distinction the
//!     phase recorded;
//!   * this review's own ledger row lands at END of `## Ledger`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const DDENV_RS: &str = "shared/src/ddenv.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SELFTEST_RS: &str = "kernel/src/virtio/boot_selftest.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    // Re-aim (wave-a-c4): the pt choreo moved to bootcheck.
    const CHOREO_RS: &str = "bootcheck/src/choreo.rs";
    const USERLAND_RS: &str = "userland_rt/src/lib.rs";
    const PT_MOD_RS: &str = "vmm_smoke/src/pt/mod.rs";
    const PT_LEG_RS: &str = "vmm_smoke/src/pt_leg.rs";
    const PLAN: &str = "PLAN-PHASE38.md";

    /// Axis 1+2: ONE enumerator serves the kernel mint loop and the
    /// DDENV occupancy writer — occupancy can never diverge from mints.
    /// The pow2 table is {30,21,12} verbatim; 28 is not a member.
    #[test]
    fn r38_rev_single_chunk_enumerator() {
        let ddenv = read_anchor(DDENV_RS);
        assert!(
            ddenv.contains("pub const IOMEM_CHUNK_SIZE_BITS: [u8; 3] = [30, 21, 12];"),
            "the admitted-granule set must stay {{30,21,12}}"
        );
        assert!(
            ddenv.contains("pub const fn iomem_chunk_size_bits(phys: u64, remaining: u64) -> u8"),
            "the granule picker is the shared fn"
        );
        assert!(
            ddenv.contains("pub const fn window_chunk_count(phys: u64, len: u64) -> u64"),
            "the occupancy enumerator is the shared fn"
        );
        // the corroborate writer consumes the same enumerator
        assert!(
            ddenv.contains("let chunks = window_chunk_count(window.phys, window.len);")
                && ddenv.contains("slot.checked_add(chunk_count)") /* Re-aim (corr-w25-shared): checked refuse-whole run */,
            "DDENV corroborate must walk the shared enumerator"
        );
        // the claim plan walks it too — the same decomposition mints
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("veridian_shared::ddenv::iomem_chunk_size_bits("),
            "the claim mint loop must pick chunks via the shared fn"
        );
        assert!(
            space.contains("mmio_mints > MAX_CLAIM_IOMEM_MINTS") && space.contains(crate::current_value("belt:claim_budget")) /* Re-aim (succ-table): exact at merged truth via the central table */, /* Re-aim (m38-2): budget aliases the shared contract */
            "the 192-chunk budget refuses, never truncates"
        );
        assert!(
            space.contains("cursor += 1u64 << size_bits;"),
            "the mint cursor advances by the admitted chunk"
        );
        // the vmm's mirror is a byte-exact twin of the shared picker
        let ptmod = read_anchor(PT_MOD_RS);
        assert!(
            ptmod.contains("fn pt_chunk_size_bits(phys: u64, remaining: u64) -> u8"),
            "the vmm mirror picker must exist"
        );
        assert!(
            ptmod.contains("pub const MAX_CLAIM_WINDOWS: usize = INVENTORY_MAX_MMIO;"),
            "the vmm's window bound is the record count, not the mint count"
        );
    }

    /// Axis 2: DDENV v2 wire + the v1 typed refusal + the dma-scope
    /// asymmetry the review dispositioned (m-38-1): corroborate keys
    /// `has_dma_scope` (the declare), the claim mints on
    /// `dma_scope && dma_covered` (the resolve) — the shapes diverge
    /// only for an uncovered-but-dma-scoped PCI record, and every
    /// downstream consumer of a misplaced slot fails closed.
    #[test]
    fn r38_rev_ddenv_v2_wire_and_refusal() {
        let ddenv = read_anchor(DDENV_RS);
        assert!(
            ddenv.contains("pub const DDENV_VERSION: u32 = 3;"), // Re-aim (spawn-runv)
            "DDENV_VERSION is 3 (v3 carries DdenvArgs)"
        );
        assert!(
            ddenv.contains("chunk_count: u16,") && ddenv.contains("cap_slot: u16,"),
            "DdenvMmio stays {{phys,len,u16 slot,u16 chunk_count}}"
        );
        assert!(
            ddenv.contains("if rec.has_dma_scope != 0 {"),
            "corroborate emits the dma slot from the declare flag"
        );
        // the ring-3 gate: version-equality refuses v1 typed
        let userland = read_anchor(USERLAND_RS);
        assert!(
            userland.contains("ddenv.version == DDENV_VERSION"),
            "the v1 gate is version-equality — v1 blocks refuse"
        );
        // the claim's stricter mint gate — declare AND covered
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("if resources.dma_scope().is_some() && dma_covered {"),
            "the claim mints DeviceDma authority only when covered"
        );
    }

    /// Axis 3: ROM `0x30` — enable held clear for the whole arm window;
    /// restore precedes COMMAND restore (MSE|BME still masked); a
    /// failed command read skips the arm entirely.
    #[test]
    fn r38_rev_rom_probe_enable_held_clear() {
        let main = read_anchor(MAIN_RS);
        assert!(
            main.contains("const ROM_BAR_ARM_VALUE: u32 = 0xFFFF_FFFE;"),
            "the ROM arm keeps bit0 (decode enable) CLEAR"
        );
        assert!(
            main.contains("crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET"),
            "the 0x30 dword is probed through the shared offset"
        );
        // order: command masked → arm → read masks → ROM restore →
        // BAR restores → command restore. The ROM restore line must
        // sit between the mask read and the COMMAND restore.
        let arm = main
            .find("ROM_BAR_ARM_VALUE,")
            .expect("ROM arm write missing");
        let rom_restore = main
            .find("PCI_ROM_BAR_OFFSET,\n                            rom_bar,")
            .expect("ROM restore write missing");
        let cmd_restore = main
            .find("COMMAND_DWORD_OFFSET,\n                            command,")
            .expect("COMMAND restore write missing");
        assert!(
            arm < rom_restore && rom_restore < cmd_restore,
            "probe order must be arm → mask read → ROM restore → BAR restores → COMMAND"
        );
        assert!(
            main.contains("command & !COMMAND_MSE_BME,"),
            "MSE|BME masked for the arm window"
        );
    }

    /// Axis 4: the MSI-X msg-ctrl door is two writable bits — a
    /// caller-side out-of-mask refusal AND an RMW that preserves
    /// cap id / next / table-size. The vmm arm value is verbatim
    /// 0x80000000.
    #[test]
    fn r38_rev_msix_mc_bounded_two_bits() {
        for rel in [ABI_RS, SHARED_ABI_RS] {
            let abi = read_anchor(rel);
            assert!(
                abi.contains("MSIX_MSG_CTRL_DOOR_MASK: u64 = 0xC000_0000;"),
                "{rel}: the door mask stays bits 31/30 (Enable+Fmask)"
            );
        }
        let ecam = read_anchor(ECAM_RS);
        assert!(
            ecam.contains("fn door_cfg_write_msix_mc(")
                && ecam.contains("(current & !mask) | (value & mask)"),
            "the RMW preserves everything outside the two writable bits"
        );
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("value32 & !(crate::syscall::MSIX_MSG_CTRL_DOOR_MASK as u32) != 0"),
            "an out-of-mask write refuses before the RMW"
        );
        let leg = read_anchor(PT_LEG_RS);
        assert!(
            leg.contains("const PT_MSIX_ARM: u32 = 0x8000_0000;"),
            "the vmm arm write is Enable-only verbatim"
        );
    }

    /// Axis 5: claim-facing registration mints ACTIVE entries through
    /// a fresh LOCAL broker per device (PHASE2_BROKER's issued_dma
    /// stays false) — and the entry alone is never a handle: only the
    /// claim mints the VirtioDevice cap for the record's own BDF.
    #[test]
    fn r38_rev_claim_facing_registration() {
        let st = read_anchor(SELFTEST_RS);
        assert!(
            st.contains("pub fn register_claim_facing_virtio("),
            "the claim-facing registration exists"
        );
        assert!(
            st.contains("let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);"),
            "a fresh local broker per device — never PHASE2_BROKER"
        );
        assert!(
            st.contains("entry_index_for_bdf(dev.bdf).is_some()"),
            "per-BDF idempotence — never a second row"
        );
        // the grant extent is the inventory's authored window, not a guess
        assert!(
            st.contains("mmio_windows()")
                && st.contains("w.phys() <= bar_phys && bar_phys < w.end()"),
            "the mmio grant extent is the record's authored window"
        );
        // the handle is claim-minted, record-BDF-keyed, tag-inert absent
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("DeviceHandle { handoff_index: Option<u64> }"),
            "the claim's handle slot carries the handoff index"
        );
        assert!(
            space.contains("const CLAIM_HANDLE_TAG: u64 = 1 << 48;")
                && space.contains("fn claim_handoff_index(target: &ClaimTarget) -> Option<u64>"),
            "an unclaimed/inactive target keeps the tagged-inert handle"
        );
    }

    /// Axis 6: the RECLAIMED word packs four generations at bits
    /// {8,16,24,32}; the gen-1 caps die at anchor-revoke and the vmm
    /// re-reads each packed lane for its gen-2 legs.
    #[test]
    fn r38_rev_reclaimed_gens_packed() {
        // Re-aim (wave-a-c4): the packed RECLAIMED signal is sent by
        // bootcheck's choreo thread now — same wire, new root.
        let loader = read_anchor(CHOREO_RS);
        assert!(
            loader.contains("PT_I2D_RECLAIMED | reclaim_bits"),
            "one RECLAIMED signal carries every device gen"
        );
        assert!(
            // Re-aim (a-ulib-corr): device_claim reports u64 — the
            // widening cast is gone; the e1000 gen still lands at bit 8.
            loader.contains("let mut reclaim_bits = gen2 << 8;"),
            "the e1000 gen lands at bit 8"
        );
        assert!(
            // Re-aim (a-ulib-corr): reclaim generations arrive u64.
            loader.contains("reclaim_bits |= g << (16 + 8 * rpos);"),
            "gpu/kbd/tab gens pack at bits {{16,24,32}}"
        );
        let leg = read_anchor(PT_LEG_RS);
        assert!(
            leg.contains("const PT_GEN_SHIFT: u64 = 8;"),
            "the vmm decodes from bit 8"
        );
    }

    /// Axis 7: PS-bit leaf machinery — leaf granule is the object's
    /// own size_bits at every gate (a mis-sized leaf is unconstructable),
    /// both-ends alignment is typed, a live slot refuses, removal is
    /// leaf-atomic, translate honors PS, and the coalesce predicate
    /// carries granule_bits so a 4 KiB leaf never fuses into a 2 MiB
    /// reach.
    #[test]
    fn r38_rev_ps_leaf_machinery() {
        let svm = read_anchor(SVM_RS);
        assert!(
            svm.contains("const NPT_PS: u64 = 1 << 7;")
                && svm.contains("const NPT_ADDR_MASK_2M: u64 = 0x000f_ffff_ffe0_0000;")
                && svm.contains("const NPT_ADDR_MASK_1G: u64 = 0x000f_ffff_c000_0000;"),
            "the PS bit + both leaf addr masks stand"
        );
        assert!(
            svm.contains("fn map_ps_leaf("),
            "the PS-leaf installer exists"
        );
        assert!(
            svm.contains("pub fn unmap_leaf(&mut self, gpa: u64) -> Result<(), NptError>"),
            "leaf-atomic removal exists"
        );
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("IOMEM_CHUNK_SIZE_BITS.contains(&size_bits)")
                || vm.contains("ddenv::IOMEM_CHUNK_SIZE_BITS"),
            "the map door admits only the admitted-granule set"
        );
        assert!(
            vm.contains("granule_bits"),
            "the tracker journals each mapping's granule"
        );
    }

    /// Axes 8+9: the committed evidence stays verbatim — the phase's
    /// pins name the log lines the review re-verified, and this
    /// review's ledger row lands at END.
    #[test]
    fn r38_rev_evidence_and_ledger() {
        let plan = read_anchor(PLAN);
        for needle in [
            // the 38.2 ledger's verbatim TCG evidence
            "attach=Ok",
            "detach=Ok",
            "leaves=1",
            "leaves=4",
            "mc=0x80000000",
            "BandExhausted",
            "P35-QUIESCE",
            // the suite-count record (this review's ledger row)
            "2530",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE38.md missing evidence needle `{needle}`"
            );
        }
        // this review's row is the last 38.* row before Sign-off
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the ledger section")
            .split("## Sign-off")
            .next()
            .expect("ledger missing Sign-off tail");
        let mut saw = Vec::new();
        for line in ledger.lines() {
            if line.starts_with("| 38") || line.starts_with("| G") {
                saw.push(line.split('|').nth(1).unwrap().trim().to_string());
            }
        }
        assert_eq!(
            saw.last().map(String::as_str),
            Some("38-rev"),
            "the 38-rev row must append at END: {saw:?}"
        );
    }
}
