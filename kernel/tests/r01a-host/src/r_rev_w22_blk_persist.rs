//! Lane `rev-w22-blk-persist`: the hostile independent review
//! of `w22-blk-persist` (merged at `wave1/integration` tip
//! `ac2f5f631`; impl head `7e4075704` over merge-base
//! `90844a1de`). Verdict: **REVISE** -- 0 critical / 0 major /
//! 2 minor / 4 notes. Review doc
//! `kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! newc image staging into W11_DISK_VA private frames before
//! first entry with the real 2048-sector capacity + image
//! serial (and the byte-identical scratch fallback inside the
//! `w11_disk_ok` arm), the boot-1 guest ledger/work verbatim
//! in the committed log (`att sec=24`/`wr`/`wratt`/`fsync`/
//! `match=1`/`cf9 ioperm`), the reset commit sparing the
//! private disk frames (five authored GPAs + zero_runs), the
//! frozen `w22 b1` census arithmetic, the honest `w22 b2
//! in=0` bound, the nine `w22 img wb sec=` dumps the host
//! tool applies to persist=1, the PARTIAL naming, zero
//! kernel/src/shared bytes, and the honest-conservative
//! union stage_span (re-measured demand 116 <= 120).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w22bp_rev1_tracku_b2_census` -- the TRACK-U
//!   row + lib.rs END decl present `w22 b2 in=3 rsec=17` /
//!   `persist=1` / `reboot(RB_AUTOBOOT)` as achieved; the
//!   committed log carries `w22 b2 in=0 rsec=0 dsc=0
//!   chains=0` and no boot-2 markers.
//! - `defect_m_w22bp_rev2_noirq_boot1_storm` -- doc/sidecar/PR
//!   claim the `No irq handler for 0.48` storm is "never/
//!   zero/absent in boot 1"; the log carries 8 boot-1 hits
//!   at :26294..29304 (+0.64 :24428, +0.32 :24829).
//! - `defect_n_w22bp_rev3_scope_undocumented_diffs` -- the
//!   `reboot=t` CMDLINE append and `DOMAIN_STACK_BUDGET`
//!   8*4096 -> 16*4096 fix are undocumented in doc+sidecar.
//! - `defect_n_w22bp_rev4_sibling_reams_unmarked` -- the
//!   `W19SB_SNAP_FRAMES 5->8` needle re-aims in
//!   r_w19_second_boot.rs + r_audit_merge21.rs carry no
//!   `Re-aim (w22-blk-persist)` markers.
//! - `defect_n_w22bp_rev5_b2_svcerr_elided` -- the doc's
//!   "(no boot-2 blk activity)" elides the `w11 svc err`
//!   at :91509 + `serr=1` (a boot-2 blk submission errored).
//! - `defect_n_w22bp_rev6_sidecar_runroot_mismatch` -- the
//!   sidecar records `--run-root /tmp/w22-run`; the committed
//!   carrier .cmd.txt names `/tmp/w22r10`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER: &str = "init/src/loader.rs";
    const GUEST_INIT: &str = "tools/linux-guest/src/w22-blk-init.c";
    const PACKER: &str = "tools/linux-guest/pack-blkpersist-initramfs.sh";
    const WBTOOL: &str = "tools/linux-guest/blk-image-writeback.py";
    const CARRIER_LOG: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W22_BLK_PERSIST.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w22-blk-persist.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w22_blk_persist.rs";
    const SIBLING_PIN1: &str = "kernel/tests/r01a-host/src/r_w19_second_boot.rs";
    const SIBLING_PIN2: &str = "kernel/tests/r01a-host/src/r_audit_merge21.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md";
    const EVIDENCE: &str = "kernel/logs/rev-w22-blk-persist/evidence-slices.log";
    const REV_DOC: &str = "docs/tracku/REV_W22_BLK_PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w22-blk-persist.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: image backing mechanism at source -- the newc
    /// scanner, the W11_DISK_VA private-frame staging before
    /// first entry, the real capacity + image serial, the
    /// pristine-reference pinning, and the census snapshot
    /// inside the reset-commit arm.
    #[test]
    fn image_backing_mechanism_verified() {
        let leg = read_anchor(LEG);
        for n in [
            "const W19SB_SNAP_FRAMES: u64 = 8;",
            "const W11_DISK_VA: u64 = W11_GVA_BASE + 0x4_0000_0000;",
            "fn w22_newc_find(archive: &[u8], name: &[u8])",
            "w22_newc_find(ar, b\"disk.img\")",
            "w22_img_ref_va = initrd_va + img_off as u64;",
            "b\"veridian-w22-blkimg\"",
            "b\"veridian-w11-scratch\"",
            "static mut W11_BLK_CFG",
            "w22 img staged bytes=",
            "w22 img absent (scratch backing)",
            "w22 img wb sec=",
            "w22 img delta_sectors=",
            "reboot=t",
            "const DOMAIN_STACK_BUDGET: u64 = 18 * 4096;", /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // Ordering: the disk-frame commit precedes the newc
        // scan, which precedes the scratch-tag fallback arm --
        // `if w11_disk_ok` wraps scan+else, `else` writes the
        // tag only when the member is absent.
        let disk_ok = leg.find("if w11_disk_ok {").expect("disk_ok arm");
        let scan = leg.find("w22_newc_find(ar, b\"disk.img\")").expect("scan");
        let tag = leg.find("VERIDIAN-W11-PTVBLK").expect("scratch tag");
        assert!(
            disk_ok < scan && scan < tag,
            "scan/fallback ordering violated: disk_ok={disk_ok} \
             scan={scan} tag={tag}"
        );
    }

    /// C-2: the guest init is real guest work -- the
    /// sector-24 attempt ledger discriminates the boot, the
    /// W22PRST window + W22GEN ledger pwrite + fsync +
    /// in-boot match + the outb 0xCF9 door. NOT reboot():
    /// the in-boot reboot call is commented out at source.
    #[test]
    fn guest_init_is_real_guest_work() {
        let init = read_anchor(GUEST_INIT);
        for n in [
            "W22PRST", "W22GEN", "pread", "pwrite", "fsync", "O_DIRECT", "ioperm", "outb", "0xCF9",
            "match=", "persist=", "imgdelta",
        ] {
            assert!(init.contains(n), "w22-blk-init.c missing {n}");
        }
        let packer = read_anchor(PACKER);
        for n in [
            "070701",
            "disk.img",
            "0x55",
            "VERIDIAN-W22-BLKIMG",
            "TRAILER",
        ] {
            assert!(packer.contains(n), "packer missing {n}");
        }
        let tool = read_anchor(WBTOOL);
        for n in ["w22 img wb sec=", "bytes.fromhex", "persist="] {
            assert!(tool.contains(n), "write-back tool missing {n}");
        }
    }

    /// C-3: every cited needle is verbatim in the committed
    /// carrier log -- staging, boot-1 markers, the frozen b1
    /// census inside the commit arm, boot-2 reachability, the
    /// bound, the dump/delta/done lines, and teardown.
    #[test]
    fn carrier_log_signature_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w22 img staged bytes=1048576 sectors=2048 off=0xff1e4",
            "w11 disk committed sectors=2048",
            "w22 blkinit att sec=24 rc=512 first=0000000000000000 att=0",
            "w22 blkinit wr sec=16 n=4096 rc=4096 errno=0",
            "w22 blkinit wratt sec=24 rc=512 errno=0",
            "w22 blkinit fsync rc=0 errno=0",
            "w22 blkinit rd sec=16 n=4096 rc=4096 first=5732325052535447",
            "w22 blkinit match=1",
            "w22 blkinit boot=1 crash=req",
            "w22 blkinit cf9 ioperm rc=0",
            "w17r reset commit n=1 @exits=14728 gen=1",
            "w22 b1 out=2 wsec=9 flush=1 in=4 rsec=25 dsc=27 chains=7",
            "w19sb member snap=3540p",
            "w19sb ram wiped=61480p",
            "w19sb member restored=3539p",
            "stage=console",
            "w4 ept repeat bound gpa=0x1000000c",
            "w22 b2 in=0 rsec=0 dsc=0 chains=0",
            "w22 img delta_sectors=9 dumped=9",
            "w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9 \
             b1_flush=1 b2_in=0 b2_rsec=0",
            "w17r done: reqs=1 kbd=0 cf9=1 triple=0 commit=1",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // Nine verbatim wb dumps (sectors 0x10..0x18).
        assert_eq!(count_lines(&log, "w22 img wb sec="), 9);
        // The window's first sector carries W22PRST+0x47.
        assert!(log.contains("w22 img wb sec=0x10 573232505253544748494a4b"));
        // The ledger sector carries W22GEN + u32 gen=1.
        assert!(log.contains("w22 img wb sec=0x18 57323247454e01"));
        // Both boots' Command line carry the reboot=t append.
        assert_eq!(count_lines(&log, "reboot=t"), 2);
        // The bound is honest: persist markers never print.
        assert_eq!(count_lines(&log, "w22 blkinit boot=2"), 0);
        assert_eq!(count_lines(&log, "blkinit persist="), 0);
        assert_eq!(count_lines(&log, "blkinit imgdelta"), 0);
        // The irq storm is boot-generic: 8 boot-1 + 10 boot-2
        // hits for vector 0.48 (commit at :91495).
        let lines: Vec<&str> = log.lines().collect();
        let pre = lines[..91494]
            .iter()
            .filter(|l| l.contains("No irq handler for 0.48"))
            .count();
        let post = lines[91495..]
            .iter()
            .filter(|l| l.contains("No irq handler for 0.48"))
            .count();
        assert_eq!((pre, post), (8, 10), "0.48 storm split moved");
        // Boot-1 blk chains are exactly the b1 census:
        // scan + att + pre + wr + wratt + flush + rd.
        assert_eq!(count_lines(&log, "w11 svc type=0"), 4);
        assert_eq!(count_lines(&log, "w11 svc type=1"), 2);
        assert_eq!(count_lines(&log, "w11 svc type=4"), 1);
        // The one errored boot-2 submission (F-W22BP-REV-5's
        // evidence -- censused as serr=1 at teardown).
        assert_eq!(count_lines(&log, "w11 svc err"), 1);
    }

    /// C-4: the PARTIAL verdict naming is honest where it
    /// matters -- doc + sidecar + record all call it
    /// backing-side, name the bound, and never claim the
    /// guest-visible persist=1 read as achieved.
    #[test]
    fn partial_verdict_naming_honest() {
        let doc = read_anchor(LANE_DOC);
        for n in ["backing-side", "bound", "w22 b2 in=0"] {
            assert!(doc.contains(n), "lane doc missing {n}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("VERDICT"), "sidecar verdict block");
        assert!(sidecar.contains("PARTIAL"), "sidecar PARTIAL");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains("21bae954e3a299157c448f7898b43bf5934b7d62b39e348892e69fcac4d83b04"),
            "committed .cmd.txt sha does not pin the committed log"
        );
    }

    /// C-5: scope -- zero kernel/src/shared bytes; the loader
    /// re-aim is the union 4008 band and the merged comment
    /// honestly names its provenance (re-measured demand 116
    /// <= 120; see evidence-slices.log).
    #[test]
    fn production_scope_and_loader_aim() {
        let loader = read_anchor(LOADER);
        for n in ["4008", "demand 120", "3888"] {
            assert!(loader.contains(n), "loader missing {n}");
        }
    }

    /// C-6: the impl pin file is present with its five
    /// claimed tests, and it pins the persist markers'
    /// ABSENCE (the bound honestly named in the pins too).
    #[test]
    fn impl_pins_bind_the_bound() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count_lines(&pin, "#[test]"), 5, "impl pin count moved");
        // The carrier signature pin asserts the boot-2
        // persist marker never printed in the committed log.
        assert!(
            pin.contains("w22 blkinit boot=2"),
            "impl pin does not pin the boot=2 marker's absence"
        );
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(count_lines(&log, "w22 blkinit boot=2"), 0);
    }

    /// C-7: rev-lane bookkeeping -- the report, evidence
    /// slices, REV doc, sidecar, TRACK-U END row, lib.rs
    /// MODS/ROWS/END admits, and .gitignore negation all
    /// exist and name this lane; authored files are US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [REVIEW_DOC, EVIDENCE, REV_DOC, SIDECAR] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        for n in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII bytes");
        }
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w22_blk_persist\""));
        assert!(lib.contains("\"| w22-blk-persist-rev |\""));
        assert!(lib.contains("pub mod r_rev_w22_blk_persist;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w22-blk-persist-rev |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w22-blk-persist/**/*.log"));
        assert!(successor_admits("pub mod r_rev_w22_blk_persist;"));
        assert!(successor_admits("| w22-blk-persist-rev |"));
    }

    /// C-8: this rev lane carries zero unowned production
    /// bytes -- the merge-range diff on the production roots
    /// must be empty (self-purity; red only if a corr lane's
    /// bytes ride into this branch's merge range).
    #[test]
    fn zero_unowned_production_bytes() {
        let root = repo_root();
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
                    || line.starts_with("vmm_smoke/")
                    || line.starts_with("init/")),
                "production byte touched: {line}"
            );
        }
    }

    /// F-W22BP-REV-1 (m): the `| w22-blk-persist |` TRACK-U
    /// row asserts `w22 b2 in=3 rsec=17` "(the second boot's
    /// REQ_INs incl. the persisted window read)" under
    /// "Census honestly:" -- the committed log's real census
    /// is `w22 b2 in=0 rsec=0 dsc=0 chains=0` (:132013) and
    /// the boot-2 persist/imgdelta markers never print. The
    /// figure is the projected would-be count (1+8+8 sectors
    /// over 3 REQ_INs) stated as observed. The same row
    /// claims `reboot(RB_AUTOBOOT)` drives the restart -- the
    /// source does ioperm+outb(0xCF9), reboot() commented
    /// out. The lib.rs END decl comment echoes "(persist=1)"
    /// as achieved. FIXED: the row carries none of the
    /// fabricated tokens and the decl comment is bound-honest.
    #[test]
    fn defect_m_w22bp_rev1_tracku_b2_census() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-blk-persist |"))
            .expect("w22-blk-persist TRACK-U row missing");
        for bad in [
            "w22 b2 in=3 rsec=17",
            "reboot(RB_AUTOBOOT)` drives",
            "boot=2 persist=1` is the cross-reset read",
        ] {
            assert!(
                !row.contains(bad),
                "F-W22BP-REV-1: TRACK-U row still carries {bad:?} \
                 -- the committed log's b2 census is in=0 rsec=0 \
                 and the door is ioperm+outb, not reboot()"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            !lib.contains(
                "the second boot re-reads the window off the \
                 persistent image (persist=1)"
            ),
            "F-W22BP-REV-1: lib.rs END decl still presents \
             persist=1 as achieved -- b2 in=0 in the committed log"
        );
    }

    /// F-W22BP-REV-2 (m): "never seen in boot 1" (doc),
    /// "zero in boot 1" (sidecar), "absent in boot 1" (PR) --
    /// all falsified by the committed log's 8 boot-1 `0.48`
    /// hits (:26294..29304, before the :91495 commit) plus
    /// `0.64` :24428 and `0.32` :24829. The storm is
    /// boot-generic; the persisted-transports attribution
    /// loses its discriminator. FIXED: neither file carries
    /// the zero/absent claims.
    #[test]
    fn defect_m_w22bp_rev2_noirq_boot1_storm() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("never seen in boot 1"),
            "F-W22BP-REV-2: doc still claims the 0.48 storm is \
             absent in boot 1 -- 8 hits at :26294..29304"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("zero in boot 1"),
            "F-W22BP-REV-2: sidecar still claims zero in boot 1 \
             -- 8 hits at :26294..29304"
        );
    }

    /// F-W22BP-REV-3 (n): the `reboot=t` CMDLINE append and
    /// the `DOMAIN_STACK_BUDGET 8*4096 -> 16*4096` literal fix
    /// are authored diffs that appear in neither the doc's
    /// scope footnote nor the sidecar's SCOPE block. FIXED:
    /// the sidecar names both.
    #[test]
    fn defect_n_w22bp_rev3_scope_undocumented_diffs() {
        let sidecar = read_anchor(LANE_SIDECAR);
        for n in ["reboot=t", "DOMAIN_STACK_BUDGET"] {
            assert!(
                sidecar.contains(n),
                "F-W22BP-REV-3: sidecar SCOPE still omits the \
                 authored {n} diff"
            );
        }
    }

    /// F-W22BP-REV-4 (n): the `W19SB_SNAP_FRAMES 5->8` needle
    /// re-aims in the sibling pins carry no
    /// `/* Re-aim (w22-blk-persist): ... */` markers. FIXED:
    /// both files name the marker.
    #[test]
    fn defect_n_w22bp_rev4_sibling_reams_unmarked() {
        for path in [SIBLING_PIN1, SIBLING_PIN2] {
            let src = read_anchor(path);
            assert!(
                src.contains("Re-aim (w22-blk-persist)"),
                "F-W22BP-REV-4: {path} re-aims the SNAP_FRAMES \
                 needle with no Re-aim marker"
            );
        }
    }

    /// F-W22BP-REV-5 (n): the doc's census bullet calls the
    /// bound "(the bound -- no boot-2 blk activity)"; the log
    /// carries `w11 svc err` at :91509 + `serr=1` at teardown
    /// -- a boot-2 blk queue submission DID fire and errored
    /// at dispatch. The completed-chain census is accurate;
    /// the parenthetical overstates. FIXED: the doc names the
    /// errored submission.
    #[test]
    fn defect_n_w22bp_rev5_b2_svcerr_elided() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("svc err") || doc.contains("serr=1"),
            "F-W22BP-REV-5: doc still elides the boot-2 `w11 \
             svc err` (log :91509, teardown serr=1)"
        );
    }

    /// F-W22BP-REV-6 (n): the sidecar CENSUS records the
    /// invocation as `--run-root /tmp/w22-run`; the committed
    /// carrier .cmd.txt command names `/tmp/w22r10`. FIXED:
    /// the sidecar names the recorded run-root.
    #[test]
    fn defect_n_w22bp_rev6_sidecar_runroot_mismatch() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("/tmp/w22r10"),
            "F-W22BP-REV-6: sidecar still records the wrong \
             run-root (committed .cmd.txt names /tmp/w22r10)"
        );
    }
}
