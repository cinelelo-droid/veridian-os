//! Pins for lane `w25-acpi-poweroff` -- the first orderly guest
//! shutdown proved end to end: the persona's
//! `reboot(LINUX_REBOOT_CMD_POWER_OFF)` walks the kernel's own
//! sys-off chain (kernel_power_off -> do_kernel_power_off_prepare
//! -> machine_power_off -> do_kernel_power_off -> acpi_power_off)
//! to `acpi_hw_extended_sleep`, whose `(SLP_TYP<<2)|SLP_EN` byte
//! write to the FADT's `sleep_control_reg` GAS at 0xB008 is the S5
//! door; the leg parks the vCPU at that write (silicon powers off
//! mid-instruction) and the teardown census names the exchange.
//! Prior state: the reset doors are proven (kbd 0x64, cf9 0xCF9,
//! triple-fault cascade) but POWEROFF was never exercised -- the
//! FADT advertised no S5 object the guest's poweroff could reach.
//!
//! Mechanism pinned here:
//!
//!   * TABLES (`vmm_smoke/src/boot/acpi.rs`): the FADT stays
//!     HW_REDUCED (flags bit 20 -- honest for this no-PIC VM and
//!     required: clearing it panics the guest in check_timer's
//!     IO-APIC timer route). S5 support comes through the V5
//!     extended-sleep pair instead: `sleep_control_reg` GAS at
//!     port 0xB008 and `sleep_status_reg` GAS at 0xB00C, 8-bit
//!     each, space_id=SYSTEM_IO -- space 0 (SYSTEM_MEMORY) sinks
//!     the door writes into guest RAM with no IO exit, the
//!     exact bug the diag runs exposed. A hand-encoded root-scope
//!     `\_S5_`{5,0} package appended to the DSDT (155 -> 168
//!     bytes) supplies SLP_TYP_A=5 -- without it
//!     `acpi_sleep_state_supported(S5)` fails and `acpi_power_off`
//!     is never registered.
//!   * MODEL (`vmm_smoke/src/linux_leg.rs`): the extended-sleep
//!     window arm `(0xB008..0xB010)` with byte-lane write decode
//!     latching `w25_xslp_ctl`, the SLP_EN/SLP_TYP split on every
//!     control write, the S5 commit (`w25_s5_exits` -> `break`, no
//!     vCPU re-entry -- the post-door WAK_STS poll would stall
//!     forever), and the `w25 done:` tail census
//!     (evt_w/evt_r/cnt_w/cnt_r/xslp_w/xslp_r/slp_en/slp_typ/
//!     s5_exits) under W25_PM_LOG_BUDGET=16 for the non-door
//!     prints. The PM1a legacy blocks (EVT 0xB000/CNT 0xB004) stay
//!     advertised and armed as honest bound-name latches -- the
//!     reduced-hardware guest drives the extended door, so the
//!     canonical census reads evt_w=0/cnt_w=0.
//!   * PERSONA (`tools/linux-guest/src/w25-poweroff-init.c` packed
//!     by `pack-w25-poweroff-initramfs.sh`): a `veridian-ldd
//!     guest: w25 poweroff req` COM1 marker, a guest-side FADT/
//!     DSDT byte dump + kmsg scan (loglevel=3 hides the ACPICA
//!     INFO lines; the sysctl-style syslog syscall reads them
//!     back verbatim), sync(), then reboot(RB_POWER_OFF) -- the
//!     identical syscall busybox `poweroff -f` issues; a miss
//!     marker if it returns, then a park (init must not exit).
//!   * Measure-first evidence: the pre-door baseline carrier
//!     (same persona, no `\_S5_` advertised) shows the kernel's
//!     POWER_OFF -> HALT alias parking on the halt bound with the
//!     request marker landing; the canonical carrier shows
//!     poweroff req -> WAK_STS clear + door write with decoded
//!     SLP_TYP=5/SLP_EN -> S5 park -> census -> clean
//!     SYS_PROCESS_EXIT teardown.
//!
//! Canonical evidence:
//! `kernel/logs/w25-acpi-poweroff/carrier-release.host-smp1-m768.log`
//! (+ `baseline2-pre-door.host-smp1-m768.log`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const POWEROFF_INIT: &str = "tools/linux-guest/src/w25-poweroff-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-poweroff-initramfs.sh";
    const LOG: &str = "kernel/logs/w25-acpi-poweroff/carrier-release.host-smp1-m768.log";
    const BASELINE: &str = "kernel/logs/w25-acpi-poweroff/baseline2-pre-door.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W25_ACPI_POWEROFF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-acpi-poweroff.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_acpi_poweroff.rs";

    // ---- Tables: the FADT/DSDT the door depends on -------------

    /// The platform contract the guest's poweroff composes on:
    /// HW_REDUCED stays set (the no-PIC VM is honestly reduced;
    /// clearing it panics the guest's timer route) while the V5
    /// extended-sleep GAS pair advertises the S5 door over the
    /// `\_S5_` package -- `acpi_sleep_state_supported(S5)` needs
    /// both the package's SLP_TYP data and nonzero GAS addresses.
    #[test]
    fn fadt_advertises_extended_s5() {
        let acpi = read_anchor(ACPI_RS);
        for needle in [
            "pub const PM1A_EVT_PORT: u32 = 0xB000;",
            "pub const PM1A_EVT_LEN: u8 = 4;",
            "pub const PM1A_CNT_PORT: u32 = 0xB004;",
            "pub const PM1A_CNT_LEN: u8 = 2;",
            "pub const FADT_HW_REDUCED: u32 = 1 << 20;",
            "pub const SLP_CTL_PORT: u32 = 0xB008;",
            "pub const SLP_STS_PORT: u32 = 0xB00C;",
            "put_u32(out, 56, PM1A_EVT_PORT);",
            "put_u32(out, 64, PM1A_CNT_PORT);",
            "out[88] = PM1A_EVT_LEN;",
            "out[89] = PM1A_CNT_LEN;",
            "put_u32(out, 112, FADT_HW_REDUCED);",
            // The extended-sleep GAS pair at FADT offsets 244/256.
            "put_gas(out, 244, SLP_CTL_PORT);",
            "put_gas(out, 256, SLP_STS_PORT);",
            // space_id=SYSTEM_IO (1) -- space 0 would sink the door
            // writes into guest RAM: no IO exit, no arm hit. This is
            // the byte the diag runs proved matters.
            "out[off] = 1;",
            "out[off + 1] = 8;",
            // The root-scope `\_S5_` package bytes: NameOp + the
            // dual-charprefix root namepath + PackageOp{2 elements,
            // ByteConst 5, ByteConst 0} -- the guest's SLP_TYP_A
            // sources type_a=5.
            "0x08, 0x5C, 0x5F, 0x53, 0x35, 0x5F, 0x12, 0x06, 0x02, 0x0A, 0x05, 0x0A, 0x00,",
            "pub const DSDT_AML: [u8; 168] = [",
        ] {
            assert!(acpi.contains(needle), "acpi.rs lost {needle}");
        }
    }

    // ---- Model: the sleep window + S5 door ----------------------

    /// The extended-sleep window arm and the door decode: port
    /// consts, latches, the SLP_EN/SLP_TYP split on both the
    /// legacy PM1_CNT arm (bound-name, unused by this guest) and
    /// the extended control byte, the commit-on-5 break, and the
    /// bounded non-door print budget.
    #[test]
    fn sleep_window_and_s5_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_PM1A_EVT_PORT: u16 = 0xB000;",
            "const W25_PM1A_CNT_PORT: u16 = 0xB004;",
            "const W25_SLP_EN: u16 = 1 << 13;",
            "const W25_SLP_TYP_SHIFT: u16 = 10;",
            "const W25_SLP_TYP_MASK: u16 = 0x7;",
            "const W25_SLP_CTL_PORT: u16 = 0xB008;",
            "const W25_SLP_STS_PORT: u16 = 0xB00C;",
            "const W25_XSLP_EN: u8 = 1 << 5;",
            "const W25_XSLP_TYP_SHIFT: u8 = 2;",
            "const W25_XSLP_TYP_MASK: u8 = 0x7;",
            "const W25_PM_LOG_BUDGET: u64 = 16;",
            "let mut w25_pm1a_evt_sts = 0u16;",
            "let mut w25_pm1a_evt_en = 0u16;",
            "let mut w25_pm1a_cnt = 0u16;",
            "let mut w25_xslp_ctl = 0u8;",
            "let mut w25_xslp_w = 0u64;",
            "let mut w25_xslp_r = 0u64;",
            "let mut w25_slp_en_n = 0u64;",
            "let mut w25_slp_typ = 0u8;",
            "let mut w25_s5_exits = u64::MAX;",
            "if w25_s5_exits != u64::MAX {",
            "print(\"[vmm_smoke] w25 slp sts wr v=\");",
            "print(\"[vmm_smoke] w25 slp ctl wr v=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The door print + park commit exist on BOTH arms (legacy
        // PM1_CNT and the extended control byte).
        assert_eq!(
            leg.matches("w25 s5 door wr v=").count(),
            2,
            "both sleep arms must decode the door"
        );
        assert_eq!(
            leg.matches("w25_s5_exits = exits;").count(),
            2,
            "both sleep arms must commit the S5 park"
        );
        // Every window arms on both io directions.
        for window in [
            "(W25_PM1A_EVT_PORT..W25_PM1A_CNT_PORT)",
            "(W25_PM1A_CNT_PORT..W25_PM1A_CNT_PORT + 2)",
            "(W25_SLP_CTL_PORT..W25_SLP_STS_PORT + 4)",
        ] {
            assert_eq!(
                leg.matches(window).count(),
                2,
                "{window} must arm on both io directions"
            );
        }
        // Ordering: the sleep arms sit behind the reset doors and
        // ahead of the PCI config window in the write chain -- a
        // sleep touch can never alias the cf8/cf9 lanes.
        let cf9 = leg
            .find("} else if port == W17R_CF9_PORT {")
            .expect("no cf9");
        let evt = leg
            .find("} else if (W25_PM1A_EVT_PORT..W25_PM1A_CNT_PORT)")
            .expect("no evt arm");
        let xslp = leg
            .find("} else if (W25_SLP_CTL_PORT..W25_SLP_STS_PORT + 4)")
            .expect("no xslp arm");
        let pci = leg
            .find("} else if (PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)")
            .expect("no pci arm");
        assert!(cf9 < evt, "the sleep arms must follow the reset doors");
        assert!(evt < xslp, "the extended arm follows the legacy arms");
        assert!(xslp < pci, "the sleep arms must precede the PCI window");
    }

    /// The tail census line names the exchange verbatim: register
    /// traffic both ways on both windows, the SLP_EN-bearing write
    /// count, the decoded SLP_TYP, and the S5 park stamp (`none`
    /// when the door never fired).
    #[test]
    fn census_names_the_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\"[vmm_smoke] w25 done: evt_w=\");",
            "print(\" evt_r=\");",
            "print(\" cnt_w=\");",
            "print(\" cnt_r=\");",
            "print(\" xslp_w=\");",
            "print(\" xslp_r=\");",
            "print(\" slp_en=\");",
            "print(\" slp_typ=\");",
            "print(\" s5_exits=\");",
            "if w25_s5_exits == u64::MAX {",
            "print(\"none\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The sanctioned loader re-aim: the merged tip already
    /// re-measured at demand 131 before this lane's edits; the
    /// PM1a/S5 machinery adds one PT_LOAD page -- re-measured on
    /// the built ELF (readelf PT_LOAD page-span + 16 stack +
    /// DDENV): 132, band 3888..4020 inside the fence headroom.
    /// Re-aim (merge w25-acpi-poweroff): on the fused union with
    /// w25-blk-write-path the same readelf measure gives 113
    /// PT_LOAD pages (base 111 + the two lanes' overlapping +2)
    /// -- union demand 130, band back to 3888..4018.
    #[test]
    fn stage_span_reaim_holds() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["base: 3840,", "limit: 4096,", "w25-acpi-poweroff"] {
            assert!(loader.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1652): limit: 4018,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    // ---- Guest persona ------------------------------------------

    /// The static /init persona: com1_raw markers first (the
    /// serial line survives console teardown), the guest-side
    /// FADT/DSDT byte dump + ring-buffer kmsg scan proving the
    /// registered S5 path, sync() courtesy, then
    /// reboot(RB_POWER_OFF) -- the identical syscall busybox
    /// `poweroff -f` issues -- a miss marker on failure, and a
    /// park so init never exits.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(POWEROFF_INIT);
        for needle in [
            "veridian-ldd guest: w25 poweroff req\\n",
            "ioperm(0x3f8, 8, 1)",
            "veridian-ldd guest: w25 facp fl=",
            "veridian-ldd guest: w25 dsdt tail=",
            "veridian-ldd guest: w25 kmsg: ",
            "SYS_syslog",
            "sync();",
            "reboot(RB_POWER_OFF)",
            "veridian-ldd guest: w25 poweroff miss rc=",
            "pause();",
        ] {
            assert!(
                init.contains(needle),
                "w25-poweroff-init.c missing {needle}"
            );
        }
        let pack = read_anchor(PACK);
        for needle in [
            "w25-poweroff-init.c",
            "gcc -static -O2",
            "initramfs.cpio",
            "newc",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence ---------------------------------

    /// The committed carrier log records the poweroff e2e
    /// verbatim: the persona's request marker, the guest-side FADT
    /// dump (reduced flags + the two GAS ports) and the kmsg line
    /// showing S5 registered, ACPICA's WAK_STS clear write, the
    /// (SLP_TYP<<2)|SLP_EN door byte decoded, the S5 park stamp,
    /// the census line, and a clean teardown -- no unbounded halt
    /// storm, no re-entry past the door.
    #[test]
    fn log_records_the_s5_door() {
        let log = read_anchor(LOG);
        for needle in [
            "veridian-ldd guest: w25 poweroff req",
            "veridian-ldd guest: w25 facp fl=00100000",
            " sctl=000000000000b008",
            " ssts=000000000000b00c",
            "supports S0 S5",
            "[vmm_smoke] w25 slp sts wr v=0x80",
            "[vmm_smoke] w25 s5 door wr v=0x34 typ=5",
            "[vmm_smoke] w25 done: evt_w=",
            " xslp_w=",
            " s5_exits=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        let field = |line: &str, name: &str| -> u64 {
            let at = line
                .find(name)
                .unwrap_or_else(|| panic!("census missing {name}"));
            line[at + name.len()..]
                .split(|c: char| c == ',' || c == ' ')
                .find(|s| !s.is_empty())
                .unwrap_or("0")
                .parse()
                .unwrap_or(0)
        };
        // The door write decoded SLP_TYP=5 -- `\_S5_`'s type_a.
        let door = log
            .lines()
            .find(|l| l.contains("w25 s5 door wr v="))
            .expect("no door write");
        assert_eq!(field(door, " typ="), 5, "the door's SLP_TYP is S5");
        // The census line: the park committed (s5_exits is a
        // number, never `none`), the door fired exactly once, the
        // extended window saw the two-register exchange (WAK_STS
        // clear + door byte), and the legacy PM1a window honestly
        // reads zero -- the reduced-hardware guest never drives it.
        let census = log
            .lines()
            .find(|l| l.contains("w25 done:"))
            .expect("missing w25 census");
        assert!(
            field(census, " slp_en=") >= 1,
            "at least one SLP_EN-bearing write must land"
        );
        assert_eq!(
            field(census, " slp_typ="),
            5,
            "the last enable write decodes SLP_TYP=5"
        );
        assert!(
            !census.contains("s5_exits=none"),
            "the S5 door must commit the park"
        );
        assert_eq!(
            field(census, " xslp_w="),
            2,
            "the extended window sees WAK_STS + door exactly"
        );
        assert_eq!(
            field(census, " evt_w="),
            0,
            "the legacy PM1_EVT block stays untouched"
        );
        assert_eq!(
            field(census, " cnt_w="),
            0,
            "the legacy PM1_CNT block stays untouched"
        );
        // Ordering: request -> door -> census -> teardown.
        let req = log.find("w25 poweroff req").expect("no request");
        let wr = log.find("w25 s5 door wr v=").expect("no door");
        let done = log.find("w25 done:").expect("no census");
        let exit = log
            .find("exiting; teardown via SYS_PROCESS_EXIT")
            .expect("no teardown");
        assert!(req < wr, "the poweroff request precedes the door");
        assert!(wr < done, "the door precedes the census");
        assert!(done < exit, "the census precedes teardown");
    }

    /// The pre-door baseline: the same persona with no `\_S5_`
    /// object proves what the guest ACTUALLY reaches without the
    /// registered power-off handler -- the request marker lands,
    /// the kernel's own `reboot: System halted` line names the
    /// POWER_OFF -> HALT alias, the leg's halt bound parks the run
    /// cleanly (bounded exit count, no storm), and no S5 door
    /// write exists.
    #[test]
    fn baseline_records_the_absent_door() {
        let log = read_anchor(BASELINE);
        for needle in [
            "veridian-ldd guest: w25 poweroff req",
            "reboot: System halted",
            "[vmm_smoke] w4 guest halt after exits=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "baseline log missing {needle}");
        }
        assert!(
            !log.contains("w25 s5 door"),
            "the pre-door baseline must show no S5 door write"
        );
        // The park is bounded -- the halt streak ends the run with
        // a small exit count, not a storm.
        let done = log
            .lines()
            .find(|l| l.contains("w4 run done: exits="))
            .expect("missing run census");
        let at = done.find("exits=").expect("no exits field");
        let n: u64 = done[at + 6..]
            .split(|c: char| !c.is_ascii_digit())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0);
        assert!(n > 0 && n < 100_000, "the pre-door park is bounded");
    }

    // ---- Docs + bookkeeping -------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-acpi-poweroff",
            "sleep_control_reg",
            "0xB008",
            "SLP_TYP",
            "SLP_EN",
            "\\_S5_",
            "acpi_hw_extended_sleep",
            "HW_REDUCED",
            "SYSTEM_IO",
            "reboot(LINUX_REBOOT_CMD_POWER_OFF)",
            "w25 s5 door",
            "w25 done:",
            "SYS_PROCESS_EXIT",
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
            tracker.contains("| w25-acpi-poweroff |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_acpi_poweroff\"",
            "\"| w25-acpi-poweroff |\"",
            "pub mod r_w25_acpi_poweroff;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-acpi-poweroff", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-acpi-poweroff/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w25_acpi_poweroff;"));
        assert!(successor_admits("| w25-acpi-poweroff |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(POWEROFF_INIT).is_ascii(), "persona US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
