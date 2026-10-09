//! Pins for lane `rev-w21-cf9-reset` -- the hostile
//! independent review of `feat/w21-cf9-reset` (impl head
//! `c1b5b8560`, merged `b738f8dc5` into wave1/integration).
//! VERDICT REVISE -- 0c/0M/1m/4n.
//!
//! Re-derived SOUND from the committed carrier
//! `kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`
//! and the merged sources (never the lane doc): both native
//! reset doors went e2e on real guest PIO in one boot
//! session -- `cf9rst cf9` (0x02 prep -> 0x0E assert, the
//! `v & 4` bit2 arm faithful to `ich9_rst_cnt_write`) ->
//! `w17r reset req cf9 v=14` -> commit gen=1 -> gen-2
//! userspace; `cf9rst kbd` (inb(0x64)&2 poll answered by
//! the 0x04 status arm -> outb(0xfe,0x64), the 8042 pulse
//! family `v >= 0xF0 && v & 1 == 0`) -> `w17r reset req
//! kbd v=254` -> commit gen=2 -> gen-3 userspace; gen-3's
//! own `reboot -f` parked on `w9 tight-loop bound: 4096
//! exits` -- the third triple honestly never composing as
//! a counted req. Census verbatim, all cited lines
//! byte-exact, commit-arm latch hygiene honest, zero
//! kernel/src/shared bytes in the merge.
//!
//! Five `defect_*` pins assert the corrected states and
//! stay expected-red until the corr lane (they must not be
//! touched by it -- the closures land on the lane
//! surfaces, and the pins re-verify):
//! - `defect_m_w21cf9_rev1_carrier_identity_pairs` --
//!   F-W21CF9-REV-1 (m): doc + sidecar record sha256
//!   `1ad080fd...` / 324,868 lines, but the committed
//!   file hashes `bdf524da...` at 324,869 lines -- the
//!   record pairs the payload minus the last line (QEMU
//!   stderr `terminating on signal 15` on the redirected
//!   fd). FIXED: every surface recording the carrier
//!   identity names the committed file's sha256 + count.
//! - `defect_n_w21cf9_rev2_tbl_budget_rearmed` --
//!   F-W21CF9-REV-2 (n): `tr_tbl` is the one per-device
//!   w14 print budget the commit arm does not re-arm
//!   (cumulative across gens; caps never hit this run).
//!   FIXED: `tr_tbl = 0` re-armed, or the doc names the
//!   cumulative-by-design budget.
//! - `defect_n_w21cf9_rev3_run_tree_census_named` --
//!   F-W21CF9-REV-3 (n): the carrier ran on the
//!   pre-w23-irq-storm lineage (branched @f474f9020, per
//!   the lane sidecar): the merged leg prints `w23 done/
//!   rte/pic` unconditionally, yet the log carries zero
//!   w23 bytes and shows the pre-fix `vec30=66` /
//!   `0.48`x34 fabrication storm -- unnamed in the doc.
//!   FIXED: the doc names the run-tree census delta.
//! - `defect_n_w21cf9_rev4_vecirq_dump_unexercised_named`
//!   -- F-W21CF9-REV-4 (n): the ~390-line
//!   `w21_vecirq_dump` late-park diag block produced zero
//!   bytes in the committed run. FIXED: the doc names
//!   the unexercised machinery (or the arm is
//!   exercised/trimmed).
//! - `defect_n_w21cf9_rev5_commit_cite_form` --
//!   F-W21CF9-REV-5 (n): the doc's two commit cites
//!   `w17r reset commit n=1 gen=1` / `n=2 gen=2` elide
//!   the printed `@exits=` field -- compressed,
//!   non-greppable forms presented verbatim-shaped.
//!   FIXED: cites carry `@exits=` or drop the `gen=`
//!   field so every cite greps.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PROBE: &str = "tools/linux-guest/src/cf9rst.c";
    const CARRIER: &str = "kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log";
    const CONTROL_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_CF9_RESET.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_cf9_reset.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-cf9-reset.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W21-CF9-RESET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w21-cf9-reset.cmd.txt";
    const EVID_SLICES: &str = "kernel/logs/rev-w21-cf9-reset/evidence-slices.log";
    const EVID_AUDIT: &str = "kernel/logs/rev-w21-cf9-reset/source-audit.log";
    const EVID_DIFF: &str = "kernel/logs/rev-w21-cf9-reset/suite-failed-diff.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the door arms carry faithful model semantics --
    /// the CF9 bit2 assert (QEMU `ich9_rst_cnt_write`
    /// latches `val & 0xA`, resets on bit2), the shadow
    /// readback, the 8042 pulse family predicate, the 0x04
    /// status arm, and the defer/commit discipline.
    /// Re-derived from the merged leg source.
    #[test]
    fn door_semantics_rederived() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W17R_KBD_PORT: u16 = 0x64;",
            "const W17R_CF9_PORT: u16 = 0xCF9;",
            "const W17R_MAX_RESETS: u64 = 2;",
            "port == W17R_KBD_PORT",
            "v >= 0xF0 && v & 1 == 0",
            "w17r reset req kbd v=",
            "w17r_cf9_shadow = v;",
            "v & 4 != 0",
            "w17r reset req cf9 v=",
            "u64::from(w17r_cf9_shadow)",
            "w17r_pending = true;",
            "if w17r_pending {",
            "w17r_defer += 1",
            "w17r reset commit n=",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// C-2: the per-generation door scripts splice into the
    /// feed FIFO honestly -- w21 staged behind w20's drain,
    /// w17 gated on BOTH w20 and w21 drained, phase cursor
    /// advancing inside the commit arm, the uart queue
    /// rebuilt per generation.
    #[test]
    fn fifo_machinery_rederived() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W21_DOOR_SCRIPTS: [&[u8]; 3] = [b\"cf9rst cf9\\n\", b\"cf9rst kbd\\n\", b\"\"];",
            "let mut w21_phase = 0usize;",
            "let mut w21_script_off = 0usize;",
            "(w21_phase + 1).min(W21_DOOR_SCRIPTS.len() - 1);",
            "w21_script_off = 0;",
            "queue_staged(&p.w21_script[*p.w21_script_off..*p.w21_script_off + 1])",
            "&& *p.w21_script_off == p.w21_script.len()",
            "&& *p.w20_script_off == p.w20_script.len()",
            "uart_rx = uart16550::Uart16550::new()",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// C-3: the committed carrier -- every claim needle is
    /// present verbatim and the structural counts are exact.
    #[test]
    fn carrier_needles_rederived() {
        let log = read_anchor(CARRIER);
        for needle in [
            "[vmm_smoke] w21rst door p=0xcf9 rd",
            "[vmm_smoke] w21rst door p=0xcf9 wr v=0x2",
            "[vmm_smoke] w21rst door p=0xcf9 wr v=0xe",
            "[vmm_smoke] w21rst door p=0x64 rd",
            "[vmm_smoke] w21rst door p=0x64 wr v=0xfe",
            "w17r reset req cf9 v=14",
            "w17r reset req kbd v=254",
            "[VM] SYS_VM_RESET gen=1",
            "[VM] SYS_VM_RESET gen=2",
            "w17r reset commit n=1 @exits=19851 gen=1",
            "w17r reset commit n=2 @exits=37165 gen=2",
            "w17r stale unmap n=7",
            "w17r stale unmap n=5",
            "w9 tight-loop bound: 4096 exits",
            "w21cf9 done: d60=0 krd=1 kwr=1 f92=0 crd=1 cwr=2",
            "w17r done: reqs=2 kbd=1 cf9=1 triple=0 commit=2 defer=2 refused=0 gen=2 pending=0 script=90/90",
            "w4 run done: exits=58830",
            "exiting; teardown via SYS_PROCESS_EXIT",
            "[guest] w2s1cf9 kbd",
        ] {
            assert!(log.contains(needle), "carrier lost {needle}");
        }
        // Structural counts.
        assert_eq!(
            log.matches("w21rst door").count(),
            5,
            "expected exactly the probe's five door touches"
        );
        assert_eq!(
            log.matches("w17r reset commit n=").count(),
            2,
            "expected exactly two SYS_VM_RESET commits"
        );
        assert_eq!(
            log.matches("bar3 map failed").count(),
            0,
            "zero bar3 map failures across all gens"
        );
        assert_eq!(
            log.matches("bar3 committed").count(),
            11,
            "3 gen-1 + 4 gen-2 + 4 gen-3 bar3 commits"
        );
        assert_eq!(
            log.matches("w15 userspace").count(),
            3,
            "userspace reached on all three generations"
        );
        assert_eq!(
            log.matches("w17r reset req cf9 v=").count(),
            1,
            "exactly one cf9 door req"
        );
        assert_eq!(
            log.matches("w17r reset req kbd v=").count(),
            1,
            "exactly one kbd door req"
        );
        assert_eq!(
            log.matches("w17r reset req triple").count(),
            0,
            "the third triple never composed as a counted req"
        );
        assert_eq!(
            log.matches("w19 bound: triple").count(),
            0,
            "door-bound arm reachable but unfired"
        );
    }

    /// C-4: reset-commit map hygiene + latch hygiene are
    /// real in the source -- the stale-route unmap loop,
    /// moved-BAR3 unmap, armed-pin re-arm on
    /// `w1x_bar3_pin_slot`, and the per-generation latch
    /// re-arms all live in the commit arm.
    #[test]
    fn commit_arm_hygiene_rederived() {
        let leg = read_anchor(LEG);
        for needle in [
            "let mut w11_bar3_pin_slot = 0u64;",
            "let mut w12_bar3_pin_slot = 0u64;",
            "let mut w13_bar3_pin_slot = 0u64;",
            "let armed = *pin_slot != 0;",
            "w17r stale unmap n=",
            "gmem_unmap(gmem_cptr, w12_notify_base + (i << 12))",
            "w17r_cf9_shadow = 0;",
            "w14_blk.tr_irq = 0;",
            "w14_net.tr_irq = 0;",
            "w14_rng.tr_irq = 0;",
            "w15_first_user_rip = u64::MAX;",
            "w15_first_user_exit = 0;",
            "w15_post_streak = 0;",
            "w10_inject_log = 0;",
            "w17_ipi_gate = 0;",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// C-5: the probe is a real guest-side mechanism --
    /// ioperm grants + inb/outb raw IO + raw COM1 emit --
    /// and the cross-log claim holds: the committed
    /// w21-console-open carrier carries zero door-port
    /// touch traces.
    #[test]
    fn probe_and_cross_log_rederived() {
        let probe = read_anchor(PROBE);
        for needle in [
            "ioperm(0x3f8, 8, 1)",
            "ioperm(0xcf9, 1, 1)",
            "ioperm(0x60, 8, 1)",
            "outb(cur | 0x02, 0xcf9)",
            "outb(cur | 0x0e, 0xcf9)",
            "outb(0xfe, 0x64)",
            "(inb(0x64) & 0x02) != 0",
            "com1_raw",
            "w21cf9 cf9 pre",
            "w21cf9 kbd pre",
        ] {
            assert!(probe.contains(needle), "cf9rst lost {needle}");
        }
        // The control carrier: zero trapped door-port
        // touches under every trap-trace print family.
        let ol = read_anchor(CONTROL_LOG);
        for needle in [
            "w21rst door",
            "door p=0xcf9",
            "door p=0x64",
            "door p=0x92",
            "door p=0x60",
            "w21cf9 done",
        ] {
            assert_eq!(
                ol.matches(needle).count(),
                0,
                "w21-console-open carrier carried a door touch: {needle}"
            );
        }
    }

    /// The review lane carries zero production bytes --
    /// diff the original merge tip..review tip over the production roots.
    /// (The impl's own production delta is under review,
    /// not owned by this lane.)
    #[test]
    fn zero_unowned_production_bytes() {
        // Re-aim (w25-map-table-retention): freeze the original review
        // window; later corrective lanes own their own production delta.
        let review_head = "b00610e78834dd473a99bc37a87a7216662f7b50";
        let merge = Command::new("git")
            .args(["rev-list", "--merges", "-n1", review_head])
            .current_dir(repo_root())
            .output()
            .expect("git rev-list");
        assert!(merge.status.success(), "git rev-list failed: {:?}", merge);
        let merge = String::from_utf8(merge.stdout).unwrap();
        let merge = merge.trim();
        assert!(!merge.is_empty(), "review merge boundary missing");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{merge}..{review_head}"),
                "--",
                "kernel/src",
                "shared",
                "vmm_smoke/src",
                "init/src",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        assert!(out.status.success(), "git diff failed: {:?}", out);
        let names = String::from_utf8(out.stdout).unwrap();
        let owned: Vec<_> = names.lines().collect();
        assert!(
            owned.is_empty(),
            "rev lane carried production bytes: {owned:?}"
        );
    }

    /// Review bookkeeping: all admits landed and authored
    /// lines are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-cf9-reset-rev |"));
        let lib = read_anchor(LIB);
        for n in [
            "\"r_rev_w21_cf9_reset\"",
            "\"| w21-cf9-reset-rev |\"",
            "pub mod r_rev_w21_cf9_reset;",
        ] {
            assert!(lib.contains(n), "lib.rs missing {n}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w21-cf9-reset/**/*.log"));
        for n in [
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            IMPL_PIN,
            EVID_SLICES,
            EVID_AUDIT,
            EVID_DIFF,
        ] {
            let src = read_anchor(n);
            assert!(!src.is_empty(), "{n} empty");
        }
        for n in [REVIEW_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII authored bytes");
        }
        assert!(successor_admits("pub mod r_rev_w21_cf9_reset;"));
        assert!(successor_admits("| w21-cf9-reset-rev |"));
    }

    /// F-W21CF9-REV-1 (m): the recorded carrier identity
    /// (sha256 `1ad080fd...`, 324,868 lines -- lane doc
    /// + sidecar) does not pair the committed file
    /// (sha256 `bdf524da...`, 324,869 lines): the record
    /// describes the payload minus the QEMU stderr line
    /// appended to the redirected fd. Corrected state:
    /// every surface that records the carrier's identity
    /// (lane doc, impl sidecar; TRACK-U carries none)
    /// records the sha256 and line count of the committed
    /// bytes -- verified by recomputing the file's
    /// sha256 + wc -l live.
    #[test]
    fn defect_m_w21cf9_rev1_carrier_identity_pairs() {
        let out = Command::new("sha256sum")
            .arg(CARRIER)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let sha = stdout.split_whitespace().next().unwrap_or("");
        let file = read_anchor(CARRIER);
        let lines = file.lines().count();
        let dec = format!("{lines}");
        let com = format!("{},{:03}", lines / 1000, lines % 1000);
        for n in [LANE_DOC, LANE_SIDECAR] {
            let src = read_anchor(n);
            assert!(
                src.contains(sha),
                "F-W21CF9-REV-1: {n} records a carrier identity \
                 that does not pair the committed file's sha256 \
                 ({sha} recomputed)"
            );
            assert!(
                src.contains(&dec) || src.contains(&com),
                "F-W21CF9-REV-1: {n} records a carrier line count \
                 that does not pair the committed file ({dec}/{com})"
            );
        }
    }

    /// F-W21CF9-REV-2 (n): `tr_tbl` -- the per-device w14
    /// MSI-X-table print budget -- is the one diag budget
    /// the commit arm does not re-arm (tr_irq and every
    /// w15/w17 latch are; `c.tr_tbl < 12` accumulates
    /// across generations). Harmless this run (caps never
    /// hit). Corrected state: `tr_tbl = 0` re-armed
    /// alongside `tr_irq`, or the lane doc names the
    /// cumulative-by-design budget.
    #[test]
    fn defect_n_w21cf9_rev2_tbl_budget_rearmed() {
        let leg = read_anchor(LEG);
        let doc = read_anchor(LANE_DOC);
        assert!(
            leg.contains("tr_tbl = 0") || doc.contains("tr_tbl"),
            "F-W21CF9-REV-2: tr_tbl still accumulates across \
             generations unre-armed and unnamed"
        );
    }

    /// F-W21CF9-REV-3 (n): the committed carrier ran on the
    /// lane's branch-point lineage (pre w23-irq-storm): the
    /// merged leg prints `w23 done:`/`w23 rte:`/`w23 pic:`
    /// unconditionally at teardown, yet the log carries
    /// zero `w23` bytes and shows the pre-fix `vec30=66` /
    /// 34x `No irq handler for 0.48` fabrication storm --
    /// never named in the lane doc. Corrected state: the
    /// doc names that the carrier predates the
    /// w23-irq-storm census/fix window (or a post-rebase
    /// carrier replaces it).
    #[test]
    fn defect_n_w21cf9_rev3_run_tree_census_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w23-irq-storm")
                || doc.contains("w23 done")
                || doc.contains("vec30")
                || doc.contains("0.48"),
            "F-W21CF9-REV-3: doc does not name the run-tree \
             census delta (carrier predates w23-irq-storm)"
        );
    }

    /// F-W21CF9-REV-4 (n): `w21_vecirq_dump` -- the ~390
    /// line late-park diagnostic block (w21 bars/vecirq/
    /// rngtbl/pdevres/msixva arms) -- is reachable code but
    /// produced zero bytes in the committed run. Corrected
    /// state: the doc names the dump as unexercised-in-run
    /// machinery (or the arm is exercised/trimmed).
    #[test]
    fn defect_n_w21cf9_rev4_vecirq_dump_unexercised_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("vecirq")
                && (doc.contains("unexercised")
                    || doc.contains("unfired")
                    || doc.contains("never fired")
                    || doc.contains("never printed")
                    || doc.contains("not exercised")),
            "F-W21CF9-REV-4: doc does not name the \
             vecirq dump's unexercised status"
        );
    }

    /// F-W21CF9-REV-5 (n): the doc's two commit cites
    /// `w17r reset commit n=1 gen=1` / `n=2 gen=2` elide
    /// the printed `@exits=` field -- compressed,
    /// non-greppable forms presented verbatim-shaped (real
    /// lines: `n=1 @exits=19851 gen=1`, `n=2 @exits=37165
    /// gen=2`). Corrected state: the cites carry the
    /// verbatim bytes (with `@exits=`) or drop the `gen=`
    /// field so every cite greps.
    #[test]
    fn defect_n_w21cf9_rev5_commit_cite_form() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("commit n=1 gen=1") && !doc.contains("commit n=2 gen=2"),
            "F-W21CF9-REV-5: commit cites still elide the \
             printed @exits= field verbatim-shaped"
        );
        assert!(
            doc.contains("commit n=1") && doc.contains("commit n=2"),
            "F-W21CF9-REV-5: commit cites dropped entirely"
        );
    }
}
