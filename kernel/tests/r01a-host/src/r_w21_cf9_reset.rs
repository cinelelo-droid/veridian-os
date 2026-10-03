//! Pins for lane `w21-cf9-reset` -- the e2e wire of the two NATIVE
//! hardware reset doors: the PCI reset-control register at I/O port
//! 0xCF9 (the canonical 0x02->0x0E write sequence, what Linux emits
//! on the BOOT_CF9_SAFE arm) and the i8042 CPU-reset pulse (the 0xFE
//! command byte to port 0x64, the BOOT_KBD arm).
//!
//! THE GUEST'S OWN PATH (observed, not assumed): the stock `reboot
//! -f` never reaches either door on this image. The carrier's FADT
//! is HW-reduced (`acpi_gbl_reduced_hardware`), so reboot_init's
//! `efi_reboot_required()` gates `reboot_type = BOOT_EFI`; the door
//! loop then runs BOOT_EFI -> BOOT_BIOS (`machine_real_restart`)
//! and the real-mode teardown faults into the w17r triple latch.
//! Neither BOOT_KBD nor BOOT_CF9_SAFE is ever selected: the
//! committed w21-console-open log carries zero io exits to
//! 0x60/0x64/0x92/0xCF9 across its whole 142k-line run, and the
//! door-touch census this lane adds confirms the same on the new
//! run (no door write from the kernel's own restart chain).
//!
//! THE WIRE: a static guest probe (`tools/linux-guest/src/
//! cf9rst.c`, ioperm + inb/outb, raw-COM1 evidence) is typed into
//! the live shell by a per-generation staged script
//! (`W21_DOOR_SCRIPTS` -- gen0 `cf9rst cf9`, gen1 `cf9rst kbd`,
//! gen2 nothing so the w17 reboot driver runs unmodified). The
//! leg's CF9 arm is re-aimed to QEMU's `ich9_rst_cnt_write`
//! semantics: bit2 (FULL_RST) is the assert, `v & 4` latches the
//! request, every write shadows for readback, the 0x02 prep byte
//! no longer fires the door. A pre-dispatch touch census
//! (`w21d_*`, plus the bounded `w21rst door` trace) counts every
//! trapped touch of 0x60/0x64/0x92/0xCF9 by direction, so a byte
//! the arm shape drops still names the door it walked.
//!
//! The carrier log carries the verbatim ledger: both door writes
//! become w17r reqs (`w17r reset req cf9 v=14`, `w17r reset req
//! kbd v=254`), each commits a SYS_VM_RESET (`w17r reset commit
//! n=1 gen=1`, `n=2 gen=2`), three boot generations reach
//! userspace, and gen2's own `reboot -f` -- BOOT_EFI -> BOOT_BIOS
//! on the stock path -- spins the real-mode trampoline at
//! rip=0x9a039 (PIO exits, class=6) until the w9 tight-loop bound
//! ends the run; the third triple never composes as a counted req,
//! so the named bound is the tight-loop guard, not the door bound.
//! Every claim cites a committed line.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const POSTBUILD: &str = "tools/linux-guest/post-build.sh";
    const PROBE: &str = "tools/linux-guest/src/cf9rst.c";
    const LANE_DOC: &str = "docs/tracku/W21_CF9_RESET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w21-cf9-reset.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log";

    /// The host-side machinery: the per-generation door scripts,
    /// the phase advance at commit, both feed sites (serviced leg
    /// + park service) staged behind w20 and gating w17, the
    /// pre-dispatch touch census + bounded trace, and the census
    /// tail print.
    #[test]
    fn host_machinery() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W21_DOOR_SCRIPTS: [&[u8]; 3] = [b\"cf9rst cf9\\n\", b\"cf9rst kbd\\n\", b\"\"];",
            "let mut w21_phase = 0usize;",
            "let mut w21_script_off = 0usize;",
            "w21_phase =\n                            (w21_phase + 1).min(W21_DOOR_SCRIPTS.len() - 1);",
            "w21_script_off = 0;",
            "let w21_script =\n                    W21_DOOR_SCRIPTS[w21_phase.min(W21_DOOR_SCRIPTS.len() - 1)];",
            "queue_staged(&w21_script[w21_script_off..w21_script_off + 1])",
            "w21_script_off += n;",
            "&& w21_script_off == w21_script.len()",
            "w21_script: W21_DOOR_SCRIPTS",
            "w21_script_off: &mut w21_script_off,",
            "queue_staged(&p.w21_script[*p.w21_script_off..*p.w21_script_off + 1])",
            "&& *p.w21_script_off == p.w21_script.len()",
            "let mut w21d_d60 = 0u64;",
            "let mut w21d_krd = 0u64;",
            "let mut w21d_kwr = 0u64;",
            "let mut w21d_f92 = 0u64;",
            "let mut w21d_crd = 0u64;",
            "let mut w21d_cwr = 0u64;",
            "(0x60, _) => w21d_d60 += 1,",
            "(0x64, false) => w21d_krd += 1,",
            "(0x64, true) => w21d_kwr += 1,",
            "(0x92, _) => w21d_f92 += 1,",
            "(W17R_CF9_PORT, false) => w21d_crd += 1,",
            "(W17R_CF9_PORT, true) => w21d_cwr += 1,",
            "[vmm_smoke] w21rst door p=",
            "w21d_log < 24",
            "[vmm_smoke] w21cf9 done: d60=",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The door-arm semantics: the CF9 latch re-aimed to the ICH
    /// bit2 assert (the 0x02 prep byte shadows but does not fire),
    /// the kbd pulse arm and the status/poll read arms verbatim.
    #[test]
    fn door_arm_semantics() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W17R_KBD_PORT: u16 = 0x64;",
            "const W17R_CF9_PORT: u16 = 0xCF9;",
            "port == W17R_KBD_PORT",
            "v >= 0xF0 && v & 1 == 0",
            "w17r reset req kbd v=",
            "w17r_cf9_shadow = v;",
            "v & 4 != 0",
            "w17r reset req cf9 v=",
            "u64::from(w17r_cf9_shadow)",
            "0x04",
            "w17r reset req triple",
            "w17r_pending = true;",
            "if w17r_pending {",
            "const W17R_MAX_RESETS: u64 = 2;",
            "w17r reset commit n=",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The warm-reset map hygiene this lane proved: stale gmem
    /// routes are unmapped at commit (a gen-2 BAR3/notify commit on
    /// a gen-1 route writes into a sibling's pin frame), a moved
    /// BAR3 drops its old route before arming, and an already-armed
    /// pin re-arms only the guest-gpa bridge (its flat-window VA
    /// persists across reset -- re-mapping it is what failed every
    /// gen-2 commit before the fix).
    #[test]
    fn reset_map_hygiene() {
        let leg = read_anchor(LEG);
        for needle in [
            "let mut w11_bar3_pin_slot = 0u64;",
            "let mut w12_bar3_pin_slot = 0u64;",
            "let mut w13_bar3_pin_slot = 0u64;",
            "let _ = gmem_unmap(gmem, *bar3_gpa);",
            "let armed = *pin_slot != 0;",
            "*pin_slot = *slot;",
            "w17r stale unmap n=",
            "gmem_unmap(gmem_cptr, g)",
            "gmem_unmap(gmem_cptr, w12_notify_base + (i << 12))",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The guest-side probe: the cf9rst source (the canonical CF9
    /// sequence, the kbd wait+pulse, the raw-COM1 evidence channel,
    /// the arg dispatch) and the post-build compile stanza.
    #[test]
    fn guest_probe_mechanism() {
        let probe = read_anchor(PROBE);
        for needle in [
            "com1_raw",
            "ioperm(0x3f8, 8, 1)",
            "ioperm(0xcf9, 1, 1)",
            "ioperm(0x60, 8, 1)",
            "w21cf9 cf9 pre",
            "w21cf9 cf9 post",
            "w21cf9 kbd pre",
            "w21cf9 kbd post",
            "w21cf9 usage: cf9rst cf9|kbd",
            "outb(cur | 0x02, 0xcf9)",
            "outb(cur | 0x0e, 0xcf9)",
            "outb(0xfe, 0x64)",
            "(inb(0x64) & 0x02) != 0",
        ] {
            assert!(probe.contains(needle), "cf9rst lost {needle}");
        }
        let pb = read_anchor(POSTBUILD);
        assert!(pb.contains("cf9rst.c"), "post-build lost cf9rst");
    }

    /// The committed carrier log: both door writes reach the model
    /// (the bounded door trace + the touch census), each latches a
    /// w17r req and commits a SYS_VM_RESET, the stale-route unmap
    /// fires per commit, every post-reset generation re-arms its
    /// BAR3 pages and reaches userspace, and gen3's own reboot
    /// lands on the w9 tight-loop bound -- the stock-path triple
    /// never composes (the trampoline spins on PIO exits), which is
    /// the honest named bound for the third generation. See
    /// docs/tracku/W21_CF9_RESET.md for the evidence map.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        // The probe's raw-COM1 evidence lines (`w21cf9 cf9 pre`,
        // `w21cf9 kbd pre`) share the serial wire with the guest
        // console: they land byte-interleaved in the committed log
        // (`[guest] w21cif9 cfp9 pr=e`, `[guest] w2s1cf9 kbd`), so
        // the guest-side evidence the pins bind is the trapped-io
        // door trace + the touch census -- the literal PIO bytes.
        for needle in [
            "[vmm_smoke] w21rst door p=0xcf9 rd",
            "[vmm_smoke] w21rst door p=0xcf9 wr v=0x2",
            "[vmm_smoke] w21rst door p=0xcf9 wr v=0xe",
            "[vmm_smoke] w21rst door p=0x64 rd",
            "[vmm_smoke] w21rst door p=0x64 wr v=0xfe",
            "w17r reset req cf9 v=14",
            "w17r reset req kbd v=254",
            "[VM] SYS_VM_RESET gen=1",
            "[VM] SYS_VM_RESET gen=2",
            "w17r reset commit n=1",
            "w17r reset commit n=2",
            "w9 tight-loop bound",
            "w21cf9 done: d60=",
            "kwr=",
            "crd=",
            "cwr=",
            "w17r done: reqs=",
            "w17r stale unmap n=",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The second and third generations reach userspace behind
        // their own reset commits -- the w15 userspace pin lands
        // once per generation that boots through init.
        assert!(
            log.matches("w15 userspace").count() >= 3,
            "expected userspace on all three generations"
        );
        // The pin<->shadow bridge re-arms on every post-reset
        // commit: no `bar3 map failed` may appear after gen-1's
        // arming (gen-2 and gen-3 re-arm via the recorded pin slot).
        assert_eq!(
            log.matches("bar3 map failed").count(),
            0,
            "gen-2/gen-3 bar3 commits must re-arm, not fail"
        );
        // Exactly two commits -- one per native door -- and each
        // door's req fires exactly once.
        assert_eq!(
            log.matches("w17r reset commit n=").count(),
            2,
            "expected exactly two SYS_VM_RESET commits"
        );
        assert_eq!(
            log.matches("w17r reset req cf9 v=").count(),
            1,
            "expected exactly one cf9 door req"
        );
        assert_eq!(
            log.matches("w17r reset req kbd v=").count(),
            1,
            "expected exactly one kbd door req"
        );
    }

    /// Docs carry the stock-path answer (BOOT_EFI->BOOT_BIOS on a
    /// HW-reduced FADT -- the native doors are never selected), the
    /// door semantics, and the e2e outcome verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w21-cf9-reset",
            "0xCF9",
            "0x64",
            "cf9rst",
            "BOOT_EFI",
            "efi_reboot_required",
            "ich9_rst_cnt_write",
            "w17r reset req",
            "SYS_VM_RESET",
            "w21cf9 done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-cf9-reset |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w21_cf9_reset\"",
            "\"| w21-cf9-reset |\"",
            "pub mod r_w21_cf9_reset;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w21-cf9-reset", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w21-cf9-reset/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w21_cf9_reset.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w21_cf9_reset;"));
        assert!(successor_admits("| w21-cf9-reset |"));
    }
}
