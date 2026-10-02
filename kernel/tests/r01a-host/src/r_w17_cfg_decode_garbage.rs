//! Pins for lane `w17-cfg-decode-garbage` -- the model-served
//! garbage BAR high dword that briefed this lane turned out to be
//! a stale premise: the `83828e19`-high-dword garbage the guest
//! parsed as a phys and WARNed on inside `__ioremap_caller` was
//! never a cfg-decode BAR value. It was the guest's own pre-exit
//! RDX, read back as the high half of every `rdmsrq_safe` answer
//! because the RDMSR reply wrote RAX only. `w17-producer-absence`
//! (already merged into this lane's base) made the reply write
//! RDX=0 on every RAX answer, and every post-fix canonical log is
//! clean of the site. What this lane does is the honest remainder:
//!
//! * pin the decode's honesty where the garbage was blamed --
//!   behavioral pins drive `PciCf8::route`, `PciHostBridge`, and
//!   the virtio `cfg_read`/`cfg_write` BAR machinery: implemented
//!   BARs read back their written base (probe masks swapped in
//!   only while armed), unimplemented BARs read 0 and drop writes,
//!   the 64-bit high dword is its own honest slot, absent/dead-bus
//!   reads fill 0xFF, and the ext-reg field folds to the 256-byte
//!   image exactly like a real i440fx CF8/CFC pair.
//! * re-probe the carrier on the fixed tree: the fresh canonical
//!   log records zero `invalid physical address` WARN lines and
//!   a frontier past every prior w17 canonical -- the guest boots
//!   into USERSPACE, the pfprobe overlay payload completes, and
//!   the run closes at the `w15 post-userspace bound` -- with the
//!   virtio census line quoted verbatim for the bind question.
//!
//! Canonical evidence:
//! `kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::pcihost::{PciCf8, PciFunc, PciHostBridge, PciRoute};
    use crate::vmm_virtio::pci as vpci;
    use crate::vmm_virtio::rng::{RngDeviceCfg, VirtioRng};

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NEW_LOG: &str = "kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_CFG_DECODE_GARBAGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w17-cfg-decode-garbage.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// A type-1 CONFIG_ADDRESS dword: enable + bus/dev/func/reg.
    fn addr(bus: u8, dev: u8, func: u8, reg: u8) -> u32 {
        0x8000_0000
            | (u32::from(bus) << 16)
            | (u32::from(dev) << 11)
            | (u32::from(func) << 8)
            | u32::from(reg)
    }

    /// An rng device -- the cheapest virtio-pci model to build; the
    /// BAR machinery under test is shared across blk/net/rng.
    fn rdev() -> VirtioRng<'static> {
        let cfg = Box::leak(Box::new(RngDeviceCfg::new()));
        VirtioRng::new(cfg, 8, 0x20_0000)
    }

    /// The CF8 route serves honest targets: our four mounted
    /// functions decode to their PciFunc + effective offset; every
    /// unmounted bus/dev/func routes Absent (dead-bus 0xFF reads,
    /// dropped writes); a clear enable routes Disabled.
    #[test]
    fn cf8_route_serves_honest_targets() {
        let mut cf8 = PciCf8::new();
        for (dev, want) in [
            (0u8, PciFunc::HostBridge),
            (2, PciFunc::VirtioBlk),
            (3, PciFunc::VirtioNet),
            (4, PciFunc::VirtioRng),
        ] {
            cf8.write(0, 4, addr(0, dev, 0, 0x14));
            match cf8.route(0) {
                PciRoute::Function(f, off) => {
                    assert!(f == want && off == 0x14, "dev {dev} routed {f:?}@{off:#x}");
                }
                other => panic!("dev {dev} routed {other:?}, expected Function"),
            }
        }
        // Unmounted topology: absent devs, func != 0, bus != 0.
        for (bus, dev, func) in [(0, 1, 0), (0, 5, 0), (0, 31, 0), (0, 2, 1), (7, 2, 0)] {
            cf8.write(0, 4, addr(bus, dev, func, 0));
            assert!(
                matches!(cf8.route(0), PciRoute::Absent),
                "bus {bus} dev {dev} func {func} must route Absent"
            );
        }
        // A disabled latch routes Disabled for any address.
        cf8.write(0, 4, addr(0, 2, 0, 0) & !0x8000_0000);
        assert!(matches!(cf8.route(0), PciRoute::Disabled));
    }

    /// The ext-register field folds onto the 256-byte image: CF8
    /// bits 27:24 (config offset [11:8]) latch in the dword but the
    /// effective offset is `reg() + cfc_off` with `reg()` masked to
    /// the low byte -- a real i440fx aliases ext-space reads this
    /// same way (the guest's `pci_ext_cfg_is_aliased` quirk copes).
    /// No phantom space is served.
    #[test]
    fn cf8_ext_reg_folds_like_i440fx() {
        let mut cf8 = PciCf8::new();
        // Guest-style ext access: reg low byte 0x08 plus ext nibble
        // 0x1 in bits 27:24 would name offset 0x108 on ECAM -- on
        // the CF8/CFC pair it lands on offset 0x08.
        cf8.write(0, 4, addr(0, 2, 0, 0x08) | (1 << 24));
        assert_eq!(cf8.reg(), 0x08, "reg field is the low byte only");
        match cf8.route(0) {
            PciRoute::Function(PciFunc::VirtioBlk, off) => {
                assert_eq!(off, 0x08, "ext field must fold, not invent space");
            }
            other => panic!("unexpected route {other:?}"),
        }
        // The same decode at a CFC-window offset composes linearly.
        match cf8.route(3) {
            PciRoute::Function(PciFunc::VirtioBlk, off) => assert_eq!(off, 0x0B),
            other => panic!("unexpected route {other:?}"),
        }
    }

    /// The host bridge image is honest: the 82441FX identity pair,
    /// class byte, the QEMU-shaped subsystem pair, the 0xFF INTx
    /// line; BAR space (it has none) reads 0; writable lanes latch,
    /// read-only writes drop and count.
    #[test]
    fn host_bridge_image_serves_honest_values() {
        let mut hb = PciHostBridge::new();
        assert_eq!(hb.cfg_read(0x00, 4).unwrap() & 0xFFFF, 0x8086);
        assert_eq!(hb.cfg_read(0x00, 4).unwrap() >> 16, 0x1237);
        assert_eq!(hb.cfg_read(0x0B, 1).unwrap(), 0x06, "bridge class");
        assert_eq!(hb.cfg_read(0x3C, 1).unwrap(), 0xFF, "unwired INTx line");
        // No BARs: 0x10..0x28 is all zero on both read and write-back.
        for off in (0x10u16..0x28).step_by(4) {
            assert_eq!(hb.cfg_read(off, 4).unwrap(), 0, "BAR window at {off:#x}");
            hb.cfg_write(off, 4, 0xDEAD_BEEF).unwrap();
            assert_eq!(
                hb.cfg_read(off, 4).unwrap(),
                0,
                "BAR write at {off:#x} must drop"
            );
        }
        assert!(hb.ro_writes() > 0, "dropped writes count");
        // A writable lane does latch (IRQ line).
        hb.cfg_write(0x3C, 1, 0x0B).unwrap();
        assert_eq!(hb.cfg_read(0x3C, 1).unwrap(), 0x0B);
    }

    /// The virtio BAR slots are honest end to end: reset shows only
    /// the seeded type bits; a written base reads back with its type
    /// bits; an unimplemented BAR drops the write and reads 0; the
    /// 64-bit notify BAR's high dword is an honest separate slot;
    /// and probe mode serves the size mask only while armed.
    #[test]
    fn virtio_bar_slots_serve_honest_values() {
        let mut d = rdev();
        // Reset: BAR0 carries the I/O-space type bit, BAR1 (notify)
        // the 64-bit type bit; BAR4/BAR5 are unimplemented zeros.
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(), 0x01);
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap(), 0x04);
        for off in [vpci::CFG_BAR0 as u16 + 16, vpci::CFG_BAR0 as u16 + 20] {
            assert_eq!(d.cfg_read(off, 4).unwrap(), 0, "BAR window {off:#x}");
            d.cfg_write(off, 4, 0xFFFF_FFFF).unwrap();
            assert_eq!(
                d.cfg_read(off, 4).unwrap(),
                0,
                "unimplemented BAR {off:#x} must read 0"
            );
        }
        // BAR0 (I/O space): program a base; read-back keeps the type bit.
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, 0x0000_C000).unwrap();
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(), 0x0000_C001);
        // BAR1+BAR2 (64-bit notify): both dwords are honest slots --
        // the high dword is where the lane's garbage was blamed.
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, 0x8000_0000)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, 0x0000_0042)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap(),
            0x8000_0004
        );
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 8, 4).unwrap(),
            0x0000_0042
        );
    }

    /// Probe semantics: an all-address-bits write arms the size
    /// mask (with type bits on the low dword); the very next read
    /// serves the mask; a base write clears the arm and the written
    /// value comes back. The high dword of a 64-bit BAR probes as
    /// the mask's upper half -- never garbage.
    #[test]
    fn virtio_bar_probe_serves_mask_then_base() {
        let mut d = rdev();
        // ARM BAR0's probe, read the mask, then commit a base.
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, 0xFFFF_FFFF).unwrap();
        let mask = d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap();
        assert_eq!(mask & 1, 0x01, "I/O type bit rides the mask");
        assert_ne!(mask & !1, 0, "mask is nonzero while armed");
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, 0x0000_C000).unwrap();
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(), 0x0000_C001);
        // ARM the 64-bit notify BAR via its low dword; the high
        // dword's read serves the mask's upper half (all ones for a
        // <4GiB window), and a later write to the high slot stores
        // the honest value.
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, 0xFFFF_FFFF)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, 0xFFFF_FFFF)
            .unwrap();
        let lo = d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap();
        let hi = d.cfg_read(vpci::CFG_BAR0 as u16 + 8, 4).unwrap();
        assert_eq!(lo & 0x0F, 0x04, "64-bit type bits on the low dword");
        assert_eq!(hi, 0xFFFF_FFFF, "high dword probes fully writable");
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, 0x8000_0000)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, 0x0000_0042)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap(),
            0x8000_0004
        );
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 8, 4).unwrap(),
            0x0000_0042
        );
    }

    /// The guest-visible decode body is verbatim: the slot table
    /// names all four functions, the read dispatch composes each
    /// lane's answer `w << lanes*8`, and dead lanes fill 0xFF.
    #[test]
    fn cfg_decode_dispatch_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w11_cfg_decode(cf8: &pcihost::PciCf8, port: u16) -> (usize, u16)",
            "pcihost::PciFunc::VirtioBlk, off) => (0, off)",
            "pcihost::PciFunc::VirtioNet, off) => (1, off)",
            "pcihost::PciFunc::HostBridge, off) => (2, off)",
            "pcihost::PciFunc::VirtioRng, off) => (3, off)",
            "_ => (usize::MAX, 0),",
            "con::bus_in_default(u64::from(cfc_n))",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The RDMSR fix that actually closed the garbage is verbatim
    /// at this base: every RAX reply writes RDX=0 on the same pass,
    /// and the uncore-discovery mechanism comment rides it.
    #[test]
    fn rdmsr_rdx_zero_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "rdmsr lands EDX:EAX",
            "if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, 0).is_err() {",
            "stale_rdx << 32",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The RDX write must sit inside the RDMSR service after the
        // RAX reply -- not gated on the msr kind.
        let comment = leg.find("rdmsr lands EDX:EAX").expect("rdmsr RDX comment");
        let rax = leg[..comment]
            .rfind("VCPU_REG_RAX, v")
            .expect("RAX reply precedes the comment");
        assert!(comment - rax < 3000, "RAX reply too far ahead");
        let window = &leg[comment..comment + 3000];
        assert!(
            window.contains("VCPU_REG_RDX, 0"),
            "RDX clear must follow the RAX reply"
        );
    }

    /// The fresh canonical log records the lane: zero garbage-phys
    /// WARNs anywhere (head line, the 83828e19 dword, the WARN site
    /// at all), then the verbatim frontier -- initcalls run to
    /// `Freeing unused kernel image`, the ptdump rodata bound
    /// closes the run, and the virtio census answers the bind
    /// question verbatim.
    #[test]
    fn log_records_the_lane() {
        let log = read_anchor(NEW_LOG);
        // The garbage must be absent in every form it appeared.
        for needle in [
            "ioremap: invalid physical address",
            "83828e19",
            "83828e1900000000",
        ] {
            assert!(
                !log.contains(needle),
                "garbage reappeared in canonical log: {needle}"
            );
        }
        // The frontier is verbatim and further than any prior w17
        // canonical: the guest boots past initcalls into USERSPACE
        // (init_exits>0, the pfprobe overlay payload runs
        // begin->touch->touched->read->touch2->sink->continued),
        // then parks in idle and the run closes at the
        // post-userspace bound, not at any WARN/storm bound.
        for needle in [
            "veridian-ldd guest: w16 pfprobe begin",
            "veridian-ldd guest: w16 pfprobe touch va=",
            "veridian-ldd guest: w16 pfprobe touched wr",
            "veridian-ldd guest: w16 pfprobe sink=0",
            "veridian-ldd guest: w16 pfprobe continued",
            " user_exits=",
            " init_exits=",
            "[vmm_smoke] w15 post-userspace bound: ",
            "[vmm_smoke] w4 run done: exits=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // In order: init reaches userspace, pfprobe completes, the
        // kernel keeps running without a bound until the
        // post-userspace bound closes the run.
        let mut pos = 0usize;
        for needle in [
            "pfprobe begin",
            "pfprobe continued",
            "w15 post-userspace bound:",
            "w4 run done: exits=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The userspace evidence is nonzero in the done line.
        let done = log
            .find("[vmm_smoke] w15 done: kernel_hi=")
            .expect("w15 done line");
        let tail = &log[done..done + 300];
        let users = tail
            .split("user_exits=")
            .nth(1)
            .and_then(|s| {
                s.split_whitespace().next().and_then(|t| {
                    t.trim_matches(|c: char| !c.is_ascii_digit())
                        .parse::<u64>()
                        .ok()
                })
            })
            .expect("user_exits field");
        assert!(users >= 1, "user_exits stayed zero");
        // The virtio bind question has a verbatim answer: the net
        // census line is present and names the per-device fields.
        let census = log
            .rfind("[vmm_smoke] w15net done: cfg=")
            .expect("w15net census line");
        let tail = &log[census..(census + 400).min(log.len())];
        for field in ["cfg=", " io=", " dfeat=", " qpgm=", " irq="] {
            assert!(tail.contains(field), "census lost field {field}");
        }
    }

    /// Docs carry the mechanism + verdict verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "stale_rdx << 32",
            "VCPU_REG_RDX",
            "bar_owner",
            "0x83828e19",
            "pci_ext_cfg_is_aliased",
            "post-userspace bound",
            "w15net done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-cfg-decode-garbage |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w17_cfg_decode_garbage\"",
            "\"| w17-cfg-decode-garbage |\"",
            "pub mod r_w17_cfg_decode_garbage;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w17-cfg-decode-garbage", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w17-cfg-decode-garbage/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w17_cfg_decode_garbage;"));
        assert!(successor_admits("| w17-cfg-decode-garbage |"));
    }
}
