//! CORRECTIVE leg — lane `w7-linux-guest-init` (KI-2, the Alpine
//! 6.6.14-0-virt `/init` retry on the nested-VMX carrier). Closes
//! `rev/w7-linux-guest-init` @ `3f09bd34` (rev PR #101 →
//! `wave1/integration`, verdict REVISE 2c/2M/1m/0n) on the merged
//! head where the w7-iommu-multi-device + w7-sf-dma-unbind chains
//! fused in (`origin/wave1/integration` @ `96a39d3e`, union-resolved
//! 208-file merge):
//!   * F-W7LGI-REV-1 (c) + F-W7LGI-REV-2 (c): the carrier
//!     accommodations the bound depends on were never committed —
//!     the earlycon cmdline, the EFER door-write swallow, the PIT ch2
//!     rolling reply, the 16550 SCR/IIR/MSR surface, the
//!     `dump_guest_state` transition dump, and the `0x8000_0021`
//!     flap skip now live in `vmm_smoke`'s `linux_leg.rs`, and
//!     `consumer.rs`'s leaf-7 drops INVPCID — the lane's own
//!     `carrier_accommodations_present` pin passes, so the "suite
//!     fully green" claim is honest.
//!   * F-W7LGI-REV-3 (M): door-authored GUEST_EFER landed verbatim —
//!     `sreg_effective` gains an EFER arm composing LMA off the
//!     authored LME && the just-applied CR0.PG, and both apply paths
//!     (`configure_vmcs_guest_state`'s tail + `apply_sregs_to_vmcs`)
//!     sync entry bit9 off the composed value — the self-inflicted
//!     bit9 de-glue livelock closes in the vmxrun/vmx production
//!     path.
//!   * F-W7LGI-REV-4 (M): the 208-file merge is resolved and the
//!     census cells re-aimed at first-hand recounts (kernel/src
//!     156,110/247, TRACK-U 522 /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */, cap/ 16,908 /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */, space.rs 15,625 /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */,
//!     unsafe 626, asm 141).
//!   * F-W7LGI-REV-5 (m): bookkeeping describes the committed tree.
//! The KI-2 leg re-ran first-hand on nested-VMX KVM (QEMU 6.2,
//! `--cpu host --smp 1 --memory 512 --release`, runner verbatim):
//! `exits=13958`, `guest_bytes=5255`, and **zero** `p0=0x80000021`
//! flap exits (28,349 in the lane's own dirty-tree run) — the bound
//! (banner → earlycon → sparse_init+0xa28 NULL → panic → hlt)
//! reproduces verbatim with the storms gone. Evidence:
//! `kernel/logs/w7-linux-guest-init/corr-release.host-smp1-m512.log`.
//! `defect_n_w7lgi_rev*` pins flip green via production fixes — zero
//! edits to the review's defect tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w7_linux_guest_init.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W7_LINUX_GUEST_INIT.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W7_LINUX_GUEST_INIT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w7-linux-guest-init.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/w7-linux-guest-init/corr-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// F-W7LGI-REV-1/2: the carrier accommodations are committed —
    /// every needle the lane pin (and the defect pin) anchors on is
    /// present in the tree the corr leg lands.
    #[test]
    fn f12_carrier_accommodations_committed() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "earlycon=uart,io,0x3f8,115200 nokaslr",
            "pit_count",
            "uart_scratch",
            // Re-aim (corr-w8-sparse-init-null): the unioned merge
            // restored w8's door-forward — the swallow marker is gone
            // (the door EFER write now lands through
            // `vcpu_sreg_write`, the VMX layer re-derives LMA
            // architecturally). The arm's failure-path print is the
            // live marker of that arm.
            "w8 efer write failed",
            "0x8000_0021",
            "fn dump_guest_state",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let con = read_anchor(CONSUMER);
        assert!(con.contains("INVPCID stays out"));
        assert!(
            !flat(&con).contains("(1<<0)|(1<<3)|(1<<7)|(1<<8)|(1<<10)"),
            "consumer.rs still advertises INVPCID in leaf-7 EBX"
        );
        // Re-aim (corr-w8-sparse-init-null): union — the door write
        // is forwarded again AND safe: `sreg_effective` strips LMA
        // off the authored word and re-derives it from authored
        // LME && landed CR0.PG, so the forward no longer wedges the
        // entry the swallow protected against. The shadow
        // (`efer = p1`) stays for rdmsr replies.
        assert!(
            flat(&leg).contains("vcpu_sreg_write(vcpu_cptr,VCPU_SREG_EFER,p1)")
                && leg.contains("efer = p1"),
            "unioned linux_leg.rs dropped the door-EFER forward or the shadow"
        );
    }

    /// F-W7LGI-REV-3: `sreg_effective` carries the EFER arm that
    /// composes LMA from the authored LME && the just-applied CR0.PG,
    /// and both apply paths sync entry bit9 off the composed value.
    #[test]
    fn f3_door_efer_composes_lma() {
        let vmx = read_anchor(VMX);
        let eff = vmx
            .split("fn sreg_effective")
            .nth(1)
            .and_then(|tail| tail.split("\n}").next())
            .expect("sreg_effective body");
        assert!(
            eff.contains("VCPU_SREG_EFER") && eff.contains("EFER_LMA"),
            "sreg_effective missing the EFER LMA-compose arm"
        );
        let vmxf = flat(&vmx);
        // Re-aim (corr-w8-sparse-init-null): under the unioned
        // compose the LANDED VMCS field IS the composed value, and
        // reading it back is strictly stronger (it also tracks any
        // masking the vmwrite itself applied) — both apply paths
        // sync bit9 off `vmread(VMCS_GUEST_EFER)`.
        assert!(
            vmxf.contains("sync_ia32e_entry_bit(unsafe{vmread(VMCS_GUEST_EFER)}?)?"),
            "configure tail does not sync bit9 off the landed EFER"
        );
        assert!(
            vmxf.contains(
                "letlanded=unsafe{vmread(VMCS_GUEST_EFER)}?;sync_ia32e_entry_bit(landed)?"
            ),
            "apply path does not sync bit9 off the landed EFER"
        );
    }

    /// The corr re-run's committed evidence: the bound reproduces
    /// verbatim (banner → sparse_init → panic → halt tally) AND the
    /// F-3 storm signature is gone — zero `0x80000021` flap exits,
    /// no `0xffffffff8100023b` frozen-rip lines.
    #[test]
    fn corr_evidence_reproduces_bound_and_stops_storms() {
        let log = read_anchor(EVIDENCE);
        for needle in [
            "Linux version 6.6.14-0-virt",
            "earlycon: uart0 at I/O port 0x3f8",
            "RIP: 0010:sparse_init+0xa28/0xd00",
            "Kernel panic - not syncing: Attempted to kill the idle task",
            "w4 guest halt after exits=13958",
            "w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0",
            "w7 efer write swallowed",
            "w7 state cr0-pg:",
            "w7 seg cs: sel=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "corr evidence missing {needle:?}");
        }
        assert!(
            !log.contains("0xffffffff8100023b") && !log.contains("p0=0x80000021"),
            "F-3 storm signature present in the corr run"
        );
        // The bound stays honest — /init is still not reached
        // (sparse_init NULL deref is lane w8-sparse-init-null's).
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "corr run reached /init — update the bound pins"
        );
    }

    /// The review's expected-red pins exist and now read green (the
    /// suite's own run is the flip evidence — this pin just anchors
    /// their names).
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        for needle in [
            "fn defect_n_w7lgi_rev1_carrier_accommodations_uncommitted",
            "fn defect_n_w7lgi_rev3_door_efer_verbatim_drops_composed_lma",
        ] {
            assert!(rev.contains(needle), "rev pin missing {needle}");
        }
    }

    /// The review doc carries the corrective addendum recording the
    /// closure.
    #[test]
    fn review_addendum_records_closure() {
        let review = read_anchor(REVIEW);
        for needle in ["corr-w7-linux-guest-init", "CLOSED"] {
            assert!(review.contains(needle), "review missing {needle}");
        }
    }

    /// TRACK-U `| ` census at the corr head: 519 rows (the merged
    /// union's 518 + this corr END row); the last row is this lane's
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
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */
            /* Re-aim (corr-w7-linux-guest-init): +1 corr END row at merged union tip */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w7_linux_guest_init::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w7-linux-guest-init |") || successor_admits(last_row),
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
            .find(|l| l.starts_with("| corr-w7-linux-guest-init |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w7-linux-guest-init")
                && corr_row.contains("REVIEW_W7_LINUX_GUEST_INIT.md"),
            "corr END row names the branch + review doc"
        );
        for row_label in ["| w7-linux-guest-init |", "| rev-w7-linux-guest-init |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w7-linux-guest-init"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w7_linux_guest_init\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w7-linux-guest-init |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w7_linux_guest_init;" || successor_admits(last_mod),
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
            kernel_src_loc() as u64,
            "R0_14 total LoC drifted"
        );
        let cap_row = r0
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 cap/ LoC drifted"
        );
        assert!(r0.contains("Re-aim (corr-w7-linux-guest-init)"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W7LGI-REV-1", "F-W7LGI-REV-3", "REVISE"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w7-linux-guest-init",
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
