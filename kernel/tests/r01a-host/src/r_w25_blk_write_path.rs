//! Lane `w25-blk-write-path`: host pins for the FIRST guest
//! virtio-blk WRITE into the image-backed store, proven end to
//! end. Evidence carried verbatim in
//! `kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the read datapath (w14/w22 read 4 KiB +
//! persisted sectors), and the w21-blk-write lane already
//! proved the guest's own REQ_OUT write datapath e2e (pwrite
//! `W21BLKWR` -> `w11 svc type=1` -> fsync REQ_FLUSH ->
//! read-back `match=1`); this lane adds what w21 never covered
//! -- a write landing in the image-backed frames with host-side
//! writeback proof (`wb`/`pat`). This lane's
//! persona opens `/dev/vda` `O_RDWR|O_DIRECT`, pwrite()s
//! the 4 KiB `W25WRIT` fill at sectors 64..71, fsync()s (a real
//! REQ_FLUSH on the wire), re-reads through a shifted window
//! (sectors 60..75, so a same-offset echo cannot pass), and
//! verifies byte-exact (`match=1`, `done ok=1`). The leg's new
//! `w25 done` census names the model-side verdict: REQ_OUT
//! chains served, sectors moved guest->disk, flush count, the
//! image-delta writeback count, and `pat` -- sectors of the
//! write window whose full 512 bytes re-derive to the lane's
//! fill inside the W11 backing frames. A fabricated completion
//! could not produce `pat=8`.
//!
//! Scope: evidence + pins + docs + bookkeeping + the leg-side
//! w25 census block (vmm_smoke is declared test domain). ZERO
//! kernel/src bytes; init/src carries the stage_span re-aim the
//! loader's own denial line demanded (drift 131 + lane +1 =
//! demand 132, band 3888..4020).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-blk-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_BLK_WRITE_PATH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-blk-write-path.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The model-side write datapath and this lane's census
    /// machinery are all present in the leg source (REQ_OUT ->
    /// backend.write already existed; the w25 census names the
    /// verdict fields).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w22_newc_find",
            "w22 img staged bytes=",
            "w22 img wb sec=",
            "delta_sectors=",
            "w22 done: img=",
            "W25_WIN_LO",
            "W25_WIN_HI",
            "fn w25_pattern_byte",
            "fn w25_pattern_sector",
            "w25 done: img=",
            "w14_cen.req_out",
            "w14_cen.sec_w",
            "w14_cen.req_flush",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The guest init carries the write-path scenario the
    /// evidence flows through (constants + marker sites).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "W25WRIT",
            "PROBE_SEC",
            "VERIFY_SEC",
            "blkinit pre",
            "blkinit wr sec=",
            "blkinit fsync",
            "blkinit rd sec=",
            "match=",
            "imgdelta=",
            "w25 blkinit done ok=",
        ] {
            assert!(init.contains(needle), "w25-blk-init.c missing {needle}");
        }
    }

    /// THE GOAL: guest write() -> model write completion ->
    /// bytes in backing -> shifted-window read-back byte-exact.
    /// Verbatim markers, ordered.
    #[test]
    fn carrier_log_write_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w22 img staged bytes=1048576 sectors=2048",
            "w11 disk committed sectors=2048",
            "w25 blkinit pre sec=64 n=4096 rc=4096",
            "w25 blkinit wr sec=64 n=4096 rc=4096 errno=0",
            "w25 blkinit fsync rc=0 errno=0",
            "w25 blkinit rd sec=60 n=8192 rc=8192",
            "w25 blkinit match=1",
            "w25 blkinit imgdelta=1",
            "w25 blkinit done ok=1",
            "w22 img delta_sectors=8 dumped=8",
            "w25 done: img=1",
            "w19sb done: resets=0 stage=none",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Every written sector dumps verbatim for writeback --
        // the window 64..71 = 0x40..0x47.
        for sec in 0x40..=0x47u64 {
            assert!(
                find(&log, &format!("w22 img wb sec={sec:#x} ")) >= 1,
                "wb dump missing sector {sec:#x}"
            );
        }
        // The REQ_OUT chain was served by the model -- at least
        // one type=1 (REQ_OUT) service line, never fabricated.
        assert!(
            find(&log, "w11 svc type=1") >= 1,
            "no REQ_OUT service observed"
        );
        // Order: pre -> wr -> fsync -> rd -> match -> done ->
        // delta -> w25 census.
        let pre = log.find("blkinit pre sec=64").unwrap();
        let wr = log.find("blkinit wr sec=64").unwrap();
        let fs = log.find("blkinit fsync").unwrap();
        let rd = log.find("blkinit rd sec=60").unwrap();
        let m = log.find("blkinit match=1").unwrap();
        let done = log.find("w25 blkinit done ok=1").unwrap();
        let delta = log.find("w22 img delta_sectors=8").unwrap();
        let cen = log.find("w25 done: img=1").unwrap();
        assert!(
            pre < wr && wr < fs && fs < rd && rd < m && m < done && done < delta && delta < cen,
            "write-proof order wrong"
        );
    }

    /// The `w25 done` census fields parse to the measured
    /// values -- the honest table, no claimed-unearned numbers.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25 done: img="))
            .unwrap_or("");
        // REQ_OUT chains served (the 4 KiB pwrite may batch or
        // split -- at least one real chain).
        assert!(field(line, "out=") >= 1, "out= must be >= 1");
        // Exactly the 8 window sectors moved guest->disk (raw
        // device, no fs, single pwrite).
        assert_eq!(field(line, "wsec="), 8);
        // The fsync's REQ_FLUSH on the wire.
        assert!(field(line, "flush=") >= 1, "flush= must be >= 1");
        // Image-delta writeback = the written window exactly.
        assert_eq!(field(line, "wb="), 8);
        // All 8 window sectors re-derive byte-exact inside the
        // backing frames -- the headline verdict.
        assert_eq!(field(line, "pat="), 8);
        assert_eq!(field(line, "serr="), 0);
        // The datapath ledger agrees: sec_w run total == 8.
        // (The log carries an early all-zero w14 done line too;
        // the teardown census is the LAST one.)
        let w14 = log
            .lines()
            .filter(|l| l.contains("w14 done:") && l.contains("wsec="))
            .last()
            .unwrap_or("");
        if !w14.is_empty() {
            assert!(field(w14, "wsec=") >= 8);
        }
    }

    /// The stage_span re-aim the loader's denial line demanded:
    /// drift 131 at the merge tip + this lane's +1 PT_LOAD page =
    /// declared demand 132, band 3888..4020, inside the fence.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-blk-write-path)", "demand 132"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1654): limit: 4020->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-blk-write-path",
            "W25WRIT",
            "O_DIRECT",
            "REQ_OUT",
            "REQ_FLUSH",
            "match=1",
            "done ok=1",
            "pat=8",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-blk-write-path",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-blk-write-path |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_blk_write_path\"",
            "\"| w25-blk-write-path |\"",
            "pub mod r_w25_blk_write_path;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-blk-write-path/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_blk_write_path.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_blk_write_path;"));
        assert!(successor_admits("| w25-blk-write-path |"));
    }
}
