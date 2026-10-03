//! Lane `rev-w21-blk-write`: the hostile independent review
//! of `w21-blk-write` (PR #287 -> `wave1/integration`; impl
//! head `04112d722` fused onto base `49fcee820`). Verdict:
//! **SOUND** -- 0 critical / 0 major / 0 minor / 2 notes.
//! Review doc
//! `kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the committed carrier log's write signature verbatim
//! (`w11 svc type=1 sector=0x10 bytes=4096 status=0 descs=4`,
//! the REQ_FLUSH `type=4 descs=3`, the second `type=0`
//! read-back returning `first=573231424c4b5752` ==
//! "W21BLKWR"), the descriptor-chain accounting (dsc=19 =
//! 4+4+4+3+4 validated descs incl. the indirect shells;
//! REQ_OUT data descs direction-gated non-writable before a
//! byte moves, then `mem.copy_out` -> `backend.write` per
//! sector), the status-byte writeback at the last byte of the
//! last chain desc + the used.len convention (1 for
//! OUT/FLUSH, bytes+1 for IN/GET_ID) + the used-ring
//! entry-then-index post, the flush gating on negotiated
//! `VIRTIO_BLK_F_FLUSH` + zero data descs, the W11Disk
//! slice-backing persistence bound (the read-back is a fresh
//! REQ_IN chain -- no cache shortcut exists in the model),
//! the MSI delivery chain (5 blk injects vec data=0x22 at
//! LAPIC 0xfee00000 + `msi=5,0,0,0,0,0` + `msi_delivered=7`
//! incl. 2 rng vec data=0x21), the `dsc` census growth being
//! strictly append-only and mirroring the net census
//! convention, and the paired suite diff landing exactly the
//! impl's +8/-0 EXPECTED-RED set.
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_n_w21bw_rev1_roster_endpoint` -- the impl doc
//!   cites the `/sys/block` roster as `:47728..:55894` ending
//!   `blk=vda`; the committed log's roster actually spans
//!   `:47728..:55898` with the last entry `blk=loop3` (:55898)
//!   and `blk=vda` second-to-last at :54874 (`:55894` is a
//!   HYP VM-exit line, not a roster line at all).
//! - `defect_n_w21bw_rev2_tracku_preas` -- the lane's TRACK-U
//!   row carries the typo "baseline-preas" (preads/pre-reads).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const BLK: &str = "vmm_smoke/src/virtio/blk.rs";
    const QUEUE: &str = "vmm_smoke/src/virtio/queue.rs";
    const GUEST_INIT: &str = "tools/linux-guest/src/w21-blk-init.c";
    const CARRIER_LOG: &str = "kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_BLK_WRITE.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_blk_write.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md";
    const REV_DOC: &str = "docs/tracku/REV_W21_BLK_WRITE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w21-blk-write.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-blk-write.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the committed carrier log carries the write
    /// signature verbatim -- the partition-scan read, the
    /// baseline+write+flush+read-back chain quintuple, the
    /// five blk MSI injects on vector data 0x22 at LAPIC
    /// 0xfee00000 (the two rng 0x21 injects are separate), the
    /// teardown census line with dsc=19, the blk-table
    /// msi=5,0,0,0,0,0 and the run-level msi_delivered=7.
    #[test]
    fn carrier_log_write_signature_rederived() {
        let log = read_anchor(CARRIER_LOG);
        // The five request chains: scan read sector 0, baseline
        // pread, the write, the flush, the read-back.
        assert_eq!(
            count_lines(
                &log,
                "w11 svc type=0 sector=0x0 bytes=4096 status=0 \
                 descs=4"
            ),
            1
        );
        assert_eq!(
            count_lines(
                &log,
                "w11 svc type=0 sector=0x10 bytes=4096 status=0 \
                 descs=4"
            ),
            2
        );
        assert_eq!(
            count_lines(
                &log,
                "w11 svc type=1 sector=0x10 bytes=4096 status=0 \
                 descs=4"
            ),
            1
        );
        assert_eq!(
            count_lines(
                &log,
                "w11 svc type=4 sector=0x0 bytes=0 status=0 \
                 descs=3"
            ),
            1
        );
        // Blk queue completions all took the MSI-X path:
        // exactly five blk injects (vec data 0x22) and two rng
        // injects (vec data 0x21), landing msi_delivered=7.
        assert_eq!(
            count_lines(&log, "w14 irq inject addr=0xfee00000 data=0x22"),
            5
        );
        assert_eq!(
            count_lines(&log, "w14 irq inject addr=0xfee00000 data=0x21"),
            2
        );
        // Teardown census verbatim (dsc ahead of reset, irq
        // ahead of held) and the MSI ledgers.
        for n in [
            "w14 done: q_live=1 maps=1 bell=1 chains=5 \
             empty=17647 in=3 out=1 flush=1 getid=0 other=0 \
             rsec=24 wsec=8 ok=5 ioerr=0 irq=5 held=0 serr=0 \
             rxq=0 dsc=19 reset=0",
            "w14 blk done: cfg=209,28 bar=6,10 capwr=2 en=1 \
             fm=0 vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=5 \
             pba=0 dec=5,0,0,0 msi=5,0,0,0,0,0",
            "w14 done: msi_delivered=7 msi_seen=7 latched=7",
            "facc=0x130000200 offered=0x130000200",
            "w20 done: scq=0 script=0/52",
            "w17r done: reqs=0",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // The negotiated-feature word carries FLUSH (bit 9)
        // and INDIRECT_DESC (bit 28).
        let facc: u64 = 0x130000200;
        assert_eq!(facc & (1 << 9), 1 << 9);
        assert_eq!(facc & (1 << 28), 1 << 28);
    }

    /// C-2: the guest-side init markers are verbatim -- mounts
    /// clean, the virtio-pci bind named, vda's real dev_t
    /// (253:0 -- devtmpfs, not the packed 254:0 fallback),
    /// O_DIRECT accepted (od=1), capacity ioctls, the zero
    /// baseline, the write, the fsync, the read-back pattern
    /// (0x573231424c4b5752 == "W21BLKWR" little-endian), the
    /// full-buffer memcmp match=1, and the guest's own
    /// /sys/block/vda/stat dump.
    #[test]
    fn guest_init_markers_rederived() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w21 blkinit mounts=0",
            "w21 blkinit pci2 driver=virtio-pci",
            "w21 blkinit blk=vda",
            "w21 blkinit vda dev=253:0 size=16384 ro=0",
            "w21 blkinit open od=1",
            "w21 blkinit cap bytes=8388608 blksz=512",
            "w21 blkinit pre sec=16 n=4096 rc=4096 \
             first=0000000000000000",
            "w21 blkinit wr sec=16 n=4096 rc=4096",
            "w21 blkinit fsync rc=0 errno=0",
            "w21 blkinit rd sec=16 n=4096 rc=4096 \
             first=573231424c4b5752",
            "w21 blkinit match=1",
            "w21 blkinit stat",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // The stat dump is column-padded in the log; parse
        // the fields: 3 rd ios/24 sec, 2 wr-class ios
        // (write+flush)/8 sec, flush_ios=1.
        let stat = log
            .lines()
            .find(|l| l.contains("w21 blkinit stat"))
            .unwrap();
        let fields: Vec<&str> = stat.split_whitespace().collect();
        for (i, v) in ["3", "0", "24", "106", "2", "0", "8", "41", "0", "1", "168"]
            .iter()
            .enumerate()
        {
            assert_eq!(fields[fields.len() - 17 + i], *v);
        }
        // 0x573231424c4b5752 is "W21BLKWR" byte-for-byte
        // (first8 prints %02x byte order, not a u64 load).
        let pattern = b"W21BLKWR";
        let mut v: u64 = 0;
        for (i, b) in pattern.iter().enumerate() {
            v |= (*b as u64) << (8 * (7 - i));
        }
        assert_eq!(v, 0x573231424c4b5752);
        // The guest init itself is real work: O_RDWR|O_DIRECT
        // open with the EINVAL->cached fallback, pwrite/fsync/
        // pread syscalls, memcmp over the full PROBE_LEN, the
        // /sys stat dump, park via pause().
        let init = read_anchor(GUEST_INIT);
        for n in [
            "O_RDWR | O_DIRECT",
            "EINVAL",
            "pwrite(",
            "fsync(",
            "pread(",
            "memcmp(",
            "BLKGETSIZE64",
            "BLKSSZGET",
            "w21 blkinit",
        ] {
            assert!(init.contains(n), "w21-blk-init.c missing {n}");
        }
    }

    /// C-3: the descriptor-chain accounting is honest. The
    /// engine's validated-desc count (`BlkChain.descs =
    /// chain.len`) includes the indirect table's outer shell;
    /// `request_descs` strips exactly that shell (the last
    /// Direct desc iff any Indirect desc exists); REQ_OUT data
    /// descs must all be non-writable and REQ_IN's writable,
    /// checked for the WHOLE chain before a byte moves; the
    /// data bytes genuinely DMA guest->device via
    /// `mem.copy_out` per 512-byte chunk, committing
    /// `backend.write` on each filled sector; the capacity
    /// bound rejects overruns. dsc=19 == 4+4+4+3+4.
    #[test]
    fn descriptor_chain_accounting_rederived() {
        let blk = read_anchor(BLK);
        for n in [
            "pub descs: usize",
            "descs: chain.len",
            "fn request_descs<'s>(",
            "TableKind::Indirect",
            "TableKind::Direct",
            "REQ_OUT => {",
            "if d.writable {",
            "if !d.writable {",
            "BlkError::DataDirection {",
            "mem.copy_out(d.addr + at",
            "backend.write(sec, &buf)",
            "backend.read(sec, &mut buf)",
            "mem.copy_in(d.addr + at",
            "DataLenNotMultiple",
            "SectorOutOfCapacity",
        ] {
            assert!(blk.contains(n), "virtio/blk.rs missing {n}");
        }
        // Direction gates run before the data loop: the
        // DataDirection checks precede the first copy_out.
        let gates = blk.find("Direction gates").unwrap();
        let first_copy = blk.find("mem.copy_out(d.addr + at").unwrap();
        assert!(gates < first_copy);
        let leg = read_anchor(LEG);
        for n in [
            "cen.dsc += c.descs as u64",
            "print(\" descs=\");",
            "print(\" dsc=\");",
            "cen.req_in += 1",
            "cen.req_out += 1",
            "cen.req_flush += 1",
            "cen.sec_w += u64::from(c.bytes) / 512",
            "cen.sec_r += u64::from(c.bytes) / 512",
            "cen.irq_inject += 1",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // dsc=19 = scan(4) + pre(4) + write(4) + flush(3) +
        // read-back(4) -- every chain indirect-shelled.
        assert_eq!(4 + 4 + 4 + 3 + 4, 19);
    }

    /// C-4: status-byte writeback + completion + flush
    /// semantics match the virtio spec -- status lands at the
    /// last byte of the chain's last desc; used.len is 1 for
    /// OUT/FLUSH and bytes+1 for IN/GET_ID; the used-ring post
    /// writes the entry then the index; REQ_FLUSH is gated on
    /// the negotiated FLUSH feature and carries zero data
    /// descs.
    #[test]
    fn status_completion_flush_rederived() {
        let blk = read_anchor(BLK);
        for n in [
            "let status_gpa = tail.addr + u64::from(tail.len) - 1;",
            "mem.copy_in(status_gpa, &[status])",
            "REQ_IN | REQ_GET_ID => bytes as u32 + 1",
            "_ => 1,",
            "REQ_FLUSH => {",
            "features_accepted() & VIRTIO_BLK_F_FLUSH == 0",
            "FlushWithData",
            "pub const VIRTIO_BLK_F_FLUSH: u64 = 1 << 9;",
            "pub const BLK_FEATURES: u64 = VIRTIO_BLK_F_FLUSH;",
            "pub const REQ_OUT: u32 = 1;",
            "pub const REQ_FLUSH: u32 = 4;",
        ] {
            assert!(blk.contains(n), "virtio/blk.rs missing {n}");
        }
        let queue = read_anchor(QUEUE);
        // used-ring post inside complete(): the {id, len}
        // entry store runs before the used.idx store.
        let complete = &queue[queue.find("pub fn complete(").unwrap()..];
        let entry = complete.find("u32::from(chain.head)").unwrap();
        let idx = complete.find("used_base + 2").unwrap();
        assert!(entry < idx);
    }

    /// C-5 + C-6: persistence is honest in-boot on the W11Disk
    /// slice backing (read/write are bounded
    /// copy_nonoverlapping on `va + sector*512`, flush() is Ok
    /// on non-volatile memory -- the named bound), sectors
    /// 16..23 are provably zero at init (zeroed grant-band
    /// frames; only bytes 510/511 + the sector-1 tag are
    /// written), neighbor sectors cannot be touched (the
    /// backend bound + the model's capacity check), and
    /// O_DIRECT is real -- the re-read is a second REQ_IN
    /// chain through the model, not a page-cache hit.
    #[test]
    fn persistence_and_neighbors_rederived() {
        let leg = read_anchor(LEG);
        for n in [
            "struct W11Disk {",
            "fn read(&mut self, sector: u64, dst: &mut [u8])",
            "fn write(&mut self, sector: u64, src: &[u8])",
            "core::ptr::copy_nonoverlapping",
            "fn flush(&mut self) -> Result<(), ()> {",
            "W11_DISK_VA",
            "*p.add(510) = 0x55",
            "*p.add(511) = 0xAA",
            "VERIDIAN-W11-PTVBLK",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // Only sector 0/1 bytes are touched at init -- sectors
        // 16..23 stay zero until the guest write.
        let init = &leg[leg.find("w11_disk_ok").unwrap()..];
        let tag_pos = init.find("VERIDIAN-W11-PTVBLK").unwrap();
        assert!(tag_pos < 4096);
        // The read-back is a real second chain: two committed
        // `type=0 sector=0x10` svc lines (baseline + read-back)
        // -- a page-cache answer would have emitted none.
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(count_lines(&log, "w11 svc type=0 sector=0x10"), 2);
        // Guest stat cross-check: the dump exists and leads
        // with 3 read ios / 24 sectors.
        let stat = log
            .lines()
            .find(|l| l.contains("w21 blkinit stat"))
            .unwrap();
        assert!(stat.split_whitespace().nth(6) == Some("3"));
        assert!(stat.split_whitespace().nth(8) == Some("24"));
    }

    /// C-7: the `dsc` census growth is append-only and mirrors
    /// the net census convention -- same field name, same
    /// `cen.dsc += c.descs as u64` accumulation, same ` dsc=`
    /// print token, and every pre-existing w14 field needle
    /// stays verbatim on the teardown line.
    #[test]
    fn dsc_census_append_only_rederived() {
        let leg = read_anchor(LEG);
        // The net census uses the same convention (two more
        // accumulation sites for its tx/rx services).
        assert!(count_lines(&leg, "cen.dsc += c.descs as u64") >= 3);
        // Append-only: ` dsc=` lands ahead of ` reset=` in the
        // print and every sibling field is preserved.
        let census_line = "chains=5 empty=17647 in=3 out=1 \
                           flush=1 getid=0 other=0 rsec=24 \
                           wsec=8 ok=5 ioerr=0 irq=5 held=0 \
                           serr=0 rxq=0 dsc=19 reset=0";
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains(census_line));
        for f in [
            "chains=", "in=", "out=", "flush=", "rsec=", "wsec=", "ok=", "ioerr=", "irq=", "held=",
            "serr=", "rxq=", "reset=",
        ] {
            assert!(census_line.contains(f));
        }
        // The print order is ` dsc=` then ` reset=` -- new
        // field inserted without renaming a sibling.
        let print_pos = leg.find("print(\" dsc=\");").unwrap();
        let leg_tail = &leg[print_pos..];
        let reset_pos = leg_tail.find("print(\" reset=\");").unwrap();
        assert!(reset_pos < 4096);
    }

    /// C-8: scope -- head-relative self-purity. On the
    /// integration tip this asserts the lane's merge-range
    /// diff on the production roots is empty; on this fused
    /// review branch it is expected-red, counting the impl
    /// lane's `linux_leg.rs` + `tools/linux-guest` bytes that
    /// the fusion carries (the same class as every prior
    /// rev lane's `zero_production_bytes`).
    #[test]
    fn zero_unowned_production_bytes() {
        let root = crate::source_pins::repo_root();
        let mb = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .output()
            .expect("git merge-base runs");
        assert!(mb.status.success(), "merge-base resolves");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", &format!("{mb}..HEAD")])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
    }

    /// Review bookkeeping: all admits landed and authored
    /// lines are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-blk-write-rev |"));
        let lib = read_anchor(LIB);
        for n in [
            "\"r_rev_w21_blk_write\"",
            "\"| w21-blk-write-rev |\"",
            "pub mod r_rev_w21_blk_write;",
        ] {
            assert!(lib.contains(n), "lib.rs missing {n}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w21-blk-write/**/*.log"));
        for n in [REVIEW_DOC, REV_DOC, SIDECAR, LANE_SIDECAR, IMPL_PIN] {
            let src = read_anchor(n);
            assert!(!src.is_empty(), "{n} empty");
        }
        // US-ASCII on this lane's authored files.
        for n in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII authored bytes");
        }
        // successor_admits hatches.
        assert!(successor_admits("pub mod r_rev_w21_blk_write;"));
        assert!(successor_admits("| w21-blk-write-rev |"));
    }

    /// F-W21BW-REV-1 (n): the impl doc cites the guest's
    /// `/sys/block` roster as running :47728..:55894 and
    /// "ends `blk=vda`"; the committed log's roster actually
    /// spans :47728..:55898, the last roster entry is
    /// `blk=loop3` at :55898, `blk=vda` is second-to-last at
    /// :54874, and :55894 is a HYP VM-exit line rather than a
    /// roster line at all. Corrected state: the doc cites the
    /// committed ordering (no wrong endpoint, no `ends
    /// blk=vda` claim).
    #[test]
    fn defect_n_w21bw_rev1_roster_endpoint() {
        let log = read_anchor(CARRIER_LOG);
        // First, pin the ground truth the doc must cite:
        // blk=vda at :54874 and the LAST roster line is
        // blk=loop3.
        let lines: Vec<&str> = log.lines().collect();
        assert!(lines[54873].contains("blk=vda"));
        let last_roster = lines
            .iter()
            .filter(|l| l.contains("w21 blkinit blk="))
            .last()
            .unwrap();
        assert!(last_roster.contains("blk=loop3"));
        assert!(!last_roster.contains("blk=vda"));
        let doc = read_anchor(LANE_DOC);
        // Corrected state: the wrong endpoint cite and the
        // wrong "ends blk=vda" claim are both gone.
        assert!(
            !doc.contains(":47728..:55894"),
            "F-W21BW-REV-1: doc still cites the roster ending \
             at :55894 -- the committed roster's last line is \
             :55898 `blk=loop3`"
        );
        assert!(
            !doc.contains("ends `blk=vda`"),
            "F-W21BW-REV-1: doc still claims the roster ends \
             blk=vda -- blk=loop3 (:55898) follows it"
        );
    }

    /// F-W21BW-REV-2 (n): the lane's TRACK-U row (:1086 at
    /// commit time) carries "baseline-preas" -- a truncated
    /// preads/pre-reads typo in a durable ledger row.
    /// Corrected state: the w21-blk-write row no longer
    /// carries the token.
    #[test]
    fn defect_n_w21bw_rev2_tracku_preas() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w21-blk-write |"))
            .expect("w21-blk-write TRACK-U row missing");
        assert!(
            !row.contains("preas"),
            "F-W21BW-REV-2: TRACK-U row still carries the \
             `baseline-preas` typo"
        );
    }
}
