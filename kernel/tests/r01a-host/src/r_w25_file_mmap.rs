//! Pins for lane `w25-file-mmap` -- the FIRST FILE-BACKED
//! MAP_SHARED mmap persistence proof across a reset commit. The
//! fileio-persist sibling proved the fs layer carries an `echo >
//! f` write through VFS -> bio -> virtio_blk onto the private
//! backing; this lane moves the write path to the page-cache
//! door: gen-0's stock busybox shell mounts the staged disk
//! image's ext2 partition (the shipped gen-0 chain `mount -t ext2
//! /dev/vda1 /mnt/fm || mount -t ext4 /dev/vda1 /mnt/fm || mount
//! /dev/vda1 /mnt/fm` -- the kernel carries no CONFIG_EXT2_FS, the
//! ext4 driver binds ext2 volumes via EXT4_USE_FOR_EXT2, so
//! mnt-rc=0 never attributes which arm bound), then invokes the
//! lane's -nostdlib helper `usr/bin/w25fmmap w`, which ftruncates
//! the file to 8192, mmap()s it MAP_SHARED|PROT_READ|PROT_WRITE,
//! stores the tagged pattern THROUGH the mapping (demand fault ->
//! page cache -> dirty pages -- never write()), msync(MS_SYNC)s
//! and fsync()s, runs the MAP_PRIVATE COW leg (the W25FM-PRIVAT
//! tag must never reach the fs) and the SIGBUS beyond-EOF probe
//! (a second file sized one page, mapped for two; the wholly-
//! beyond-EOF page delivers SIGBUS/BUS_ADRERR -- any other
//! landing is recorded verbatim), then the cf9rst door commits
//! the reset and gen-1's `w25fmmap v` byte-compares all 8192
//! bytes read-only through MAP_PRIVATE (`w25fm v-done match=1`).
//!
//!   * STAGE (`vmm_smoke/src/linux_leg.rs`): `W25FM_GEN_SCRIPTS`
//!     `[&[u8]; 4]` indexed by `w17r_commit` (gen-0 write slice,
//!     gen-1 verify slice, gen-2/3 empty), fed one byte per paced
//!     gate at BOTH feed sites behind the w25fp bytes and ahead
//!     of the generation's door script (the w21 gate gains
//!     `w25fm_script_off == w25fm_script.len()`); cursor +
//!     completion latch re-arm at each reset commit; wire
//!     tallies at all three doors (uart line, uart tail flush,
//!     the hvc0 sink the helper duplexes onto); closing
//!     `w25fm done:` census with the backing scans (`bksec=`/
//!     `bkref=`/`bkp=`).
//!   * IMAGE (`tools/linux-guest/pack-w25-fmmap-initramfs.sh`):
//!     stock initramfs + the compiled `usr/bin/w25fmmap` member
//!     + authored `disk.img` -- MBR type-0x83 partition at LBA
//!     128 (the 128-sector gap keeps the w14 `dd seek=9` scratch
//!     and every sibling pattern window clear of fs metadata)
//!     holding a byte-deterministic ext2 (mke2fs `-O none`,
//!     fixed UUID, `E2FSPROGS_FAKE_TIME=0`); only pf-probe +
//!     tick-probe drop out for payload-window pages (the virtio
//!     probes stay -- their queue traffic keeps the early
//!     hlt-idle park windows alive; dropping all five dead-parks
//!     the boot at exits~6693 deterministically); cf9rst stays
//!     -- the w21 door scripts reset through it).
//!   * Evidence: `[guest] w25fm w map va=` -> `w wr` fold ->
//!     `w syn`/`w fsy` -> `w prv` -> `w bus sig=` -> the cf9
//!     reset commit -> gen-1's `v rd ... match=1
//!     tag=W25FM-SHARED-a51` -> `v-done` -> closing census.
//!
//! Canonical evidence:
//! `kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PACK: &str = "tools/linux-guest/pack-w25-fmmap-initramfs.sh";
    const HELPER: &str = "tools/linux-guest/src/w25-fmmap.c";
    const LOG: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W25_FILE_MMAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-file-mmap.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_file_mmap.rs";

    // ---- Model: the feed rides the per-generation slot ----------

    /// The per-gen script table + the paced single-byte feed at
    /// both sites (serviced-exit loop and park poll), staged
    /// behind w25fp and gating the w21 door feed -- the ordering
    /// is what puts the gen-0 mount + MAP_SHARED write-through
    /// ahead of `cf9rst` and the gen-1 byte-verify ahead of its
    /// own reset driver.
    #[test]
    fn per_gen_feed_machinery() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25FM_GEN_SCRIPTS: [&[u8]; 4] = [",
            "/usr/bin/w25fmmap w /mnt/fm/fmap.bin /mnt/fm/fbus.bin",
            "/usr/bin/w25fmmap v /mnt/fm/fmap.bin",
            "mount -t ext2 /dev/vda1 /mnt/fm",
            "mount -t ext2 -o ro /dev/vda1 /mnt/fm",
            "w25fm-mnt-rc=$rc w25fm-brc=$brc w25fm-w-fed > /dev/hvc0",
            "w25fm-mnt-rc=$rc w25fm-vrc=$brc w25fm-v-fed > /dev/hvc0",
            "> /dev/hvc0",
            "let mut w25fm_script_off = 0usize;",
            "w25fm_script: &'a [u8],",
            "w25fm_script_off: &'a mut usize,",
            "w25fm_script_off = 0;",
            "w25fm_fed = false;",
            "[vmm_smoke] w25fm fed gen=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Two feed sites (main loop + park poll), both gated and
        // both pushing through queue_staged.
        assert_eq!(
            leg.matches("if w25fm_script_off < w25fm_script.len()")
                .count()
                + leg
                    .matches("if *p.w25fm_script_off < p.w25fm_script.len()")
                    .count(),
            2,
            "the mmap feed must exist at both feed sites"
        );
        // The w21 door feed waits on the mmap script at both sites.
        assert_eq!(
            leg.matches("&& w25fm_script_off == w25fm_script.len()")
                .count()
                + leg
                    .matches("&& *p.w25fm_script_off == p.w25fm_script.len()")
                    .count(),
            2,
            "the w21 door feed must wait on the mmap script at both sites"
        );
    }

    /// The census + the backing needle scans: two constants quote
    /// the tags the helper's legs write (shared = persisted,
    /// private = must-not-persist) and the teardown searches the
    /// live backing and the pristine member for them.
    #[test]
    fn census_and_backing_scan() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25FM_NEEDLE: &[u8] = b\"W25FM-SHARED-a51\";",
            "const W25FM_PNEEDLE: &[u8] = b\"W25FM-PRIVAT-b62\";",
            "fn w25fm_find(needle: &[u8], base: u64, len: u64) -> Option<u64> {",
            "w25fm_find(W25FM_NEEDLE, W11_DISK_VA, w22_img_len)",
            "w25fm_find(W25FM_NEEDLE, w22_img_ref_va + at, w22_img_len - at)",
            "w25fm_find(W25FM_PNEEDLE, W11_DISK_VA + at, w22_img_len - at)",
            "[vmm_smoke] w25fm done: img=",
            " print(\" stq=\")",
            " print(\" mnt=\")",
            " print(\" map=\")",
            " print(\" wrt=\")",
            " print(\" syn=\")",
            " print(\" fsy=\")",
            " print(\" dsy=\")",
            " print(\" prv=\")",
            " print(\" bus=\")",
            " print(\" vrd=\")",
            " print(\" ok=\")",
            " print(\" mk=\")",
            " print(\" wf=\")",
            " print(\" vf=\")",
            " bksec=",
            " bkref=",
            " bkp=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The wire marker tallies count at all three sites: the
        // complete-line uart window, the tail-flush uart window,
        // and the hvc0 sink door (`self.` form) -- the last is
        // what lets the census reflect marks the serial interleave
        // would shred.
        for tally in [
            "w25fm_mnt",
            "w25fm_map",
            "w25fm_wrt",
            "w25fm_syn",
            "w25fm_fsy",
            "w25fm_dsy",
            "w25fm_prv",
            "w25fm_bus",
            "w25fm_vrd",
            "w25fm_ok",
            "w25fm_mk",
            "w25fm_wf",
            "w25fm_vf",
        ] {
            assert_eq!(
                leg.matches(&format!("{tally} += 1;")).count(),
                3,
                "{tally} must tally at both uart sites + the sink door"
            );
            assert!(
                leg.contains(&format!("self.{tally} += 1;")),
                "the hvc0 sink door must tally {tally}"
            );
        }
        // The census folds the sink door's door-side counts in.
        for folded in [
            "w25fm_mnt += w22_sink.w25fm_mnt;",
            "w25fm_ok += w22_sink.w25fm_ok;",
            "w25fm_mk += w22_sink.w25fm_mk;",
            "w25fm_bus += w22_sink.w25fm_bus;",
        ] {
            assert!(
                leg.contains(folded),
                "the census must fold the sink's hvc0 tallies in: {folded}"
            );
        }
    }

    // ---- Image path ----------------------------------------------

    /// The pack script: MBR-partitioned disk image with a
    /// byte-deterministic ext2 inside, the -nostdlib helper
    /// compiled and injected as `usr/bin/w25fmmap`, only the
    /// pf/tick probes dropped for the payload window (the virtio
    /// probes stay -- their MSI traffic is the deliverable vector
    /// that keeps a hlt-idle boot park from bounding out),
    /// helper + disk.img appended before the trailer.
    #[test]
    fn image_pack_contract() {
        let pack = read_anchor(PACK);
        for needle in [
            "INPUT_CPIO OUTPUT_CPIO",
            "mke2fs -t ext2",
            "E2FSPROGS_FAKE_TIME=0",
            "-O none",
            "PART_LBA = 128",
            "VERIDIAN-W25FM-IMG",
            "0x83",
            "disk.img",
            "usr/bin/pf-probe",
            "usr/bin/tick-probe",
            "W25FM_DROP",
            "cf9rst stays",
            "TRAILER!!!",
            "usr/bin/w25fmmap",
            "w25-fmmap.c",
            "-nostdlib",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The guest helper's own contract: the file-backed
    /// MAP_SHARED chain, the negative legs, and the duplex emit
    /// discipline, all readable verbatim in the source.
    #[test]
    fn guest_binary_contract() {
        let src = read_anchor(HELPER);
        for needle in [
            "W25_MAP_SHARED",
            "W25_MAP_PRIVATE",
            "W25_MS_SYNC",
            "W25_SYS_ftruncate",
            "W25_SYS_msync",
            "W25_SYS_fsync",
            "W25_SIGBUS",
            "W25_BUS_ADRERR",
            "W25FM-SHARED-a51",
            "W25FM-PRIVAT-b62",
            "w25_rt_sigaction",
            "w25_sigsetjmp",
            "/dev/hvc0",
            "w25_com1_raw",
            "w25fm w wr n=",
            "w25fm w syn rc=",
            "w25fm w fsy rc=",
            "w25fm w dsy rc=",
            "W25_O_DIRECTORY",
            "w25fm w prv wr=",
            "w25fm w bus sig=",
            "w25fm w-done n=",
            "w25fm v rd n=",
            "w25fm v-done match=",
            "match=1",
        ] {
            assert!(src.contains(needle), "w25-fmmap.c missing {needle}");
        }
    }

    // ---- Canonical log evidence -----------------------------------

    /// The committed carrier log records the whole e2e verbatim:
    /// the packed image staged, the guest's own `[vda]`
    /// enumeration, the gen-0 mount verdict + the helper's stage
    /// marks (map/wr/syn/fsy/prv/bus) with the shared tag
    /// landing through the mapping, the cf9 reset door + commit,
    /// gen-1's read-back marks with the byte-identical compare
    /// verdict and the priv-tag absence, the third reset's door,
    /// the w17r census, and the closing `w25fm done:` ledger
    /// pinning `bksec=<fs sector>` + `bkref=0` + `bkp=0`. The
    /// verdict lines arrive verbatim on the `[VMM][hvc0]` door
    /// (the serial wire shreds marks under printk interleave, so
    /// the helper duplexes every line COM1-raw + hvc0).
    #[test]
    fn log_records_persistence() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w25fm fed gen=0",
            "w25fm w opn fd=",
            "w25fm w trc rc=0",
            "w25fm w map va=",
            "w25fm w wr n=8192 eq=1",
            "w25fm w syn rc=0",
            "w25fm w fsy rc=0",
            "w25fm w dsy rc=0",
            "w25fm w prv wr=1",
            "w25fm w bus sig=",
            "w25fm w-done n=8192",
            "[vmm_smoke] w17r reset req cf9",
            "[VM] SYS_VM_RESET gen=1",
            "[vmm_smoke] w17r reset commit n=1",
            "[vmm_smoke] w25fm fed gen=1",
            "w25fm v opn fd=",
            "w25fm v rd n=",
            "tag=W25FM-SHARED-a51",
            "w25fm v-done match=1",
            "[vmm_smoke] w17r done: reqs=3",
            "commit=3",
            "gen=3",
            "[vmm_smoke] w25fm done: img=1 gen=3",
            " bksec=",
            " bkref=0",
            " bkp=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // Ordering: the full chain wr < dsy < bus < reset <
        // match < census -- the write-side marks precede the
        // first reset commit, the read-back verdict follows it,
        // and the verdict precedes the closing census;
        // `bkref=0`/`bkp=0` name the pristine-member scan + the
        // priv-page non-persistence.
        let wr = log.find("w25fm w wr n=").expect("no write mark");
        let dsy = log.find("w25fm w dsy rc=").expect("no dir-sync mark");
        let bus = log.find("w25fm w bus sig=").expect("no SIGBUS mark");
        let reset = log.find("SYS_VM_RESET gen=1").expect("no reset");
        let ok = log.find("w25fm v-done match=1").expect("no match");
        let done = log.find("w25fm done: img=1").expect("no census");
        assert!(wr < dsy, "the write completes before the dir sync");
        assert!(dsy < bus, "the dir sync precedes the SIGBUS probe");
        assert!(bus < reset, "the SIGBUS probe precedes the reset");
        assert!(wr < reset, "the write completes before the reset");
        assert!(reset < ok, "the read-back verdict follows the reset");
        assert!(ok < done, "the verdict precedes the census");
        // Every carried mount verdict is rc=0 -- a per-line
        // check, so a mixed mnt-rc=1+mnt-rc=0 carrier fails it.
        let carried: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("[VMM][hvc0] w25fm-mnt-rc="))
            .collect();
        assert!(!carried.is_empty(), "no mount verdict carried");
        for line in carried {
            assert!(
                line.contains("w25fm-mnt-rc=0"),
                "carried mount verdict is not rc=0: {line}"
            );
        }
    }

    // ---- Docs + bookkeeping ----------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "MAP_SHARED",
            "msync",
            "ext2",
            "/dev/vda1",
            "MBR",
            "w25fm v-done",
            "w25fm done:",
            "bksec=",
            "bkref=",
            "bkp=",
            "SIGBUS",
            "MAP_PRIVATE",
            "w25fmmap",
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
        assert!(tracker.contains("| w25-file-mmap |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_file_mmap\"",
            "\"| w25-file-mmap |\"",
            "pub mod r_w25_file_mmap;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-file-mmap", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-file-mmap/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w25_file_mmap;"));
        assert!(successor_admits("| w25-file-mmap |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(HELPER).is_ascii(), "helper source US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
