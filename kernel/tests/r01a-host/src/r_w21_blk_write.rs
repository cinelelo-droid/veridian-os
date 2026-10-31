//! Pins for lane `w21-blk-write` -- the virtio_blk WRITE path
//! end-to-end. w17-userspace-bind proved the read direction (a
//! bound-driver 4KiB REQ_IN chain served, MSI delivered); this
//! lane exercises the write direction: the guest (a packed
//! standalone `/init` -- `tools/linux-guest/src/w21-blk-init.c`,
//! the brief's named test-domain decision since the stock
//! initramfs carries no dd/busybox and the staged-input path is
//! a proven dead door under w20's console-open gap) writes a 4
//! KiB pattern to sectors 16..23 of /dev/vda via O_DIRECT pwrite,
//! fsyncs (REQ_FLUSH), and re-reads the same window inside the
//! same boot -- the model serves the guest->device data buffer,
//! writes the status byte, and delivers the completion MSI.
//!
//! OUTCOME (committed): the write chain drained -- `w11 svc
//! type=1 sector=0x10 bytes=4096 status=0` -- the flush rode
//! `type=4`, the read-back sector carries the W21BLKWR bytes
//! guest-side (`w21 blkinit match=1`), and the w14 census ledger
//! reports the TX datapath verbatim: `out>=1 wsec>=8 ok` completions
//! `irq` injections plus the new `dsc` descriptor ledger (the
//! net census' convention applied to blk: validated descriptors
//! served, indirect shell included).
//!
//! MECHANISM (zero kernel/src bytes):
//!
//! * `w21-blk-init.c` -- a static init doing real syscalls:
//!   devtmpfs mount, sysfs bind evidence (pci 00:02.0 driver
//!   link, /sys/block roster, vda dev/size/ro), BLKGETSIZE64 /
//!   BLKSSZGET, baseline pread (zeros), O_DIRECT pwrite of the
//!   W21BLKWR pattern, fsync, pread-back, memcmp, and
//!   /sys/block/vda/stat verbatim -- every marker emitted raw on
//!   COM1 first and O_NONBLOCK on /dev/console second (the w20
//!   lesson: a wedged console must not starve the evidence).
//! * `pack-blk-initramfs.sh` -- the net-init packer convention:
//!   gcc -static + a python newc emitter shipping /init +
//!   dev/console + dev/null + dev/ttyS0 + dev/vda (254:0), the
//!   node as fallback for the devtmpfs path. The carrier reads
//!   target/linux-guest/initramfs.cpio; the committed
//!   kernel/payloads/linux pair is untouched.
//! * `W14BlkCensus.dsc` -- aggregate validated-descriptor count
//!   (`cen.dsc += c.descs as u64` beside `cen.chains += 1`),
//!   printed ` dsc=` ahead of ` reset=` in `w14 done:`, and
//!   ` descs=` appended to the capped `w11 svc` line -- the write
//!   chain's hdr+data+status shape lands verbatim, not just its
//!   type.
//!
//! The carrier log is the census: `[guest]`/COM1 lines carry the
//! init's own markers; every claim cites a committed line.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W21_BLK_WRITE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w21-blk-write.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const GUEST_INIT: &str = "tools/linux-guest/src/w21-blk-init.c";
    const PACKER: &str = "tools/linux-guest/pack-blk-initramfs.sh";
    const CARRIER_LOG: &str = "kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log";

    /// The census mechanism: the descriptor ledger field, its
    /// increment at the service arm, the ` dsc=` field in the
    /// census print ahead of ` reset=`, and the per-chain
    /// ` descs=` tail on the capped service line -- the
    /// pre-existing field needles stay verbatim (append-only
    /// growth).
    #[test]
    fn census_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "struct W14BlkCensus",
            "dsc: u64",
            "cen.dsc += c.descs as u64;",
            "\" dsc=\"",
            "\" descs=\"",
            "cen.chains += 1",
            "cen.req_out += 1",
            "cen.sec_w += u64::from(c.bytes) / 512",
            "fn w14_census_print",
            "fn w11_service",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // dsc lands ahead of reset= inside the print fn.
        let i = leg.find("fn w14_census_print").expect("census print fn");
        let w = &leg[i..i + 2200];
        let dsc_at = w.find("\" dsc=\"").expect("dsc field");
        let reset_at = w.find("\" reset=\"").expect("reset field");
        assert!(dsc_at < reset_at, "dsc must print ahead of reset");
        // descs= trails status= inside the service print.
        let s = leg.find("w11 svc type=").expect("svc line");
        let w2 = &leg[s - 200..s + 700];
        let st_at = w2.find("\" status=\"").expect("status field");
        let ds_at = w2.find("\" descs=\"").expect("descs field");
        assert!(st_at < ds_at, "descs must trail status");
        // The frozen sibling census shape holds: the service
        // wiring is untouched -- four w11_service( sites, three
        // `&mut w14_cen` borrows.
        assert_eq!(leg.matches("w11_service(").count(), 4);
        assert_eq!(leg.matches("&mut w14_cen").count(), 3);
    }

    /// The guest-side write vehicle is honest real work: a static
    /// /init doing raw block-device syscalls -- mounts, the sysfs
    /// bind evidence, O_DIRECT open, BLKGETSIZE64/BLKSSZGET, the
    /// baseline pread, the W21BLKWR pwrite, fsync, the read-back
    /// pread, the memcmp, and the kernel's own /sys/block/vda/stat
    /// accounting -- and the packer ships it as a standalone newc
    /// initramfs with a dev/vda node fallback.
    #[test]
    fn guest_init_is_real_guest_work() {
        let init = read_anchor(GUEST_INIT);
        for needle in [
            "w21 blkinit begin",
            "mount(\"devtmpfs\", \"/dev\", \"devtmpfs\", 0, \"\")",
            "/sys/bus/pci/devices/0000:00:02.0/driver",
            "/sys/block/vda/dev",
            "/sys/block/vda/size",
            "/sys/block/vda/ro",
            "O_RDWR | O_DIRECT",
            "BLKGETSIZE64",
            "BLKSSZGET",
            "pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512)",
            "pwrite(fd, wbuf, PROBE_LEN, (off_t)PROBE_SEC * 512)",
            "memcpy(wbuf, \"W21BLKWR\", 8)",
            "fsync(fd)",
            "memcmp(rbuf, wbuf, PROBE_LEN)",
            "/sys/block/vda/stat",
            "ioperm(0x3f8, 8, 1)",
            "O_NONBLOCK",
            "w21 blkinit match=",
            "w21 blkinit done",
        ] {
            assert!(init.contains(needle), "w21-blk-init.c missing {needle}");
        }
        let pack = read_anchor(PACKER);
        for needle in [
            "tools/linux-guest/src/w21-blk-init.c",
            "070701",
            "TRAILER!!!",
            "dev/console",
            "dev/ttyS0",
            "dev/vda",
            "254, 0",
        ] {
            assert!(
                pack.contains(needle),
                "pack-blk-initramfs.sh missing {needle}"
            );
        }
    }

    /// The committed carrier log carries the write-path evidence
    /// verbatim: the device presentation, the bound driver, the
    /// guest's own probe markers, the write/flush/read svc lines
    /// with their descriptor counts, the completion MSI, the
    /// ledger line, and the run's terminal boundary.
    #[test]
    fn carrier_log_write_signature() {
        let log = read_anchor(CARRIER_LOG);
        let find = |needle: &str| log.matches(needle).count();
        // Device leg + guest kernel present.
        assert!(find("w11 virtio-blk present: pci 00:02.0 id 0x1042") >= 1);
        assert!(find("w11 disk committed sectors=16384") >= 1);
        assert!(find("Linux version 7.1.13") >= 1, "LDD kernel booted");
        // The guest's own init markers -- begin through the
        // write/flush/read-back loop to the match verdict.
        for needle in [
            "w21 blkinit begin",
            "w21 blkinit mounts=",
            "w21 blkinit pci2 driver=",
            "w21 blkinit vda dev=",
            "w21 blkinit open od=",
            "w21 blkinit cap bytes=8388608 blksz=512",
            "w21 blkinit pre sec=16 n=4096",
            "w21 blkinit wr sec=16 n=4096 rc=4096",
            "w21 blkinit fsync rc=0",
            "w21 blkinit rd sec=16 n=4096",
            "w21 blkinit match=1",
            "w21 blkinit stat",
            "w21 blkinit done",
        ] {
            assert!(find(needle) >= 1, "carrier log lost {needle}");
        }
        // The model's side: the write chain served (REQ_OUT type=1
        // on sector 16, 4 KiB carried, status OK), the flush
        // (type=4), and the read-back (type=0, same window).
        assert!(
            find("w11 svc type=1 sector=0x10 bytes=4096 status=0 descs=") >= 1,
            "write svc line missing"
        );
        assert!(find("w11 svc type=4") >= 1, "flush svc line missing");
        assert!(
            find("w11 svc type=0 sector=0x10 bytes=4096 status=0") >= 1,
            "read-back svc line missing"
        );
        // Completion IRQ delivered: the LAPIC message sink trace +
        // the MSI delivery census.
        assert!(find("w14 irq inject addr=0xfee00000") >= 1);
        let mi = log.rfind("w14 done: msi_delivered=").expect("msi census");
        let mend = log[mi..].find('\n').unwrap();
        let msi_line = &log[mi..mi + mend];
        let deliv = msi_line
            .split_whitespace()
            .find_map(|t| t.strip_prefix("msi_delivered="))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        assert!(deliv >= 1, "no MSI delivery committed");
        // The ledger: the write side non-zero, descriptor count
        // aggregated, zero service errors, no reset. The print
        // fires at the halt-arm waypoint AND the teardown census;
        // the LAST line is the complete ledger.
        let i = log.rfind("w14 done: q_live=").expect("blk census line");
        let line_end = log[i..].find('\n').unwrap();
        let census = &log[i..i + line_end];
        for field in [
            " chains=", " in=", " out=", " flush=", " rsec=", " wsec=", " ok=", " irq=", " dsc=",
            " reset=0",
        ] {
            assert!(census.contains(field), "census line lost {field}");
        }
        let field = |name: &str| -> u64 {
            census
                .split_whitespace()
                .find_map(|t| t.strip_prefix(name))
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0)
        };
        assert!(field("out=") >= 1, "no REQ_OUT served");
        assert!(field("wsec=") >= 8, "no write sectors served");
        assert!(field("flush=") >= 1, "no REQ_FLUSH served");
        assert!(field("in=") >= 2, "no read-back REQ_IN served");
        assert!(field("dsc=") >= 8, "descriptor ledger too small");
        assert!(field("irq=") >= 1, "no completion irq delivered");
        assert_eq!(field("serr="), 0, "service error census non-zero");
        // The run reached an honest terminal boundary.
        assert!(find("exiting; teardown via SYS_PROCESS_EXIT") >= 1);
        assert!(find("w4 run done: exits=") >= 1);
    }

    /// Docs carry the vehicle, the descriptor census, and the
    /// read-back persistence shape.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w21-blk-write",
            "w21-blk-init.c",
            "pack-blk-initramfs.sh",
            "O_DIRECT",
            "W21BLKWR",
            "REQ_OUT",
            "REQ_FLUSH",
            "dsc=",
            "match=1",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-blk-write |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w21_blk_write\"",
            "\"| w21-blk-write |\"",
            "pub mod r_w21_blk_write;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w21-blk-write", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w21-blk-write/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w21_blk_write.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w21_blk_write;"));
        assert!(successor_admits("| w21-blk-write |"));
    }
}
