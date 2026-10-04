//! Pins for lane `w22-blk-persist` -- the virtio_blk host-image
//! backing + cross-boot persistence proof, the named successor bound
//! of w21-blk-write (whose writes lived on the in-VM W11Disk scratch
//! -- in-boot only).
//!
//! MECHANISM (zero kernel/src bytes):
//!
//! * `tools/linux-guest/pack-blkpersist-initramfs.sh` -- the blk
//!   persona packer carrying one extra newc member: `disk.img`, a
//!   deterministic 1 MiB authored image (0x55AA MBR + the
//!   `VERIDIAN-W22-BLKIMG` sector-1 tag).
//! * `w22_newc_find` in linux_leg.rs -- scans the staged initrd
//!   member's newc archive through the flat window (the member
//!   frames are aliased in place) and loads `disk.img` once into
//!   the VMM-private `W11_DISK_VA` frames before first entry. The
//!   cfg capacity becomes the image's real sector count and
//!   `W11Disk.serial` names the image; absent the member the
//!   scratch provenance is byte-identical.
//! * The W11_DISK_VA frames are VMM-private and persist through the
//!   w17r reset commit untouched (the commit restages only the five
//!   authored GPAs + re-POSTs the `zero_runs` spans) -- the image
//!   rides them across the reset like card RAM across a warm boot.
//! * `tools/linux-guest/src/w22-blk-init.c` -- the guest vehicle:
//!   discriminates the boot on an attempt-ledger sector (24);
//!   boot 1 writes the `W22PRST` window + the ledger, fsyncs,
//!   verifies in-boot, then writes the x86 reset-control register
//!   (0xCF9, the BOOT_CF9 silicon door) -- the arm the model's
//!   w17r machinery already watches (the kernel's own reboot paths
//!   all wedge in this VM before any door write lands: orderly
//!   reboot parks in machine_shutdown, sysrq 'b' reaches
//!   emergency_restart's DR/CR sequence but the null-IDT int3's
//!   real-mode wander never faults to SHUTDOWN);
//!   boot 2 re-reads the window -- `persist=1` is the killer
//!   evidence, a cross-reset REQ_IN served off the image backing.
//!
//! NAMED BOUND (the committed log): boot 2's kernel re-boots to
//! `stage=console` -- after this lane widened W19SB_SNAP_FRAMES 5->8
//! so the 3540-page member snapshot stops truncating (the w19 lane's
//! `retf` wall recurred verbatim otherwise) -- then dies inside the
//! w19sb second-boot machinery, not the blk path: a `No irq handler
//! for 0.48` storm -- boot-generic, not persistence-specific: the
//! same storm already fired x8 in boot 1 (:26294..29304, plus `0.64`
//! :24428 and `0.32` :24829 singles, all pre-commit on a fresh
//! never-persisted transport; the persisted-transports re-raise
//! attribution stays plausible but loses its discriminator),
//! then `w4 ept repeat bound gpa=0x1000000c`. `w22 b2 in=0` and
//! `persist=`/`imgdelta=`/`done` never print. The persistence proof
//! the log DOES carry is backing-side: the post-commit `w22 img wb`
//! dumps read the live VMM-private image frames after the reset and
//! show boot-1's W22PRST/W22GEN bytes intact -- the bytes crossed
//! the reset; the second guest-side REQ_IN is the named bound.
//! * Teardown census: per-boot ledger split (`w22 b1`/`w22 b2`),
//!   the live-backing vs pristine-member sector diff
//!   (`w22 img delta_sectors=`), and verbatim sector dumps
//!   (`w22 img wb sec=`) that `blk-image-writeback.py` applies onto
//!   the authored image -- the literal host-file write-back.
//!
//! The carrier log is the census: `[guest]`/COM1 lines carry the
//! init's markers; the model's `w11 svc`/`w14`/`w17r`/`w22` lines
//! carry the chains, the door, and the image delta verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W22_BLK_PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w22-blk-persist.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const GUEST_INIT: &str = "tools/linux-guest/src/w22-blk-init.c";
    const PACKER: &str = "tools/linux-guest/pack-blkpersist-initramfs.sh";
    const WRITEBACK: &str = "tools/linux-guest/blk-image-writeback.py";
    const CARRIER_LOG: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log";

    /// The image-backing mechanism: the newc scanner, the staged
    /// load into the private frames, dynamic capacity + serial, the
    /// per-boot census snapshot at the reset commit, and the
    /// teardown delta/write-back dump -- all inside vmm_smoke.
    #[test]
    fn mechanism_image_backing() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w22_newc_find",
            "w22_newc_find(ar, b\"disk.img\")",
            "w22_img_ref_va = initrd_va + img_off as u64;",
            "\"[vmm_smoke] w22 img staged bytes=\"",
            "\"[vmm_smoke] w22 img absent (scratch backing)\\n\"",
            "serial: if w22_img_len != 0",
            "b\"veridian-w22-blkimg\"",
            "w22_b1_out = w14_cen.req_out;",
            "\"[vmm_smoke] w22 b\"",
            "\"[vmm_smoke] w22 img wb sec=\"",
            "\"[vmm_smoke] w22 img delta_sectors=\"",
            "\"[vmm_smoke] w22 done: img=\"",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The scanner runs after the disk frames commit and before
        // the tag writes it supplants; the scratch tag arm stays as
        // the absent-member fallback (frozen sibling needles hold).
        let disk_ok = leg.find("w11_disk_ok").expect("disk arm");
        let scan = leg
            .find("w22_newc_find(ar, b\"disk.img\")")
            .expect("scan site");
        let tag = leg.find("VERIDIAN-W11-PTVBLK").expect("scratch tag");
        assert!(disk_ok < scan && scan < tag);
        // The census snapshot sits inside the reset-commit arm --
        // `w17r reset commit` prints first, then `w22 b`.
        let commit = leg
            .find("\"[vmm_smoke] w17r reset commit n=\"")
            .expect("commit print");
        let snap = leg.find("w22_b1_out = w14_cen.req_out;").unwrap();
        assert!(commit < snap && snap - commit < 4096);
        // The backing writes land through the model's existing
        // backend.write path -- the leg's census increments are the
        // frozen sibling shape.
        for needle in [
            "cen.req_out += 1",
            "cen.sec_w += u64::from(c.bytes) / 512",
            "cen.req_in += 1",
            "cen.req_flush += 1",
            "cen.dsc += c.descs as u64",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The guest vehicle is honest real work: a static /init doing
    /// raw block syscalls plus the cross-boot ledger -- the attempt
    /// sector discriminates the boot, the write window + fsync match
    /// w21's shape, and the 0xCF9 RCR write drives the reset door
    /// from inside the guest.
    #[test]
    fn guest_init_is_real_guest_work() {
        let init = read_anchor(GUEST_INIT);
        for needle in [
            "w22 blkinit begin",
            "mount(\"devtmpfs\", \"/dev\", \"devtmpfs\", 0, \"\")",
            "/sys/bus/pci/devices/0000:00:02.0/driver",
            "O_RDWR | O_DIRECT",
            "BLKGETSIZE64",
            "pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512)",
            "pwrite(fd, wbuf, PROBE_LEN, (off_t)PROBE_SEC * 512)",
            "pwrite(fd, abuf, 512, (off_t)ATTEMPT_SEC * 512)",
            "memcpy(wbuf, PATTERN_TAG, 7)",
            "PATTERN_TAG \"W22PRST\"",
            "ATTEMPT_TAG \"W22GEN\"",
            "fsync(fd)",
            "memcmp(rbuf, wbuf, PROBE_LEN)",
            "ioperm(VERIDIAN_RCR_PORT, 1, 1)",
            "outb(VERIDIAN_RCR_FULL_RST, VERIDIAN_RCR_PORT)",
            "VERIDIAN_RCR_PORT 0xCF9",
            "tcsetattr(tf, TCSANOW, &t)",
            "w22 blkinit boot=2",
            "persist=",
            "imgdelta=",
            "/sys/block/vda/stat",
            "ioperm(0x3f8, 8, 1)",
        ] {
            assert!(init.contains(needle), "w22-blk-init.c missing {needle}");
        }
        let pack = read_anchor(PACKER);
        for needle in [
            "tools/linux-guest/src/w22-blk-init.c",
            "070701",
            "TRAILER!!!",
            "disk.img",
            "VERIDIAN-W22-BLKIMG",
            "dev/vda",
            "254, 0",
        ] {
            assert!(
                pack.contains(needle),
                "pack-blkpersist-initramfs.sh missing {needle}"
            );
        }
        let wb = read_anchor(WRITEBACK);
        for needle in ["w22 img wb sec=", "512", "persist="] {
            assert!(wb.contains(needle), "blk-image-writeback missing {needle}");
        }
    }

    /// The committed carrier log carries the cross-boot write-back
    /// evidence verbatim: image staging at boot, the boot-1 write
    /// census + REQ_FLUSH, the reset door req/commit, boot-2's
    /// persisted read-back, and the image delta + dump lines.
    /// Numeric fields are asserted as observed values from the
    /// committed run (never assumed).
    #[test]
    fn carrier_log_persist_signature() {
        let log = read_anchor(CARRIER_LOG);
        let find = |needle: &str| log.matches(needle).count();
        // The image staged into the private frames before entry;
        // the model presented the image's real capacity.
        assert!(find("w22 img staged bytes=1048576 sectors=2048") >= 1);
        assert!(find("w11 disk committed sectors=2048") >= 1);
        assert!(find("w11 virtio-blk present: pci 00:02.0 id 0x1042") >= 1);
        assert!(find("Linux version 7.1.13") >= 1, "LDD kernel booted");
        // Boot-1 guest markers: pristine image + zero window, the
        // pattern write, the ledger write, the flush, the in-boot
        // match, then the reset request.
        for needle in [
            "w22 blkinit begin",
            "w22 blkinit mounts=",
            "w22 blkinit pci2 driver=",
            "w22 blkinit img size=1048576",
            "w22 blkinit cap bytes=1048576 blksz=512",
            "w22 blkinit att sec=24 rc=512 first=0000000000000000 att=0",
            "w22 blkinit pre sec=16 n=4096 rc=4096 \
             first=0000000000000000",
            "w22 blkinit wr sec=16 n=4096 rc=4096",
            "w22 blkinit wratt sec=24 rc=512",
            "w22 blkinit fsync rc=0",
            "w22 blkinit rd sec=16 n=4096 rc=4096 \
             first=5732325052535447",
            "w22 blkinit match=1",
            "w22 blkinit echo-off rc=0",
            "w22 blkinit boot=1 crash=req",
            "w22 blkinit cf9 ioperm rc=0",
        ] {
            assert!(find(needle) >= 1, "carrier log lost boot-1 {needle}");
        }
        // The model's side of boot 1: the REQ_OUT chains on sectors
        // 16 and 24 and the REQ_FLUSH.
        assert!(
            find("w11 svc type=1 sector=0x10 bytes=4096 status=0") >= 1,
            "write svc line missing"
        );
        assert!(
            find("w11 svc type=1 sector=0x18 bytes=512 status=0") >= 1,
            "ledger-write svc line missing"
        );
        assert!(find("w11 svc type=4") >= 1, "flush svc line missing");
        // The reset door requested + committed exactly once (the
        // guest's 0xCF9 RCR write is the cf9 arm).
        assert!(find("w17r reset req cf9 v=6") >= 1, "no cf9 door req");
        assert!(find("w17r reset commit n=1") >= 1, "no reset commit");
        // The per-boot census snapshot at the commit: boot-1's write
        // ledger frozen -- 2 REQ_OUT (window + ledger), 9 write
        // sectors, the fsync flush.
        // The member snapshot covers the whole 3540-page member
        // (W19SB_SNAP_FRAMES 5->8 this lane -- the truncated 2560p
        // snapshot left the self-relocating `lgdt` pseudo-descriptor
        // dirty and the `retf` wall recurred verbatim).
        assert!(find("w19sb member snap=3540p") >= 1, "member snap trunc");
        assert!(find("w19sb member restored=3539p") >= 1);
        for needle in [
            "w22 b1 out=2 wsec=9 flush=1 in=4 rsec=25",
            "w22 b2 in=0 rsec=0 dsc=0 chains=0",
            "w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9 b1_flush=1 \
             b2_in=0 b2_rsec=0",
        ] {
            assert!(find(needle) >= 1, "carrier log lost {needle}");
        }
        // The named bound, verbatim: boot 2's kernel re-boots to
        // stage=console (the second `Command line:` line proves the
        // decompressed kernel re-ran), then the w19sb machinery dies
        // on a `No irq handler` storm (boot-generic -- the same
        // storm fired x8 in boot 1 pre-commit; the persisted
        // transports re-raise attribution loses its discriminator)
        // and the EPT repeat bound at the decompressed
        // kernel's image base. No boot-2 userspace marker ever
        // lands; `persist=`/`imgdelta=`/`done` stay absent.
        for needle in [
            "w19sb done: resets=1 stage=console",
            "No irq handler for 0.48",
            "w4 ept repeat bound gpa=0x1000000c",
        ] {
            assert!(find(needle) >= 1, "carrier log lost bound {needle}");
        }
        assert!(find("Command line:") >= 2, "boot-2 kernel never ran");
        for gone in [
            "w22 blkinit boot=2 persist=",
            "w22 blkinit imgdelta=",
            "w22 blkinit done",
        ] {
            assert_eq!(find(gone), 0, "unexpected boot-2 marker {gone}");
        }
        // The host-image delta: the 9 written sectors (16..24) all
        // dumped verbatim for host-side application.
        assert!(find("w22 img delta_sectors=9 dumped=9") >= 1);
        for sec in 0x10..=0x18u64 {
            assert!(
                find(&format!("w22 img wb sec={sec:#x} ")) >= 1,
                "wb dump missing sector {sec:#x}"
            );
        }
        // Honest terminal boundary.
        assert!(find("exiting; teardown via SYS_PROCESS_EXIT") >= 1);
        assert!(find("w4 run done: exits=") >= 1);
        assert!(find("w17r done: reqs=") >= 1);
    }

    /// Docs carry the mechanism, the bound, and the census fields.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w22-blk-persist",
            "disk.img",
            "w22_newc_find",
            "W22PRST",
            "persist=1",
            "w22 img delta_sectors=",
            "blk-image-writeback.py",
            "REQ_FLUSH",
            "w17r",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w22-blk-persist |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w22_blk_persist\"",
            "\"| w22-blk-persist |\"",
            "pub mod r_w22_blk_persist;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w22-blk-persist", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w22-blk-persist/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w22_blk_persist.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w22_blk_persist;"));
        assert!(successor_admits("| w22-blk-persist |"));
    }
}
