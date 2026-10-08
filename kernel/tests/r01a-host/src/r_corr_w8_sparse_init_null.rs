//! CORRECTIVE leg — lane `w8-sparse-init-null` (KI-2 follow-up: the
//! Alpine guest's `sparse_init` NULL-deref closed via the staged-end
//! zero-run + the `sreg_effective` EFER compose closing the
//! `0x80000021` entry-fail storm + the `Pit2` 8254-ch2 carrier model).
//! Closes `rev/w8-sparse-init-null` (verdict REVISE 0c/1M/3m/0n) on
//! the merged head — `origin/wave1/integration` unioned in FIRST, a
//! 215-conflict merge resolved by union (both sides keep their
//! features): the sibling `corr-w7-linux-guest-init` chain touched the
//! SAME `sreg_effective` EFER arm / `linux_leg.rs` MSR arm hunks, and
//! the merge arbitrates to the union rather than picking a side:
//!   * F-W8SIN-REV-1 (M): `kernel/logs/w8-sparse-init-null/
//!     carrier-release.host-smp1-m512.log` is now committed — the
//!     verbatim `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
//!     --cpu host --smp 1 --memory 512 --release` re-run at the merged
//!     tip, and the impl sidecar's overclaiming "committed serial +
//!     runner sidecar" text re-written to name this corrective leg.
//!   * F-W8SIN-REV-2 (m): `Pit2::tick`'s else arm `self.reload -
//!     (PIT2_TICKS_PER_EXIT - self.count)` u64-underflowed for
//!     `reload + count < TICKS` — now wraps modulo the reload latch
//!     (`while ticks >= self.count { ticks -= self.count;
//!     self.count = self.reload; } self.count -= ticks;`) so small
//!     latches and multi-period debits model correctly.
//!   * F-W8SIN-REV-3 (m): the EFER arm is the union — the door write
//!     is forwarded AND LMA is re-derived architecturally from
//!     authored `LME &&` landed `CR0.PG` (`(value & !EFER_LMA) | lma`
//!     where `lma` is composed off `vmread(VMCS_GUEST_CR0)`) — a
//!     spurious authored LMA can no longer stick, a missing one
//!     re-derives, and both sync sites keep w8's landed-field
//!     read-back (strictly stronger than a stash re-derive: under the
//!     unioned compose the landed field IS the composed value, and
//!     the read-back also tracks any masking the vmwrite applied).
//!     `linux_leg.rs` dropped the carrier swallow for w8's door
//!     forward (`efer = p1` shadow kept for `rdmsr` replies), and the
//!     `port == 0x42` rolling-byte read arm folded into `Pit2`'s real
//!     model (the sibling's `pit_count` keeps owning the `0x61`
//!     gate-edge arm).
//!   * F-W8SIN-REV-4 (m): bookkeeping — "8 pins"/"8 tests" corrected
//!     to 9 committed `#[test]` fns in the impl sidecar + TRACK-U row.
//! `defect_n_w8sin_rev*` pins flip green via production fixes — zero
//! edits to the review file's defect tests (the only byte-level edit
//! inside `r_rev_w8_sparse_init_null.rs` is the integrator-owned
//! TRACK-U census literal re-aim, same convention as every corr lane
//! before this one).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w8_sparse_init_null.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w8_sparse_init_null.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt";
    const REVIEW: &str = "docs/reviews/REVIEW_W8_SPARSE_INIT_NULL.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W8_SPARSE_INIT_NULL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w8-sparse-init-null.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// F-W8SIN-REV-1: the evidence log the lane's pins + sidecar name
    /// is committed at the corr tip, and it carries the verbatim
    /// unioned bound (VMXON → plan → composed EFER → live console →
    /// the fortify memset panic) with every named defect class
    /// absent.
    #[test]
    fn f1_evidence_log_committed_with_bound() {
        assert!(
            anchor_path(LOG).exists(),
            "F-W8SIN-REV-1: evidence log still absent at corr tip"
        );
        let log = read_anchor(LOG);
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "efer=0xd01",
            "Linux version 6.6.14-0-virt",
            "detected buffer overflow in memset",
            "RIP: 0010:fortify_panic",
            "Kernel panic - not syncing: Attempted to kill the idle task",
        ] {
            assert!(log.contains(needle), "evidence log missing {needle:?}");
        }
        for gone in ["reason=0x80000021", "sparse_init+", "w4 ept violation"] {
            assert!(
                !log.contains(gone),
                "corr evidence carries a defect class: {gone}"
            );
        }
    }

    /// F-W8SIN-REV-2: `Pit2::tick` wraps modulo the reload latch — the
    /// underflowing subtraction arm is gone and the modulo loop shape
    /// is committed.
    #[test]
    fn f2_pit2_tick_wraps_modulo_reload() {
        let con = read_anchor(CONSUMER);
        assert!(
            !con.contains("self.reload - (PIT2_TICKS_PER_EXIT - self.count)"),
            "Pit2::tick still underflows — wrap modulo the reload latch"
        );
        for needle in [
            "let mut ticks = PIT2_TICKS_PER_EXIT / PIT2_TICKS_PER_GRAIN;", /* Re-aim (sweep-w13): count_down debits per-grain ticks over PitChan */
            "ticks -= left;",
            "c.count = if c.periodic { c.reload } else { 0x1_0000 };",
            "c.count = left - ticks;",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// F-W8SIN-REV-3: the unioned EFER arm — door word forwarded AND
    /// LMA re-derived from authored LME && landed CR0.PG; the leg
    /// forwards through `vcpu_sreg_write` with the shadow kept; both
    /// sync sites read the landed field.
    #[test]
    fn f3_efer_union_forward_and_rederive() {
        let vmx = read_anchor(VMX);
        let arm_at = vmx
            .find("VCPU_SREG_EFER - crate::syscall::VCPU_REG_END")
            .expect("sreg_effective EFER arm");
        let arm = &vmx[arm_at..(arm_at + 3000).min(vmx.len())];
        for needle in [
            "vmread(VMCS_GUEST_CR0)",
            "value & EFER_LME != 0",
            "cr0 & CR0_PG != 0",
            "(value & !EFER_LMA) | lma",
        ] {
            assert!(arm.contains(needle), "EFER arm missing union {needle}");
        }
        assert!(
            !vmx.contains("sync_ia32e_entry_bit(sregs.get("),
            "raw-stash EFER sync still drives VM_ENTRY_CONTROLS"
        );
        let vmxf = flat(&vmx);
        assert!(
            vmxf.contains(
                "letlanded=unsafe{vmread(VMCS_GUEST_EFER)}?;sync_ia32e_entry_bit(landed)?"
            ) && vmxf.contains("sync_ia32e_entry_bit(unsafe{vmread(VMCS_GUEST_EFER)}?)?"),
            "a sync site lost the landed-field read-back"
        );
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)")
                && leg.contains("efer = p1"),
            "linux_leg.rs lost the unioned door-EFER forward or the shadow"
        );
        // The fold arbitration: Pit2's real model owns the 0x42 read;
        // the rolling-byte arm is gone while pit_count still edges
        // the 0x61 gate bit.
        assert!(
            !leg.contains("pit_count & 0xFF"),
            "the redundant 0x42 rolling-byte arm shadows Pit2.read()"
        );
        assert!(
            leg.contains("pit_count") && leg.contains("pit2.read_port_b()"), /* Re-aim (sweep-w13): w10 retired the pit_count toggle — 0x61 edge arm reads Pit2::read_port_b */
            "0x61 gate-edge arm or Pit2 wiring lost"
        );
    }

    /// F-W8SIN-REV-4: bookkeeping matches the committed tree — 9
    /// `#[test]` fns in the lane pin module, "9 pins" in the sidecar
    /// and "9 tests" in the TRACK-U row.
    #[test]
    fn f4_pin_count_bookkeeping_nine() {
        let pins = read_anchor(LANE_PINS);
        let count = pins
            .lines()
            .filter(|line| line.trim_start() == "#[test]")
            .count();
        assert_eq!(count, 9, "lane pin module test count drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("9 pins") && !sidecar.contains("(new, 8 pins)"),
            "impl sidecar still miscounts the pin module"
        );
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker
            .lines()
            .find(|l| l.starts_with("| w8-sparse-init-null |"))
            .expect("impl row");
        assert!(
            impl_row.contains("9 tests"),
            "TRACK-U impl row still miscounts the pin module"
        );
    }

    /// The review's expected-red defect pins exist and now read green
    /// (the suite's own run is the flip evidence — this pin just
    /// anchors their names).
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        for needle in [
            "fn defect_n_w8sin_rev1_evidence_log_committed",
            "fn defect_n_w8sin_rev2_pit2_tick_wraps_at_reload",
            "fn defect_n_w8sin_rev3_efer_lma_rederived_from_lme_and_pg",
        ] {
            assert!(rev.contains(needle), "rev pin missing {needle}");
        }
    }

    /// The review doc carries the corrective addendum recording the
    /// closure.
    #[test]
    fn review_addendum_records_closure() {
        let review = read_anchor(REVIEW);
        for needle in ["corr-w8-sparse-init-null", "CLOSED"] {
            assert!(review.contains(needle), "review missing {needle}");
        }
    }

    /// TRACK-U `| ` census at the corr head: 525 rows (the merged
    /// union's 524 + this corr END row); the last row is this lane's
    /// (or a successor's own END append).
    #[test]
    fn tracker_census() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */
            /* Re-aim (corr-w8-sparse-init-null): merged union 524 +1 corr END row */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w8_sparse_init_null::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w8-sparse-init-null |") || successor_admits(last_row),
            "TRACK-U END row drifted: {last_row}"
        );
    }

    /// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
    /// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14
    /// cells at live recount, lane doc + sidecar needles.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let corr_row = tracker
            .lines()
            .find(|l| l.starts_with("| corr-w8-sparse-init-null |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w8-sparse-init-null")
                && corr_row.contains("REVIEW_W8_SPARSE_INIT_NULL.md"),
            "corr END row names the branch + review doc"
        );
        for row_label in ["| w8-sparse-init-null |", "| rev-w8-sparse-init-null |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w8-sparse-init-null"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w8_sparse_init_null\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w8-sparse-init-null |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w8_sparse_init_null;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
        // R0_14 — every pinned figure re-derived against the tree.
        let r0 = read_anchor(R0_14);
        let total_row = r0
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            kernel_src_loc(),
            "R0_14 total LoC drifted"
        );
        let arch_row = r0
            .lines()
            .find(|l| l.starts_with("| `arch/"))
            .expect("arch/ row");
        assert_eq!(
            loc_cell(arch_row),
            cluster_loc("kernel/src/arch"),
            "R0_14 arch/ LoC drifted"
        );
        assert!(r0.contains("Re-aim (corr-w8-sparse-init-null)"));
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-W8SIN-REV-1",
            "F-W8SIN-REV-2",
            "F-W8SIN-REV-3",
            "F-W8SIN-REV-4",
            "CLOSED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w8-sparse-init-null",
            "VERDICT: CLOSED",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// R0_14-style per-file LoC cell: the row's second `|`-delimited
    /// number cell (the file-count cell is column 2; the LoC figure
    /// is column 3).
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// Live newline census of a kernel/src subtree (R0_14 §1's
    /// `find | cat | wc -l` convention).
    fn cluster_loc(rel: &str) -> u64 {
        let root = crate::source_pins::repo_root();
        let mut loc = 0u64;
        let mut stack = vec![root.join(rel)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("cluster walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        loc
    }

    fn kernel_src_loc() -> u64 {
        cluster_loc("kernel/src")
    }
}
