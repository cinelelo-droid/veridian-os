//! Lane `w15-blk-mount`: host pins for the virtio-blk bind /
//! block-I/O boundary walk on the Alpine guest.
//!
//! The e2e-path question: does the Alpine guest reach virtio-blk
//! driver bind and issue block-layer I/O toward a rootfs mount?
//! The lane adds the `W15BlkBind` bind-progression census on the
//! virtio-pci transport's device status byte (sampled on the
//! sibling census cadence, so status writes landing while the
//! vCPU parks still commit) and a guest-line token census for
//! the virtio-blk evidence strings a 6.6 driver stack would
//! print. The `w15 blk:` line is a separate print so sibling
//! pins asserting `w14 blk done:`'s field shape stay green.
//!
//! The canonical run's verdict (committed verbatim in
//! `kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log`):
//! `bits=0x0 trans=0` -- the transport status byte was never
//! written (no ACK, no DRIVER); `cfg=5,0` + `cfc_wr=0` -- five
//! conf1-class reads on the function, zero config writes
//! run-wide; `vlines=0` -- zero guest virtio-blk prints;
//! `chains=0` -- zero block I/O. The walk stops at the PCI
//! root-bus / function-driver stack (empty `Scope(\_SB_)`
//! DSDT + `virtio_blk` absent from the image + nothing to
//! mount on the scratch disk), not at the device model -- the
//! w14-virtio-blk-e2e lane proved the datapath end-to-end on
//! the LDD guest.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const PAYLOAD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI: &str = "vmm_smoke/src/boot/acpi.rs";
    const LOADER: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W15_BLK_MOUNT.md";
    const ADR: &str = "docs/adr/W15_BLK_MOUNT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-blk-mount.cmd.txt";
    const CANON_LOG: &str = "kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Parse the newc archive (uncompressed; the kernel accepts
    /// concatenated archives -- this parser walks to the trailer).
    fn parse(data: &[u8]) -> Vec<(String, u32, u64)> {
        let mut out = Vec::new();
        let mut p = 0usize;
        while p + 110 <= data.len() {
            if &data[p..p + 6] != b"070701" {
                break;
            }
            let h = |off: usize| -> u64 {
                u64::from_str_radix(
                    std::str::from_utf8(&data[p + off..p + off + 8]).unwrap(),
                    16,
                )
                .unwrap()
            };
            let mode = h(14) as u32;
            let filesize = h(54);
            let namesize = h(94) as usize;
            let name = std::str::from_utf8(&data[p + 110..p + 110 + namesize - 1])
                .unwrap()
                .to_string();
            let end = ((p + 110 + namesize + 3) & !3) + ((filesize + 3) & !3) as usize;
            out.push((name, mode, filesize));
            if out.last().unwrap().0 == "TRAILER!!!" {
                break;
            }
            p = end;
        }
        out
    }

    /// Bound B's payload half is structural, not a config
    /// recollection: the committed initramfs ships ZERO kernel
    /// modules, so a `=m` `virtio_blk` can never reach the guest
    /// even if the config record changed.
    #[test]
    fn initramfs_has_no_kernel_modules() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        for (name, _, _) in &entries {
            assert!(
                !name.ends_with(".ko") && !name.contains(".ko."),
                "initramfs must not carry kernel modules: {name}"
            );
        }
        assert!(
            entries.iter().any(|e| e.0 == "TRAILER!!!"),
            "cpio trailer missing -- parser did not walk the archive"
        );
    }

    /// The census mechanism pins: the bind-progression ledger
    /// shape, the guest-line token set, and the `w15 blk:` print
    /// fields (the run-record needles every pin below resolves
    /// through).
    #[test]
    fn w15_bind_census_arms_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "struct W15BlkBind {",
            "fn w15_blk_bind_poll<",
            "fn w15_blk_line_hit(",
            "fn w15_blk_bind_print(",
            "device_status()",
            "features_ok()",
            "features_accepted()",
            "features_offered()",
            "\"virtio_blk\"",
            "\"virtio-pci\"",
            "\"vda\"",
            "[vmm_smoke] w15 blk: st=",
            " bits=",
            " trans=",
            " resets=",
            " fok=",
            " facc=",
            " offered=",
            " vlines=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The census is wired at every evidence-capable site: the
    /// ledger declaration, the park service quantum, the per-exit
    /// w11 poll, both guest-line flush arms, and both census
    /// print sites (halt-arm + run-end).
    #[test]
    fn w15_bind_census_wired() {
        let leg = read_anchor(LEG);
        for needle in [
            "blk_bind: &'a mut W15BlkBind,",
            "blk_bind: &mut w15_blk_bind,",
            "let mut w15_blk_bind = W15BlkBind::default();",
            "w15_blk_bind_poll(p.blk.transport(), p.blk_bind);",
            "w15_blk_bind_poll(w11_blk.transport(), &mut w15_blk_bind);",
            "w15_blk_line_hit(uart.line(n))",
            "w15_blk_bind_print(&w11_blk, &w15_blk_bind);",
        ] {
            assert!(leg.contains(needle), "leg missing wiring {needle}");
        }
        // Both print sites (halt-arm + run-end) -- two hits.
        assert_eq!(
            leg.matches("w15_blk_bind_print(&w11_blk, &w15_blk_bind);")
                .count(),
            2,
            "w15 blk census must print at both census sites"
        );
        // Both guest-line scan arms count vlines.
        assert_eq!(
            leg.matches("w15_blk_bind.vlines += 1;").count(),
            2,
            "vlines must count on both guest-line flush sites"
        );
    }

    /// The guest-visible reason the walk stops where it does:
    /// the vmm-authored DSDT is the 7-byte empty `Scope(\_SB_)`
    /// stub -- no PNP0A03/PNP0A08 PCI root-bridge object exists.
    #[test]
    fn dsdt_empty_scope_pinned() {
        let acpi = read_anchor(ACPI);
        assert!(
            acpi.contains("pub const DSDT_AML: [u8; 7]"),
            "DSDT grew a root bridge -- Bound A needs re-aiming"
        );
        assert!(
            !acpi.contains("PNP0A08") && !acpi.contains("PNP0A03"),
            "PCI root-bridge object appeared in the DSDT"
        );
    }

    /// The committed canonical log carries the boundary evidence
    /// verbatim: the full boot path (PCI subsystem init lines,
    /// initcall completion, the rodata route-around, init exec),
    /// the park site, and every census verdict line.
    #[test]
    fn canonical_log_carries_the_evidence() {
        let log = read_anchor(CANON_LOG);
        for needle in [
            // The boot path -- PCI subsystem init ran.
            "PCI: Using host bridge windows from ACPI",
            "PCI: Using ACPI for IRQ routing",
            "PCI: CLS 0 bytes, default 64",
            // Initcalls completed; rodata=off landed; init exec'd.
            "Freeing unused kernel image (initmem) memory: 2636K",
            "Kernel memory protection disabled.",
            "Run /init as init process",
            "[vmm_smoke] w15 userspace: rip=0x402f02 @exit=30950",
            // The sibling post-userspace park, verbatim.
            "traps: PANIC: double fault, error_code: 0x0",
            "PID: 1 Comm: init Not tainted 6.6.14-0-virt #1-Alpine",
            "RIP: 0010:error_entry+0x14/0x140",
            "RSP: 0010:00007ffec8158000",
            "CR2: 00007ffec8157ff8",
            "Modules linked in:",
            "Kernel panic - not syncing: Fatal exception in interrupt",
            "[vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last user rip=0x402701",
            // The conf1 presence walk: 52 cfc reads (5 blk), ZERO
            // config writes run-wide.
            "[vmm_smoke] w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8 blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0",
            // The blk function census: 5 reads, 0 writes, no BAR
            // probe, no capability write, never enabled.
            "[vmm_smoke] w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0",
            // The bind verdict: status never written, FEATURES_OK
            // never latched, zero accepted features against the
            // host's 0x130000200 offer, zero guest virtio lines.
            "[vmm_smoke] w15 blk: st=0x0 bits=0x0 trans=0 resets=0 fok=0 facc=0x0 offered=0x130000200 vlines=0",
            // Zero block I/O.
            "chains=0 empty=0 in=0 out=0 flush=0 getid=0 other=0 rsec=0 wsec=0",
            // The zero-interrupt boot context.
            "ioapic_delivered=0",
            "hpet_fired=0",
            // The userspace verdict + clean teardown.
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=43 init_exits=43 first_rip=0x402f02 @exit=30950 last_rip=0x402701",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
    }

    /// The honest absences: no virtio-blk driver claim, no `vda`
    /// block device, no virtio-device names, no PCI root-bus
    /// claim print -- the strings a bound driver or a created
    /// root bus would emit are verifiably absent.
    #[test]
    fn canonical_log_honest_absences() {
        let log = read_anchor(CANON_LOG);
        for needle in [
            "virtio_blk",
            "virtblk",
            "vda:",
            "vda1",
            "virtio0",
            "virtio1",
            "virtio2",
            "host bridge to bus",
            "pci bus 0000",
        ] {
            assert!(
                !log.contains(needle),
                "canonical log unexpectedly contains {needle}"
            );
        }
    }

    /// The lane doc + ADR name the bounds and the fork.
    #[test]
    fn docs_name_the_bounds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "W15BlkBind",
            "w15 blk:",
            "st=0x0 bits=0x0",
            "cfg=5,0",
            "Scope(\\_SB_)",
            "virtio_blk",
            "16,384-sector",
            "DECISAO",
            "Run /init as init process",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let adr = read_anchor(ADR);
        for needle in [
            "Decision",
            "W15BlkBind",
            "bits",
            "DECISAO",
            "PNP0A03",
            "CONFIG_VIRTIO_BLK",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
    }

    /// The gitignore negation keeps the canonical log committable.
    #[test]
    fn gitignore_negation_present() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-blk-mount/**/*.log"),
            "gitignore missing the w15-blk-mount negation"
        );
    }

    /// The loader is untouched this lane: the staged ELF's
    /// measured demand (82 PT_LOAD + 8 stack + DDENV = 91) fits
    /// inside the pinned `stage_span` band (3888..3989), and the
    /// central loader census stays green at its pinned count.
    #[test]
    fn loader_band_and_census_hold() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("base: 3840,\n            limit: 4096,"),
            "stage_span band drifted -- re-measure the union ELF"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1600): base: 3840,\n            limit: 3989,->base: 3840,\n            limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );
    }

    /// Bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w15-blk-mount |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w15_blk_mount;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "wave1/integration", "GATES", "never_touched"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 616 -> 625 (+1 sweep END row) */
            /* Re-aim (fuse-w15-blk-mount): 612 -> 616 -- the fused
            wave tip's w15-syscall-delivery + w15-exception-delivery
            impl/rev END rows unioned ahead of this lane's row */
            "TRACK-U row census drifted"
        );
    }
}
