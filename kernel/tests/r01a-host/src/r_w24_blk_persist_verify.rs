//! Lane `w24-blk-persist-verify`: host pins for the e2e
//! completion of w22-blk-persist -- boot-2's guest reads back the
//! persisted sector off the virtio-blk disk. Evidence carried
//! verbatim in
//! `kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log`
//! (198,710 lines, sha256
//! d25e335f85a0bdd70aa1a909af11beacaf582d27cb15ad68148da991d8a04e9e).
//!
//! w22-blk-persist (merged `ac2f5f631`, PARTIAL) proved
//! backing-side persistence host-side but its boot-2 died on the
//! `No irq handler for 0.48` storm at `w4 ept repeat bound` with
//! `w22 b2 in=0 rsec=0`. Since then three fixes landed:
//! w23-irq-storm removed the vec30 fabrication (commits are
//! outcome-gated), w24-guest-tick armed real TSC-deadline
//! expiries, and w21-cf9-reset proved the gen-2/gen-3 doors with
//! reset-commit map hygiene. This lane re-ran the identical
//! scenario on the merged tip: boot-2 reached userspace,
//! re-bound vda, read the `W22GEN` attempt ledger (gen=1 ->
//! persist branch), read the `W22PRST` window, printed
//! `boot=2 persist=1` + `imgdelta=1` + `done`, and the host
//! census logged `w22 b2 in=3 rsec=17` -- the values w22's row
//! once claimed unearned, now measured truth.
//!
//! Scope: evidence + pins + docs + bookkeeping. ZERO
//! kernel/src/shared/init/vmm_smoke/tools bytes -- the merged
//! machinery already carries the whole scenario.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w22-blk-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_BLK_PERSIST_VERIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-blk-persist-verify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str =
        "kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log";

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

    /// The merged tip still carries every load-bearing piece of
    /// the w22 machinery (this lane touches zero vmm_smoke bytes,
    /// so the evidence lines trace to these prints).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w22_newc_find",
            "w22 img staged bytes=",
            "w22 img absent",
            "[vmm_smoke] w22 b",
            "w22_b1_out",
            "w22 img wb sec=",
            "delta_sectors=",
            "w22 done: img=",
            "w17r reset req cf9",
            "w17r reset commit",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The guest init still carries the persist-verify branch the
    /// boot-2 evidence flows through (zero tools bytes touched).
    #[test]
    fn guest_init_persist_branch_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "W22PRST",
            "W22GEN",
            "blkinit att",
            "blkinit pre",
            "persist=",
            "imgdelta=",
            "blkinit done",
        ] {
            assert!(init.contains(needle), "w22-blk-init.c missing {needle}");
        }
    }

    /// Boot-1 signature: pristine ledger -> write -> fsync ->
    /// read-back -> cf9 door -> commit -> frozen b1 census.
    #[test]
    fn carrier_log_boot1_signature() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w22 img staged bytes=1048576 sectors=2048",
            "w11 disk committed sectors=2048",
            "blkinit att sec=24 rc=512 first=0000000000000000 att=0",
            "blkinit wr sec=16 n=4096 rc=4096 errno=0",
            "blkinit wratt sec=24 rc=512 errno=0",
            "blkinit fsync rc=0 errno=0",
            "blkinit rd sec=16 n=4096 rc=4096 first=5732325052535447",
            "blkinit match=1",
            "blkinit boot=1 crash=req",
            "blkinit cf9 ioperm rc=0",
            "w17r reset req cf9 v=6",
            "w17r reset commit n=1",
            "w22 b1 out=2 wsec=9 flush=1 in=4 rsec=25",
        ] {
            assert!(find(&log, needle) >= 1, "boot-1 marker missing: {needle}");
        }
        // Temporal order: pristine att -> commit -> persisted att.
        let att0 = log.find("first=0000000000000000 att=0").unwrap();
        let commit = log.find("w17r reset commit n=1").unwrap();
        let att1 = log.find("first=57323247454e0100 att=1").unwrap();
        assert!(att0 < commit && commit < att1, "generation order wrong");
    }

    /// THE GOAL: boot-2's guest reads the persisted sectors and
    /// verifies content -- verbatim markers, ordered, plus the
    /// storm/bound markers that killed w22's boot-2 proven absent.
    #[test]
    fn carrier_log_boot2_persist_proof() {
        let log = read_anchor(CARRIER_LOG);
        // The persisted ledger (W22GEN + gen=1) read back on gen-2.
        for needle in [
            "blkinit att sec=24 rc=512 first=57323247454e0100 att=1",
            "blkinit pre sec=16 n=4096 rc=4096 first=5732325052535447",
            "w22 blkinit boot=2 persist=1",
            "w22 blkinit imgdelta=1",
            "w22 blkinit done",
            "w22 b2 in=3 rsec=17 dsc=12 chains=3",
            "w22 img delta_sectors=9 dumped=9",
            "w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9 b1_flush=1 b2_in=3 b2_rsec=17",
            "w19sb done: resets=1 stage=userspace",
            "w17r done: reqs=1 kbd=0 cf9=1",
            "w15 post-userspace bound: 8192 kernel exits",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "boot-2 marker missing: {needle}");
        }
        // All nine written sectors dumped verbatim for writeback.
        for sec in 0x10..=0x18u64 {
            assert!(
                find(&log, &format!("w22 img wb sec={sec:#x} ")) >= 1,
                "wb dump missing sector {sec:#x}"
            );
        }
        // The ledger dump carries W22GEN+1 verbatim.
        assert!(find(&log, "w22 img wb sec=0x18 57323247454e01") >= 1);
        // The bounds that killed w22's boot-2 are gone.
        for gone in [
            "No irq handler for 0.48",
            "w4 ept repeat bound",
            "w22 b2 in=0 rsec=0",
        ] {
            assert_eq!(find(&log, gone), 0, "unexpected marker {gone}");
        }
        // Only the two w23 named residual classes remain (0.64
        // contract-probe keep + 0.32 in-guest IDT delivery).
        assert_eq!(find(&log, "No irq handler"), 2);
        // Order: persist verdict -> init done -> b2 census -> w22 done.
        let persist = log.find("boot=2 persist=1").unwrap();
        let done = log.find("w22 blkinit done").unwrap();
        let b2 = log.find("w22 b2 in=3 rsec=17").unwrap();
        let w22done = log.find("w22 done: img=1").unwrap();
        assert!(
            persist < done && done < b2 && b2 < w22done,
            "persist-proof order wrong"
        );
    }

    /// Per-generation census fields parse to the logged values --
    /// the honest table, no claimed-unearned numbers.
    #[test]
    fn census_per_generation_honest() {
        let log = read_anchor(CARRIER_LOG);
        let b1 = log.lines().find(|l| l.contains("w22 b1 ")).unwrap_or("");
        assert_eq!(field(b1, "out="), 2);
        assert_eq!(field(b1, "wsec="), 9);
        assert_eq!(field(b1, "flush="), 1);
        assert_eq!(field(b1, "in="), 4);
        assert_eq!(field(b1, "rsec="), 25);
        let b2 = log.lines().find(|l| l.contains("w22 b2 ")).unwrap_or("");
        assert_eq!(field(b2, "in="), 3);
        assert_eq!(field(b2, "rsec="), 17);
        let done = log
            .lines()
            .find(|l| l.contains("w22 done: img="))
            .unwrap_or("");
        assert_eq!(field(done, "b1_wsec="), 9);
        assert_eq!(field(done, "b1_flush="), 1);
        assert_eq!(field(done, "b2_in="), 3);
        assert_eq!(field(done, "b2_rsec="), 17);
        let w17r = log
            .lines()
            .find(|l| l.contains("w17r done: reqs="))
            .unwrap_or("");
        assert_eq!(field(w17r, "cf9="), 1);
        assert_eq!(field(w17r, "commit="), 1);
        assert_eq!(field(w17r, "gen="), 1);
        let w19sb = log
            .lines()
            .find(|l| l.contains("w19sb done: resets="))
            .unwrap_or("");
        assert_eq!(field(w19sb, "resets="), 1);
        // Storm census stays zero; residual noirq count is the
        // two named keeps.
        let w16 = log
            .lines()
            .find(|l| l.contains("w16intx done:"))
            .unwrap_or("");
        assert_eq!(field(w16, "vec30="), 0);
        assert_eq!(field(w16, "noirq="), 2);
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence + the residual classes.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-blk-persist-verify",
            "W22PRST",
            "W22GEN",
            "boot=2 persist=1",
            "imgdelta=1",
            "w22 b2 in=3 rsec=17",
            "delta_sectors=9",
            "stage=userspace",
            "No irq handler for 0.48",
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
            "w24-blk-persist-verify",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "d25e335f85a0bdd70aa1a909af11beacaf582d27cb15ad68148da991d8a04e9e",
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
            tracker.contains("| w24-blk-persist-verify |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_blk_persist_verify\"",
            "\"| w24-blk-persist-verify |\"",
            "pub mod r_w24_blk_persist_verify;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-blk-persist-verify/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w24_blk_persist_verify.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w24_blk_persist_verify;"));
        assert!(successor_admits("| w24-blk-persist-verify |"));
    }
}
