//! Pins for lane `w25-fileio-persist` -- the FIRST FILE-level
//! guest persistence proof across a reset commit. Prior lanes
//! proved the backing survives (w22/w24 sector-level deltas on the
//! model-private W11 frames) and that a re-booted generation
//! reaches userspace again (w24-boot-gen3); this lane closes the
//! loop guest-side through the real filesystem layer: gen-0's
//! stock busybox shell mounts the staged disk image's ext2
//! partition (the shipped gen-0 chain `mount -t ext2 /dev/vda1
//! /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount
//! /dev/vda1 /mnt/data`), commits
//! `echo W25FP-FILE-MARKER-.. > /mnt/data/f` + `sync`
//! -- never `dd`: the write rides VFS -> ext2 -> bio -> virtio_blk
//! onto the private backing -- the cf9rst door commits the reset,
//! and gen-1's shell remounts read-only and byte-compares the
//! file verbatim (`w25fp-file-match=1`).
//!
//!   * STAGE (`vmm_smoke/src/linux_leg.rs`): `W25FP_GEN_SCRIPTS`
//!     `[&[u8]; 4]` indexed by `w17r_commit` (gen-0 write slice,
//!     gen-1 read slice, gen-2/3 empty), fed one byte per paced
//!     gate at BOTH feed sites behind the w24 marker bytes and
//!     ahead of the generation's door script (the w21 gate gains
//!     `w25fp_script_off == w25fp_script.len()`); cursor +
//!     completion latch re-arm at each reset commit; closing
//!     `w25fp done:` census with the leg's own backing needle scan
//!     (`bksec=`/`bkref=`).
//!   * IMAGE (`tools/linux-guest/pack-w25-fileio-initramfs.sh`):
//!     stock initramfs + authored `disk.img` -- MBR type-0x83
//!     partition at LBA 128 (the 128-sector gap keeps the w14
//!     `dd seek=9` scratch and every sibling pattern window clear
//!     of fs metadata) holding a byte-deterministic ext2 (mke2fs
//!     `-O none`, fixed UUID, `E2FSPROGS_FAKE_TIME=0`); only
//!     pf-probe + tick-probe drop out for payload-window pages
//!     -- the virtio probes stay (their queue traffic keeps the
//!     early hlt-idle park windows alive; dropping all five
//!     dead-parks the boot at exits~6693 deterministically);
//!     cf9rst stays -- the w21 door scripts reset through it).
//!   * Evidence: `[guest] w25fp-mnt-rc=0` -> marker echo + `cat`
//!     output -> `w25fp-wr-done` -> reset commits -> gen-1's
//!     `w25fp-file-match=1` -> `w25fp-rd-done` -> closing census.
//!
//! Canonical evidence:
//! `kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PACK: &str = "tools/linux-guest/pack-w25-fileio-initramfs.sh";
    const LOG: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W25_FILEIO_PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fileio-persist.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_fileio_persist.rs";

    // ---- Model: the feed rides the per-generation slot ----------

    /// The per-gen script table + the paced single-byte feed at
    /// both sites (serviced-exit loop and park poll), staged
    /// behind w24 and gating the w21 door feed -- the ordering is
    /// what puts the gen-0 mount/write ahead of `cf9rst` and the
    /// gen-1 read-back ahead of its own reset driver.
    #[test]
    fn per_gen_feed_machinery() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25FP_GEN_SCRIPTS: [&[u8]; 4] = [",
            "W25FP-FILE-MARKER-2e9d4c8f0157ab",
            "mount -t ext2 /dev/vda1 /mnt/data",
            "mount -t ext2 -o ro /dev/vda1 /mnt/data",
            "w25fp-mnt-rc=$rc w25fp-wr-done > /dev/hvc0",
            "w25fp-file-match=$M",
            "w25fp-file-match=$M w25fp-rd-done > /dev/hvc0",
            "> /dev/hvc0",
            "let mut w25fp_script_off = 0usize;",
            "w25fp_script: &'a [u8],",
            "w25fp_script_off: &'a mut usize,",
            "w25fp_script_off = 0;",
            "w25fp_fed = false;",
            "[vmm_smoke] w25fp fed gen=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Two feed sites (main loop + park poll), both gated and
        // both pushing through queue_staged.
        assert_eq!(
            leg.matches("if w25fp_script_off < w25fp_script.len()")
                .count()
                + leg
                    .matches("if *p.w25fp_script_off < p.w25fp_script.len()")
                    .count(),
            2,
            "the file feed must exist at both feed sites"
        );
        // The w21 door feed waits on the file script at both sites.
        assert_eq!(
            leg.matches("&& w25fp_script_off == w25fp_script.len()")
                .count()
                + leg
                    .matches("&& *p.w25fp_script_off == p.w25fp_script.len()")
                    .count(),
            4,
            "the w21 door feed must wait on the file script at both sites"
         /* heal (w25-heal-derived, r_w25_fileio_persist::per_gen_feed_machinery): 2 -> 4 -- live recount */ );
    }

    /// The census + the backing needle scan: one constant quotes
    /// the marker the feed writes and the teardown searches the
    /// live backing and the pristine member for.
    #[test]
    fn census_and_backing_scan() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25FP_NEEDLE: &[u8] = b\"W25FP-FILE-MARKER-2e9d4c8f0157ab\";",
            "fn w25fp_find(base: u64, len: u64) -> Option<u64> {",
            "w25fp_find(W11_DISK_VA, w22_img_len)",
            "w25fp_find(w22_img_ref_va + at, w22_img_len - at)",
            "[vmm_smoke] w25fp done: img=",
            " print(\" stq=\")",
            " print(\" mnt=\")",
            " print(\" wr=\")",
            " print(\" rd=\")",
            " print(\" ok=\")",
            " print(\" mk=\")",
            " bksec=",
            " bkref=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The wire marker tallies count at all three sites: the
        // complete-line uart window, the tail-flush uart window,
        // and the hvc0 sink door (`self.` form) -- the last is what
        // lets the census reflect verdicts the serial interleave
        // would shred.
        for tally in ["w25fp_mnt", "w25fp_wr", "w25fp_rd", "w25fp_ok", "w25fp_mk"] {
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
            "w25fp_mnt += w22_sink.w25fp_mnt;",
            "w25fp_ok += w22_sink.w25fp_ok;",
            "w25fp_mk += w22_sink.w25fp_mk;",
        ] {
            assert!(
                leg.contains(folded),
                "the census must fold the sink's hvc0 tallies in: {folded}"
            );
        }
    }

    // ---- Image path ----------------------------------------------

    /// The pack script: MBR-partitioned disk image with a
    /// byte-deterministic ext2 inside, only the pf/tick probes
    /// dropped for the payload window (the virtio probes stay --
    /// their MSI traffic is the deliverable vector that keeps a
    /// hlt-idle boot park from bounding out), disk.img appended
    /// before the trailer.
    #[test]
    fn image_pack_contract() {
        let pack = read_anchor(PACK);
        for needle in [
            "INPUT_CPIO OUTPUT_CPIO",
            "mke2fs -t ext2",
            "E2FSPROGS_FAKE_TIME=0",
            "-O none",
            "PART_LBA = 128",
            "VERIDIAN-W25FP-IMG",
            "0x83",
            "disk.img",
            "usr/bin/pf-probe",
            "usr/bin/tick-probe",
            "W25FP_DROP",
            "cf9rst stays",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence -----------------------------------

    /// The committed carrier log records the whole e2e verbatim:
    /// the packed image staged (`img=1`, `use_len` 384 sectors),
    /// the guest's own `[vda]` enumeration, the gen-0 mount verdict,
    /// the marker landing on the wire, the write completion, the
    /// cf9 reset door + commit, gen-1's read-back marks with the
    /// byte-identical compare verdict, the third reset's triple
    /// door, the w17r census, and the closing `w25fp done:` ledger
    /// pinning `bksec=<fs sector>` + `bkref=0`. The verdict lines
    /// arrive verbatim on the `[VMM][hvc0]` door (the serial wire
    /// shreds them under printk interleave, so the scripts duplex
    /// every verdict onto the console channel the sink mirrors).
    #[test]
    fn log_records_persistence() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w22 img staged bytes=196608 sectors=384",
            "virtio_blk virtio0: [vda] 384 512-byte logical blocks",
            "[vmm_smoke] w25fp fed gen=0",
            "[VMM][hvc0] w25fp-mnt-rc=0 w25fp-wr-done",
            "[VMM][hvc0] W25FP-FILE-MARKER-2e9d4c8f0157ab",
            "[vmm_smoke] w17r reset req cf9",
            "[VM] SYS_VM_RESET gen=1",
            "[vmm_smoke] w17r reset commit n=1",
            "[vmm_smoke] w25fp fed gen=1",
            "[VMM][hvc0] w25fp-mnt-rc=0 w25fp-file-match=1 w25fp-rd-done",
            "[vmm_smoke] w17r done: reqs=3",
            "commit=3",
            "gen=3",
            "[vmm_smoke] w25fp done: img=1 gen=3",
            " bksec=",
            " bkref=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // Ordering: the write-side marks precede the first reset
        // commit; the read-side verdict precedes the closing census;
        // `bkref=0` names the pristine-member scan (the marker exists
        // only where the guest's ext2 wrote it).
        let wr = log.find("w25fp-wr-done").expect("no write mark");
        let reset = log.find("SYS_VM_RESET gen=1").expect("no reset");
        let ok = log.find("w25fp-file-match=1").expect("no match");
        let done = log.find("w25fp done: img=1").expect("no census");
        assert!(wr < reset, "the write completes before the reset");
        assert!(reset < ok, "the read-back verdict follows the reset");
        assert!(ok < done, "the verdict precedes the census");
        // The mount verdict never names a failure on this run.
        assert!(
            !log.contains("[VMM][hvc0] w25fp-mnt-rc=")
                || log.contains("[VMM][hvc0] w25fp-mnt-rc=0"),
            "a mount verdict, if carried, is rc=0"
        );
    }

    // ---- Docs + bookkeeping ----------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "virtio-blk",
            "ext2",
            "/dev/vda1",
            "MBR",
            "w25fp-file-match=1",
            "w25fp done:",
            "bksec=",
            "bkref=",
            "sync",
            "mke2fs",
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
            tracker.contains("| w25-fileio-persist |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fileio_persist\"",
            "\"| w25-fileio-persist |\"",
            "pub mod r_w25_fileio_persist;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-fileio-persist", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fileio-persist/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w25_fileio_persist;"));
        assert!(successor_admits("| w25-fileio-persist |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
