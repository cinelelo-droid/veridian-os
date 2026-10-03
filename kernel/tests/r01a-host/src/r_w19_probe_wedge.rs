//! Pins for lane `w19-probe-wedge` -- the virtio-pci probe wedge on
//! the post-clean-reboot tip. Root cause named to the instruction,
//! one class, TEST-DOMAIN (vmm_smoke-authored firmware tables; ZERO
//! kernel/src bytes):
//!
//!   * F-W19PW-1 (the wedge): e23461e68's `w17r_reserve_payload`
//!     publishes the staged payload spans (kernel image + initrd) as
//!     e820 RESERVED so a second boot can re-read pristine bytes --
//!     but the authored `Device(PCI0)` `_CRS` still declared the whole
//!     low aperture `DWordMemory[0x100000,0x3FFFFFFF]`. The reserves
//!     overlap that window, and Linux's `acpi_dev_filter_resource_type`
//!     drops a host-bridge window that conflicts with ANY `Reserved`
//!     iomem entry: the guest ring records `acpi PNP0A03:00: ignoring
//!     host bridge window [mem 0x00100000-0x3fffffff window]
//!     (conflicts with Reserved [mem 0x000f0000-0x00ed2fff])`, and the
//!     root bus is left with io + VGA windows only. With no MEM
//!     window, `pci_assign_unassigned_resources` cannot place BAR1/
//!     BAR3 on any virtio function (per-fn /sys resource rows: BAR0 io
//!     assigned, every MEM resource all-zero), so
//!     `pci_enable_resources`/`pci_request_selected_regions` fails and
//!     `virtio_pci_modern_probe` returns upstream of the cap map and
//!     every datapath io -- the "wedge" is a probe ERROR, not a
//!     sleeping context (pid1's hrtimer park is just the idle
//!     post-failure system).
//!   * Fix: `emit_dsdt`/`emit_all` take the plan's `ram_size` and
//!     patch the last DWordMemory descriptor's `_MIN`/`_LEN`/`_MAX` to
//!     [ram_size, 0x3FFFFFFF] -- the PCI aperture is honestly the hole
//!     above guest RAM on this model (BAR3 commits already landed at
//!     0x10003xxx), and `_MAX` is patched too so the emitted
//!     descriptor is self-consistent (`_MIN+_LEN-1 == _MAX`) for every
//!     floor (corr-w19-probe-wedge, F-W19PW-REV-4). The reserves stay
//!     load-bearing for clean reboot (the initrd span has no snapshot
//!     at all; the kernel member's snap covers only its first ~10
//!     MiB). DSDT_AML stays a byte template -- under the union its
//!     stored window is rng's static `[0x40000000,0xEFFFFFFF]`, which
//!     no floor can emit verbatim (`_LEN` is always
//!     `0x40000000-floor`, never the stored 0xB0000000), so the
//!     emitted bytes are bound by decode semantics, not template
//!     equality.
//!
//! Canonical evidence:
//! `kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::acpi;

    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W19_PROBE_WEDGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-probe-wedge.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w19_probe_wedge.rs";

    // ---- F-W19PW-1: the _CRS window floor ------------------------

    /// The emit path patches the last DWordMemory descriptor's
    /// _MIN/_LEN/_MAX from the caller's floor: `emit_dsdt` takes
    /// `crs_mem_min`, writes it at the template offsets, and the
    /// saturating length keeps `[floor, 0x3FFFFFFF]` honest -- with
    /// `_MAX` patched to the same ceiling the descriptor is
    /// self-consistent for every floor (corr-w19-probe-wedge added
    /// the `CRS_MEM_WIN_MAX_OFF` write per F-W19PW-REV-4).
    #[test]
    fn crs_window_floor_is_patched() {
        let src = read_anchor(ACPI_RS);
        for needle in [
            "const CRS_MEM_WIN_MIN_OFF: usize = 137;",
            "const CRS_MEM_WIN_LEN_OFF: usize = 149;",
            "const CRS_MEM_WIN_MAX_OFF: usize = 141;",
            "const CRS_MEM_WIN_MAX: u64 = 0x3FFF_FFFF;",
            "pub fn emit_dsdt(out: &mut [u8; DSDT_LEN], crs_mem_min: u64)",
            "put_u32(body, CRS_MEM_WIN_MIN_OFF, crs_mem_min as u32);",
            "(CRS_MEM_WIN_MAX + 1).saturating_sub(crs_mem_min) as u32,",
            "put_u32(body, CRS_MEM_WIN_MAX_OFF, CRS_MEM_WIN_MAX as u32);",
            "crs_mem_min: u64,",
        ] {
            assert!(src.contains(needle), "acpi.rs lost {needle}");
        }
    }

    /// Emitted bytes: `_MIN` tracks the caller's floor, `_LEN` is
    /// `0x40000000 - floor`, `_MAX` is the pinned 0x3FFFFFFF ceiling
    /// -- so the emitted descriptor is self-consistent
    /// (`_MIN+_LEN-1 == _MAX`) and the aperture sits above guest RAM,
    /// the shape that survives the payload e820 reserves. Byte-
    /// equality with `DSDT_AML` is NOT asserted: under the union the
    /// template's stored window is rng's `[0x40000000,0xEFFFFFFF]`
    /// and no floor can reproduce its `_LEN` (0xB0000000 is never
    /// `0x40000000 - floor`). /* Re-aim (corr-w19-probe-wedge):
    /// template equality -> decode semantics, per
    /// REVIEW-W19-PROBE-WEDGE F-W19PW-REV-1; `_MAX` now emitted
    /// patched per F-W19PW-REV-4. */
    #[test]
    fn emitted_window_tracks_the_floor() {
        let mut image = [0u8; acpi::ACPI_IMAGE_LEN];
        for floor in [0x10_0000u64, 0x1000_0000] {
            acpi::emit_all(&mut image, 0xF0000, &[0], floor).expect("emit");
            let body = &image[0x500 + 36..0x500 + 36 + acpi::DSDT_AML.len()];
            // Last DWordMemory: _MIN @137, _MAX @141, _LEN @149.
            let min = u32::from_le_bytes([body[137], body[138], body[139], body[140]]);
            let max = u32::from_le_bytes([body[141], body[142], body[143], body[144]]);
            let len = u32::from_le_bytes([body[149], body[150], body[151], body[152]]);
            assert_eq!(min as u64, floor, "window floor is the emit arg");
            assert_eq!(max, 0x3FFF_FFFF, "window ceiling pinned + emitted");
            assert_eq!(len as u64, 0x4000_0000 - floor, "len = ceiling + 1 - floor");
            assert_eq!(
                min as u64 + len as u64 - 1,
                max as u64,
                "descriptor self-consistent: _MIN+_LEN-1 == _MAX"
            );
        }
    }

    /// The reserves stay -- they are load-bearing for the clean-
    /// reboot second boot (initrd bytes are never snapshotted; the
    /// guest allocator must keep them pristine). Both zpage builds
    /// still call `w17r_reserve_payload`, and both `emit_all` sites
    /// pass the plan's `ram_size` as the window floor.
    #[test]
    fn reserves_kept_window_floored() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.matches("w17r_reserve_payload(").count() >= 3,
            "w17r_reserve_payload def + both zpage builds must stay"
        );
        // Both emit sites pass plan.ram_size (the restage site wraps
        // across lines, so pin the call body positionally).
        let sites: Vec<usize> = leg
            .match_indices("acpi::emit_all(")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(sites.len(), 2, "two emit_all call sites in the leg");
        for s in sites {
            let body = &leg[s..(s + 400).min(leg.len())];
            let call = &body[..body.find(')').unwrap_or(400).min(400)];
            assert!(
                call.contains("plan.ram_size"),
                "emit_all site must pass plan.ram_size"
            );
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The canonical carrier log records the un-wedged probe end to
    /// end: the root bus keeps its MEM window (no "ignoring host
    /// bridge window" line), BAR3 commits land for all three
    /// functions, datapath io is non-zero on blk AND net, and the
    /// run closes through teardown.
    #[test]
    fn log_records_the_unwedged_probe() {
        let log = read_anchor(LOG);
        for needle in [
            "bar3 committed",
            "w15net done:",
            "w17 blk done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        assert!(
            !log.contains("ignoring host bridge window"),
            "the _CRS window was still dropped -- wedge persists"
        );
        assert!(
            !log.contains("w15 park bound"),
            "the w15 park bound fired -- the park is still live"
        );
        // Datapath io is non-zero on net AND blk -- the wedge's
        // io=0,0 shape is gone.
        let io_field = |line: &str| -> (u64, u64) {
            let at = line.find(" io=").expect("io= field");
            let mut it = line[at + 4..].split(',');
            let a = it.next().unwrap_or("0").parse().unwrap_or(0);
            let b = it
                .next()
                .map(|s| s.split(' ').next().unwrap_or("0"))
                .unwrap_or("0")
                .parse()
                .unwrap_or(0);
            (a, b)
        };
        for tag in ["w15net done:", "w17 blk done:"] {
            let line = log
                .lines()
                .filter(|l| l.contains(tag))
                .last()
                .unwrap_or_else(|| panic!("missing {tag} census"));
            let (io_wr, io_rd) = io_field(line);
            assert!(
                io_wr > 0 && io_rd > 0,
                "{tag} io={io_wr},{io_rd} -- the wedge's io=0,0 shape is back"
            );
        }
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w17r_reserve_payload",
            "acpi_dev_filter_resource_type",
            "ignoring host bridge window",
            "crs_mem_min",
            "ram_size",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log,
    /// US-ASCII authored bytes.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-probe-wedge |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w19_probe_wedge\"",
            "\"| w19-probe-wedge |\"",
            "pub mod r_w19_probe_wedge;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w19-probe-wedge", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w19-probe-wedge/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w19_probe_wedge;"));
        assert!(successor_admits("| w19-probe-wedge |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
    }
}
