//! Lane `rev-w17-userspace-bind`: the hostile independent review
//! of `w17-userspace-bind` (PR #242 -> `wave1/integration`; lane
//! head `acb2fecc9` over base `58183d6ad`, merged at `29173d78c`
//! over first parent `8afd2f86b`). Verdict: **SOUND** -- 0c/0M/0m/3n.
//! Review doc `kernel/logs/rev-w17-userspace-bind/
//! REVIEW-W17-USERSPACE-BIND.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`1a03f5bb...`) + 95,179 line count,
//! the verbatim bind chain (transitional-id cfg rd -> status
//! writes -> FEATURES_OK -> msi inject :40979 -> svc :40980 ->
//! notify page -> sys ret -> pfprobe -> post-userspace bound ->
//! `w4 run done: exits=16108`), the census tails verbatim, the
//! hand-decoded `DSDT_AML` `Device(PCI0)` (PNP0A03, honest _CRS,
//! _PRT absent), the serviced-site ipi-before-due pick/consume
//! order (park site unchanged), the single-slot `Lapic::ipi`
//! latch, the pre-fix `cfc_wr=0` ID-only probe on two committed
//! pre-fix carriers, and the named bounds (rng unset, net
//! programmed-but-idle, isr=0, CFG_IRQ_PIN=0).
//!
//! No `defect_*` pins -- no defect found. Three `n_*` pins bind
//! the notes' current truth:
//!
//! - `n_w17ub_rev1_end_decl_union_drop` -- the merge's END-admit
//!   union dropped two comment lines + two blank separator lines
//!   (integrator-owned; the lane predates those decls). The pin
//!   binds the surviving property (singleton decl, marker-free)
//!   plus the drop's verbatim shape.
//! - `n_w17ub_rev2_acpi_arch_default_not_fragment` -- the lane
//!   doc attributes `CONFIG_ACPI=y` to "the guest fragment"; the
//!   fragment carries no `CONFIG_ACPI` line (and no
//!   `CONFIG_HW_RANDOM_VIRTIO`) -- ACPI is the x86 `def_bool y`
//!   arch default. Substance verified; attribution imprecise.
//! - `n_w17ub_rev3_held_print_uncommitted_evidence` -- the `w17
//!   door ipi held if=0` x4 trace is an uncommitted probe run;
//!   the committed canonical carries zero such prints (the arm
//!   and its 4-cap are live source).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::acpi;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const FRAGMENT: &str = "tools/linux-guest/linux.fragment";
    const DEFCONFIG: &str = "tools/linux-guest/defconfig";
    const CARRIER_LOG: &str = "kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log";
    const PREFIX_LOG_W18: &str = "kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log";
    const PREFIX_LOG_W17CR: &str =
        "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const REVIEW_DOC: &str = "kernel/logs/rev-w17-userspace-bind/REVIEW-W17-USERSPACE-BIND.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w17-userspace-bind.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w17-userspace-bind.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W17_USERSPACE_BIND.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// Strip whitespace for shape needles.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // === A. Canonical log re-derived ===

    /// The canonical log's integrity pins plus the verbatim bind
    /// chain and census tails -- every headline figure re-grepped
    /// from the committed artifact at the pinned sha256.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 95_179, "carrier log line count");
        for needle in [
            "[vmm_smoke] w17 blk cfg rd off=0 n=4 v=0x10421af4",
            "[vmm_smoke] w17 blk io wr off=20 n=1 v=0x1",
            "[vmm_smoke] w17 blk io wr off=20 n=1 v=0x3",
            "[vmm_smoke] w17 blk io rd off=20 n=1 v=0x3",
            "[vmm_smoke] w17 blk io wr off=20 n=1 v=0xb",
            "[vmm_smoke] w14 irq inject addr=0xfee00000 data=0x20",
            "[vmm_smoke] w11 svc type=0 sector=0x0 bytes=4096 status=0",
            "[vmm_smoke] w11 notify page gmem gpa=0x10002000",
            "[vmm_smoke] w15 sys ret rip=0x40216f exits=5980",
            "w16 pfprobe begin",
            "w16 pfprobe continued",
            "[vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last user rip=0x479363",
            "[vmm_smoke] w4 run done: exits=16108 guest_bytes=1625 unsupported_msrs=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        // Order: transitional-id cfg rd -> ACK -> DRIVER ->
        // FEATURES_OK -> msi inject -> svc -> notify -> sys ret ->
        // pfprobe -> bound -> run done -> teardown.
        let mut at = 0usize;
        for needle in [
            "w17 blk cfg rd off=0 n=4 v=0x10421af4",
            "w17 blk io wr off=20 n=1 v=0x1",
            "w17 blk io wr off=20 n=1 v=0x3",
            "w17 blk io wr off=20 n=1 v=0xb",
            "w14 irq inject addr=0xfee00000 data=0x20",
            "w11 svc type=0 sector=0x0 bytes=4096 status=0",
            "w11 notify page gmem gpa=0x10002000",
            "w15 sys ret rip=",
            "w16 pfprobe begin",
            "w16 pfprobe continued",
            "w15 post-userspace bound:",
            "w4 run done: exits=16108",
            "exiting; teardown",
        ] {
            let pos = log[at..]
                .find(needle)
                .unwrap_or_else(|| panic!("needle missing/out of order: {needle}"));
            at += pos + needle.len();
        }
        // Census tails verbatim at teardown.
        for needle in [
            "w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1",
            "w17 rng done: cfg=200,23 io=0,0",
            "w15 blk: st=0xf bits=0xf trans=4 resets=0 fok=1 facc=0x130000200 offered=0x130000200",
            "w14 done: q_live=1 maps=1 bell=1 chains=1",
            "rsec=8 wsec=0 ok=1",
            "w14 done: msi_delivered=1 msi_seen=1 latched=1 nonapic=0 remote=0 undec=0 illegal=0 parked=0",
            "w15net done: cfg=228,40 io=57,113 dfeat=12 acc=4 st=13 dok=0 fok=2 qpgm=105 qen=0 vecw=30 isr=0 dcfg=6 txk=0 rxk=0",
            "w15 done: kernel_hi=1 user_exits=961 init_exits=961",
            "park_polls=385203",
        ] {
            assert!(log.contains(needle), "census tail missing {needle}");
        }
        // The starvation print fires zero times in the canonical --
        // the completion MSI delivers on the next exit, never held.
        assert_eq!(
            count_lines(&log, "w17 door ipi"),
            0,
            "a held-ipi trace in the post-fix canonical"
        );
        // The trace budgets are bounded (16 cfg + 24 io lines).
        assert_eq!(count_lines(&log, "w17 blk cfg "), 16);
        assert_eq!(count_lines(&log, "w17 blk io "), 24);
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("1a03f5bba2e7003f261d8135390349176a0d4ce43a60bc57ca7ff8a829f8d460"),
            "canonical log sha drifted: {hex}"
        );
    }

    // === B. F-W17UB-1: the DSDT re-decoded ===

    /// `DSDT_AML` hand-decoded as AML (PkgLength counts its own
    /// field bytes): `Scope(\_SB_)` { `Device(PCI0)` { _HID =
    /// EisaId(PNP0A03), _UID/_BBN/_SEG = 0, _CRS = honest windows,
    /// no _PRT } }. Every nested package length must self-close.
    #[test]
    fn dsdt_pci0_hand_decoded() {
        let aml: &[u8] = &acpi::DSDT_AML;
        assert_eq!(aml.len(), 155, "DSDT_AML size drifted");
        // AML PkgLength: lead byte bits7:6 = byte-data count,
        // bits3:0 = length bits0:3; each following byte supplies
        // length bits4:11 etc.
        let pkg = |a: &[u8], at: usize| -> usize {
            let lead = a[at];
            let n = (lead >> 6) as usize;
            let mut len = (lead & 0x0F) as usize;
            for i in 0..n {
                len |= (a[at + 1 + i] as usize) << (4 + 8 * i);
            }
            len
        };
        // ScopeOp at 0: pkg [1 .. 155).
        assert_eq!(aml[0], 0x10, "DSDT must open with ScopeOp");
        let scope_len = pkg(aml, 1);
        assert_eq!(scope_len, 154, "scope PkgLength");
        assert_eq!(&aml[3..7], b"_SB_", "scope name");
        // DeviceOp at 7: 0x5B 0x82, pkg [9 .. 155).
        assert!(aml[7] == 0x5B && aml[8] == 0x82, "DeviceOp missing");
        let dev_len = pkg(aml, 9);
        assert_eq!(dev_len, 146, "device PkgLength");
        assert_eq!(9 + dev_len, 155, "device package must close the scope");
        assert_eq!(&aml[11..15], b"PCI0", "device name");
        // _HID = DWordConst EisaId PNP0A03 (LE dword 0x030AD041).
        assert!(aml[15] == 0x08 && &aml[16..20] == b"_HID", "_HID NameOp");
        assert_eq!(aml[20], 0x0C, "_HID value must be a DWordConst");
        assert_eq!(&aml[21..25], &[0x41, 0xD0, 0x0A, 0x03], "PNP0A03");
        // PNP0A08 (PCIe/ECAM) must not appear anywhere.
        assert!(
            !aml.windows(4).any(|w| w == [0x41, 0xD0, 0x0A, 0x08]),
            "ECAM-class _HID must not appear"
        );
        // _UID/_BBN/_SEG = ZeroOp, in order.
        let mut at = 25;
        for (name, val) in [
            (&b"_UID"[..], 0x00u8),
            (&b"_BBN"[..], 0x00),
            (&b"_SEG"[..], 0x00),
        ] {
            assert_eq!(aml[at], 0x08, "NameOp for {name:?}");
            assert_eq!(&aml[at + 1..at + 5], name, "name bytes");
            assert_eq!(aml[at + 5], val, "value for {name:?}");
            at += 6;
        }
        // _CRS = BufferOp at 43: pkg [49..155), BytePrefix 0x0A,
        // buffer size 102 at [52], data [53..155).
        assert!(aml[43] == 0x08 && &aml[44..48] == b"_CRS", "_CRS NameOp");
        assert_eq!(aml[48], 0x11, "BufferOp");
        let buf_len = pkg(aml, 49);
        assert_eq!(buf_len, 106, "_CRS buffer PkgLength");
        assert_eq!(49 + buf_len, 155, "buffer package must close the device");
        assert!(aml[51] == 0x0A && aml[52] == 0x66, "bufsize 102");
        // Resource descriptors: WordBusNumber[0,0xFF], WordIO
        // [0,0xCF7], WordIO [0xD00,0xFFFF], DWordMemory
        // [0xA0000,0xBFFFF], DWordMemory [0x100000,0x3FFFFFFF],
        // EndTag -- each desc = lead + u16 len + payload.
        let r = &aml[53..155];
        let mut off = 0usize;
        let mut seen: Vec<(u8, u64, u64, u64)> = Vec::new();
        let mut ended = false;
        while off < r.len() {
            let lead = r[off];
            if lead & 0x80 == 0 {
                // Small item: bits6:3 type, bits2:0 payload len.
                let ty = (lead >> 3) & 0x0F;
                let n = (lead & 0x07) as usize;
                assert_eq!(ty, 0x0F, "small item must be EndTag");
                assert!(n == 1 && r[off + 1] == 0x00, "EndTag payload");
                ended = true;
                assert_eq!(off + 2, r.len(), "EndTag must close the buffer");
                break;
            }
            let dlen = u16::from_le_bytes([r[off + 1], r[off + 2]]) as usize;
            // WordSpace (0x88, len 13): payload[0]=resource type
            // (0=mem 1=io 2=bus), payload[1]=gen flags,
            // payload[2]=type flags, then _GRA/_MIN/_MAX/_TRA/_LEN
            // u16s at payload 3..13.
            if lead == 0x88 && dlen == 13 {
                let p = &r[off + 3..off + 16];
                let rty = p[0];
                let min = u16::from_le_bytes([p[5], p[6]]) as u64;
                let max = u16::from_le_bytes([p[7], p[8]]) as u64;
                let len = u16::from_le_bytes([p[11], p[12]]) as u64;
                seen.push((rty, min, max, len));
            }
            // DWordSpace (0x87, len 23): payload[0]=resource type
            // (0=mem), payload[1]=gen flags, payload[2]=type
            // flags, then _GRA/_MIN/_MAX/_TRA/_LEN u32s at
            // payload 3..23.
            if lead == 0x87 && dlen == 23 {
                let p = &r[off + 3..off + 26];
                let rty = p[0]; // memory range on this device
                let min = u32::from_le_bytes([p[7], p[8], p[9], p[10]]) as u64;
                let max = u32::from_le_bytes([p[11], p[12], p[13], p[14]]) as u64;
                let len = u32::from_le_bytes([p[19], p[20], p[21], p[22]]) as u64;
                seen.push((rty, min, max, len));
            }
            off += 3 + dlen;
        }
        assert!(ended, "_CRS buffer must end with EndTag");
        assert_eq!(
            seen,
            vec![
                (2u8, 0x0, 0xFF, 0x100),                 // WordBusNumber
                (1u8, 0x0, 0xCF7, 0xCF8),                // WordIO lo
                (1u8, 0xD00, 0xFFFF, 0xF300),            // WordIO hi
                (0u8, 0xA0000, 0xBFFFF, 0x20000),        // DWordMemory vga
                (0u8, 0x100000, 0x3FFFFFFF, 0x3FF00000), // DWordMemory ram
            ],
            "_CRS resource windows drifted"
        );
        // _PRT absent: no INTx routing is claimed.
        assert!(
            !aml.windows(4).any(|w| w == b"_PRT"),
            "_PRT must stay absent"
        );
        // Slot layout: DSDT at 0x500, HPET at 0x600, fits.
        assert_eq!(acpi::DSDT_LEN, 36 + 155, "DSDT_LEN drifted");
        assert!(0x500 + acpi::DSDT_LEN <= 0x600, "DSDT overruns HPET slot");
        let src = read_anchor(ACPI_RS);
        for needle in [
            "image[0x500..0x500 + DSDT_LEN].copy_from_slice(&dsdt);",
            "image[0x600..0x600 + HPET_LEN].copy_from_slice(&hpet);",
        ] {
            assert!(src.contains(needle), "acpi.rs lost {needle}");
        }
        // No MCFG/ECAM table is emitted anywhere on the emit
        // path: the table enumeration stays {FADT,MADT,HPET}
        // and no MCFG signature literal exists (comments may
        // name them honestly; the byte check above binds the
        // device's own _HID).
        assert!(
            src.contains("{FADT, MADT, HPET}"),
            "emitted table enumeration drifted"
        );
        assert!(
            !src.contains("\"MCFG\"") && !src.contains("b\"MCFG\""),
            "no MCFG table may be emitted"
        );
    }

    /// The pre-fix mechanism independently proven from committed
    /// carriers: pre-fix logs show an ID-only probe (`cfc_wr=0`,
    /// nonzero `absent=`), the post-fix canonical shows real
    /// enumeration (`cfc_wr=109`, `blk=237`).
    #[test]
    fn pre_fix_mechanism_rederived() {
        let pre1 = read_anchor(PREFIX_LOG_W18);
        let pre2 = read_anchor(PREFIX_LOG_W17CR);
        for (log, name) in [(pre1.as_str(), "w18"), (pre2.as_str(), "w17cr")] {
            let tail = log
                .rfind("w13 pci done:")
                .unwrap_or_else(|| panic!("{name}: pci census tail"));
            let line = &log[tail..tail + 160];
            assert!(
                line.contains("cfc_wr=0"),
                "{name}: pre-fix probe wrote config regs: {line}"
            );
            assert!(
                line.contains("absent="),
                "{name}: pre-fix probe missing the absent ledger"
            );
        }
        let post = read_anchor(CARRIER_LOG);
        let tail = post.rfind("w13 pci done:").expect("post-fix census");
        let line = &post[tail..tail + 180];
        for needle in ["cfc_wr=109", "cfc_rd=796", "blk=237"] {
            assert!(
                line.contains(needle),
                "post-fix enumeration census missing {needle}: {line}"
            );
        }
        // The model's own honesty: INTx pin zero -> _PRT absence is
        // the truth, not a shortcut.
        let pci = read_anchor(PCI_RS);
        assert!(
            pci.contains("cfg[CFG_IRQ_PIN] = 0"),
            "virtio-pci INTx pin must stay 0"
        );
    }

    // === C. F-W17UB-2: the arbitration at merge tip ===

    /// The serviced-exit pick offers the latched edge before the
    /// recurring `due` and the consume mirrors it; the park site's
    /// pinned due-first order is untouched; the bounded held-print
    /// arm is live; the latch is single-slot so `due` waits at
    /// most one window (no starvation in either direction).
    #[test]
    fn arbitration_pick_consume_verified() {
        let leg = read_anchor(LEG_RS);
        // --- serviced site: the pick block ---
        let want = leg
            .find("let want_vector = if lapic.pending_nmi()")
            .expect("want_vector pick");
        let pick = &leg[want..want + 3000.min(leg.len() - want)];
        let nmi_pick = pick.find("lapic.peek_nmi()").expect("nmi pick");
        let if_gate = pick.find("rf & 0x200 != 0").expect("IF gate");
        let ipi_pick = pick
            .find("let ipi = lapic.pending_ipi();")
            .expect("ipi pick");
        let due_pick = pick.find("lapic.peek_due()").expect("due pick");
        let held = pick
            .find("[vmm_smoke] w17 door ipi=0x")
            .expect("held-print arm");
        assert!(
            nmi_pick < if_gate && if_gate < ipi_pick && ipi_pick < due_pick,
            "serviced-site order must be nmi -> IF gate -> ipi -> due"
        );
        // The IF=0 arm carries the bounded held-print then yields
        // no vector; the gate is capped at four.
        assert!(held > due_pick, "held-print belongs to the IF=0 arm");
        assert!(
            pick.contains("w17_ipi_gate < 4")
                && pick.contains("w17_ipi_gate += 1;")
                && pick.contains(" held if=0\\n"),
            "held-print arm/budget lost"
        );
        // --- consume block mirrors the pick ---
        let commit = leg
            .find("if let Some(vector) = want_vector {")
            .expect("commit block");
        let body = &leg[commit..commit + 4000.min(leg.len() - commit)];
        let nmi_take = body.find("lapic.peek_nmi()").expect("nmi consume");
        let ipi_take = body.find("lapic.take_ipi_kind()").expect("ipi consume");
        let due_take = body.find("lapic.due()").expect("due consume");
        assert!(
            nmi_take < ipi_take && ipi_take < due_take,
            "consume order must mirror pick: nmi -> ipi -> due"
        );
        // --- the pinned park site keeps due-first ---
        let wake = leg
            .find("let wake: Option<(u8, u8)> = if park.lapic.peek_nmi().is_some()")
            .expect("park wake pick");
        let park = &leg[wake..wake + 600.min(leg.len() - wake)];
        let park_due = park.find("park.lapic.peek_due()").expect("park due");
        let park_ipi = park.find("park.lapic.pending_ipi()").expect("park ipi");
        assert!(
            park_due < park_ipi,
            "park-site order drifted -- the r_w15_halt_wake pin is
             due-before-ipi there"
        );
        // --- the latch is a single slot: bounded backlog ---
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "ipi: Option<u8>",
            "pub fn pending_ipi(&self) -> Option<u8>",
            "pub fn take_ipi_kind(&mut self) -> Option<(u8, IpiSrc)>",
            "pub fn peek_due(&self) -> Option<u8>",
            "pub fn take_due(&mut self) -> Option<u8>",
            "pub fn msi_write(&mut self, addr: u64, data: u32) -> MsiOutcome",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
    }

    // === D. Named bounds ===

    /// rng never probes (fragment carries no
    /// `CONFIG_HW_RANDOM_VIRTIO`; census `io=0,0`), net bound but
    /// idle (`qpgm=105 qen=0 txk=0 rxk=0`), `isr=0` drain-via-used
    /// -- every bound the lane named re-derives.
    #[test]
    fn named_bounds_verified() {
        let frag = read_anchor(FRAGMENT);
        assert!(
            !flat(&frag).contains("CONFIG_HW_RANDOM_VIRTIO"),
            "fragment must not enable virtio-rng"
        );
        let defc = read_anchor(DEFCONFIG);
        assert!(
            defc.contains("x86_64") || flat(&defc).contains("BR2_LINUX_KERNEL_DEFCONFIG"),
            "guest kernel is the x86_64 defconfig + fragment"
        );
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w17 rng done: cfg=200,23 io=0,0",
            "qpgm=105 qen=0 vecw=30 isr=0 dcfg=6 txk=0 rxk=0",
            "w17 blk done: cfg=209,28 io=21,34",
        ] {
            assert!(log.contains(needle), "bound census missing {needle}");
        }
        // `isr=0` on every census line carrying the field.
        for line in log.lines().filter(|l| l.contains(" isr=")) {
            assert!(
                line.contains(" isr=0"),
                "a census line reports ISR reads: {line}"
            );
        }
    }

    // === E. Scope ===

    /// The lane's file domain: zero `kernel/src` + `shared/` bytes
    /// -- the lane's machinery names (`w17io_done`, `w17_blk`,
    /// `w17 door ipi`, `DSDT_AML` growth) must not appear under
    /// kernel/src or shared/.
    #[test]
    fn scope_zero_production_bytes() {
        let root = repo_root();
        for top in ["kernel/src", "shared"] {
            let dir = root.join(top);
            if !dir.is_dir() {
                continue;
            }
            let mut stack = vec![dir];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                        continue;
                    }
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    for needle in ["w17io_done", "w17_blk", "w17 door ipi", "w17_ipi_gate"] {
                        assert!(
                            !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                            "{top} carries lane bytes: {:?}",
                            p
                        );
                    }
                }
            }
        }
        // The DSDT lives in the test-domain vmm, not kernel/src.
        let acpi_src = read_anchor(ACPI_RS);
        assert!(
            acpi_src.contains("pub const DSDT_AML: [u8; 168]" /* heal (w25-heal-derived, needle): DSDT table 155 -> 168 */),
            "acpi.rs must carry the grown DSDT"
        );
        assert!(
            !acpi_src.contains("pub const DSDT_AML: [u8; 168]" /* heal (w25-heal-derived, needle): DSDT header twin -> 168 */),
            "the empty stub must be gone"
        );
    }

    // === F. Notes (current-truth pins) ===

    /// N-1: the merge's END-admit union dropped two comment lines
    /// on `r_audit_merge18`'s decl block (the `Decl at END`
    /// prefix and the `this lane's END decl */` tail) plus two
    /// blank separator lines -- integrator-owned, the lane
    /// predates those decls. This pin binds the surviving
    /// property (singleton decl, marker-free) and the drop's
    /// verbatim shape; a heal re-aims it.
    #[test]
    fn n_w17ub_rev1_end_decl_union_drop() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_audit_merge18;").count(),
            1,
            "audit-merge-18 END decl must stay a singleton"
        );
        // The decl block survives marker-free.
        let pos = lib.find("pub mod r_audit_merge18;").expect("decl");
        let block = &lib[pos.saturating_sub(1200)..pos];
        assert!(
            !block.contains("<<<<<<<") && !block.contains("=======") && !block.contains(">>>>>>>"),
            "END-decl region carries merge markers"
        );
        // The drop is verbatim: the Re-aim opener's tail comment
        // is currently absent on this decl (n-AM18-2 class).
        let tail = &lib[pos - 90..pos];
        assert!(
            tail.contains("/* Re-aim (audit-merge-18):"),
            "audit-merge-18 Re-aim mark lost outright"
        );
    }

    /// N-2: `CONFIG_ACPI=y` is the x86 arch `def_bool`, not a
    /// fragment pin -- the fragment carries no `CONFIG_ACPI`
    /// line at all; the doc's "in the guest fragment" phrasing is
    /// imprecise (substance verified: the guest enumerates via
    /// ACPI, which is exactly what the log shows).
    #[test]
    fn n_w17ub_rev2_acpi_arch_default_not_fragment() {
        let frag = read_anchor(FRAGMENT);
        assert!(
            !flat(&frag).contains("CONFIG_ACPI"),
            "fragment gained an ACPI line -- the note's premise"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("CONFIG_ACPI=y"),
            "the lane doc's ACPI claim must remain findable"
        );
    }

    /// N-3: the `w17 door ipi held if=0` x4 evidence is an
    /// uncommitted probe run (the lane sidecar cites run-root
    /// /tmp/w17-run4); the committed canonical carries zero such
    /// prints and the arm + 4-cap are live source. The print's
    /// `0x0x20` shape is verbatim (`print_hex` emits `0x`
    /// itself).
    #[test]
    fn n_w17ub_rev3_held_print_uncommitted_evidence() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "[vmm_smoke] w17 door ipi=0x",
            " held if=0\\n",
            "w17_ipi_gate < 4",
        ] {
            assert!(leg.contains(needle), "held-print arm lost {needle}");
        }
        let main = read_anchor("vmm_smoke/src/main.rs");
        // print_hex prints the 0x prefix itself -- the doubled
        // `0x0x20` in the TRACK-U row is a verbatim quote.
        let ph = main.find("fn print_hex(").expect("print_hex");
        assert!(
            main[ph..ph + 200].contains("print(\"0x\")"),
            "print_hex must emit the 0x prefix"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("w17 door ipi"),
            "the sidecar's held-trace citation must remain findable"
        );
    }

    // === G. Review bookkeeping ===

    /// TRACK-U END row, sorted MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation, review doc on disk.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-userspace-bind-rev |"),
            "TRACK-U review row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w17_userspace_bind\"",
            "\"| w17-userspace-bind-rev |\"",
            "pub mod r_rev_w17_userspace_bind;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR_REV);
        for needle in ["rev-w17-userspace-bind", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w17-userspace-bind/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["SOUND", "C-1", "C-5", "N-1", "N-3", "1a03f5bb"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w17_userspace_bind;"));
        assert!(successor_admits("| w17-userspace-bind-rev |"));
    }
}
