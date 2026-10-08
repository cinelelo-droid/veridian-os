//! REVIEW lane pin file — `rev/w7-linux-guest-init`, review of lane
//! `w7-linux-guest-init` (PR #99 → `wave1/integration`, commit
//! `5eeae5059`). Findings and re-derived evidence live in
//! `docs/reviews/REVIEW_W7_LINUX_GUEST_INIT.md`; this file pins the
//! review's claims so nothing below drifts silently.
//!
//!   - presence anchors for the committed nested-VMX compose fixes
//!     (CR4 SMXE mask / `emulate_cr4_write` / qual[11:8] GPR decode /
//!     controls-tail entry-ctl re-glue) plus the entry-fail image
//!     dump the lane added,
//!   - the committed evidence-log bound (serial chain, panic, halt
//!     tally) and the honest absent `/init` marker,
//!   - lane bookkeeping anchors (pin file, doc, sidecar, TRACK-U row,
//!     lib.rs decls),
//!   - census cells re-derived first-hand at this head,
//!   - `defect_n_w7lgi_rev*` expected-red pins for real defects —
//!     each asserts the fix contract; red here, green when a corr
//!     lane resolves the finding (see the review for the mapping),
//!   - review bookkeeping (this file is the review's last mod; the
//!     TRACK-U row sits at END with a successor-admit hatch).

use std::path::Path;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_pins::read_anchor;

    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w7_linux_guest_init.rs";
    const LANE_DOC: &str = "docs/tracku/W7_LINUX_GUEST_INIT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w7-linux-guest-init.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W7_LINUX_GUEST_INIT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w7-linux-guest-init.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// The committed compose fixes are present and shaped as claimed —
    /// re-derived from the diff, not the lane doc.
    #[test]
    fn nested_compose_fixes_present() {
        let vmx = read_anchor(VMX);
        let vmxf = flat(&vmx);
        let run = read_anchor(VMXRUN);
        let runf = flat(&run);
        for needle in [
            "const CR4_SMXE: u64 = 1 << 14",
            "VMCS_CTRL_CR4_GUEST_HOST_MASK, CR4_VMXE | CR4_SMXE",
            "CR4_VMXE | CR4_SMXE",
            "fn emulate_cr4_write(",
            "fn sreg_shadow_field(",
            "fn sreg_effective(",
            "VMCS_CTRL_CR4_READ_SHADOW",
            "entry-fail image",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle:?}");
        }
        // The controls tail re-glues entry-ctl bit9 from the live
        // GUEST_EFER on every resume — the lane's own sync call.
        assert!(
            vmxf.contains("vmread(VMCS_GUEST_EFER)?};sync_ia32e_entry_bit(guest_efer)?;"),
            "vmx.rs controls tail missing the live-EFER bit9 re-glue"
        );
        for needle in [
            "fn cr_access_source_gpr(",
            "fn cr_access_set_gpr(",
            "vmx::emulate_cr4_write(value",
            "w7 entry image",
        ] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle:?}");
        }
        // The qual[11:8] GPR decode covers all 16 regs with rsp sourced
        // from the frame stash (the absent-RSP case is load-bearing).
        for needle in [
            "4=>regs.rsp",
            "4=>regs.rsp=value",
            "(ctx.qualification&0xf)==4",
            "(ctx.qualification>>4)&0x3==1",
        ] {
            assert!(runf.contains(needle), "vmxrun.rs decode missing {needle:?}");
        }
    }

    /// The evidence log exists and carries the exact bound the lane
    /// claims — banner → sparse_init fault → panic → halt tally —
    /// with the /init marker honestly absent.
    #[test]
    fn evidence_log_bound_verbatim_and_init_honestly_absent() {
        let log = read_anchor(EVIDENCE);
        for needle in [
            "Linux version 6.6.14-0-virt",
            "RIP: 0010:sparse_init+0xa28/0xd00",
            "Kernel panic - not syncing: Attempted to kill the idle task",
            "w4 guest halt after exits=13958",
            "w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0",
            "w7 efer write swallowed",
        ] {
            assert!(log.contains(needle), "evidence log missing {needle:?}");
        }
        assert!(
            !log.contains("/init"),
            "evidence log unexpectedly contains an /init marker"
        );
    }

    /// The lane's own bookkeeping artifacts are in the tree it landed.
    #[test]
    fn lane_bookkeeping_present() {
        for rel in [LANE_PIN, LANE_DOC, LANE_SIDECAR] {
            let body = read_anchor(rel);
            assert!(!body.is_empty(), "{rel} is empty");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w7-linux-guest-init |"),
            "TRACK-U missing the w7-linux-guest-init row"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w7_linux_guest_init\"",
            "pub mod r_w7_linux_guest_init;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle:?}");
        }
    }

    /// Census cells, re-counted at this head — the review re-derives
    /// rather than trusting the prompt's or the lane's figures.
    #[test]
    fn census_cells() {
        let src = crate::source_pins::repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        for entry in walk(&src) {
            if entry.extension().and_then(|e| e.to_str()) == Some("rs") {
                files += 1;
                loc += std::fs::read(&entry)
                    .expect("read")
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count();
            }
        }
        assert_eq!(files, 250, "kernel/src .rs file count" /* heal (w25-heal-derived, r_rev_w7_linux_guest_init::census_cells): 248 -> 250 -- live recount */ );
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +175 linux-init chain fused */ /* Re-aim (corr-w7-linux-guest-init): live recount at corr tip — merged union legs + corr carrier/EFER legs */
            "kernel/src LoC at rev head"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        assert_eq!(
            files,
            248, /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
            "kernel/src .rs file count"
        );
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +175 linux-init chain fused */ /* Re-aim (corr-w7-linux-guest-init): live recount at corr tip — merged union legs + corr carrier/EFER legs */
            "kernel/src LoC at rev head"
        );

        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */ /* Re-aim (corr-w7-linux-guest-init): merged union +1 corr END row */
            "TRACK-U row count at rev head"
        ); /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// F-W7LGI-REV-1 (critical): the carrier accommodations the bound
    /// depends on were never committed — `linux_leg.rs` carries neither
    /// the `earlycon` cmdline nor the `w7 efer write swallowed` leg, and
    /// `consumer.rs` still advertises INVPCID in leaf-7 EBX. Red while
    /// the committed tree cannot regenerate the bound; green when a
    /// corr lands the carrier legs (or their kernel-side equivalent).
    #[test]
    fn defect_n_w7lgi_rev1_carrier_accommodations_uncommitted() {
        let leg = read_anchor(LINUX_LEG);
        let consumer = read_anchor(CONSUMER);
        // Re-aim (corr-w8-sparse-init-null): the unioned merge
        // dropped the carrier swallow in favor of w8's door-forward —
        // the authored word now lands through `vcpu_sreg_write` with
        // LMA re-derived in the VMX layer (the fixed shape on both
        // axes: door forward AND architectural compose).
        let accommodated = leg.contains("earlycon=uart,io,0x3f8,115200")
            && leg.contains("vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)")
            && !flat(&consumer).contains("(1<<0)|(1<<3)|(1<<7)|(1<<8)|(1<<10)");
        assert!(
            accommodated,
            "F-W7LGI-REV-1: the carrier accommodations are absent — \
             linux_leg.rs has no earlycon cmdline / EFER swallow and \
             consumer.rs still advertises INVPCID; the claimed \
             sparse_init bound is not reproducible from the committed \
             tree (see REVIEW_W7_LINUX_GUEST_INIT.md)"
        );
    }

    /// F-W7LGI-REV-3 (major): door-authored GUEST_EFER lands verbatim —
    /// `sreg_effective` has no EFER arm — so the authored word (which
    /// cannot carry LMA) enters the field and the lane's own
    /// `sync_ia32e_entry_bit` de-glues entry bit9 while the guest is
    /// in IA-32e mode → every nested vmresume fails guest-state
    /// checks. Red while the verbatim write is the only path; green
    /// when the apply path composes LMA (an EFER arm in
    /// `sreg_effective`) or the door write stops landing verbatim.
    #[test]
    fn defect_n_w7lgi_rev3_door_efer_verbatim_drops_composed_lma() {
        let vmx = read_anchor(VMX);
        let eff = vmx
            .split("fn sreg_effective")
            .nth(1)
            .and_then(|tail| tail.split("\n}").next())
            .expect("sreg_effective body");
        let leg = read_anchor(LINUX_LEG);
        let composed_kernel_side = eff.contains("VCPU_SREG_EFER");
        let declined_consumer_side =
            !flat(&leg).contains("vcpu_sreg_write(vcpu_cptr,VCPU_SREG_EFER,p1)");
        assert!(
            composed_kernel_side || declined_consumer_side,
            "F-W7LGI-REV-3: door-authored EFER lands verbatim — \
             sreg_effective lacks an EFER arm to compose LMA and \
             linux_leg.rs still passes the door write through; \
             deterministic nested entry-fail livelock \
             (see REVIEW_W7_LINUX_GUEST_INIT.md)"
        );
    }

    /// Review bookkeeping: pin mod at lib.rs END, sorted MODS/ROWS
    /// admits, the review doc and sidecar present, and the TRACK-U
    /// END row — census 509 = 508 + this review's row.
    #[test]
    fn bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w7_linux_guest_init;" || crate::successor_admits(last_mod),
            "rev pin mod must sit at lib.rs END (or a successor's END decl)"
        );
        let flat_lib = flat(&lib);
        for needle in [
            "\"r_rev_w7_linux_guest_init\"",
            "\"|rev-w7-linux-guest-init|\"",
        ] {
            assert!(flat_lib.contains(needle), "lib.rs missing {needle}");
        }
        let review = read_anchor(REVIEW);
        for needle in [
            "REVISE",
            "F-W7LGI-REV-1",
            "F-W7LGI-REV-2",
            "F-W7LGI-REV-3",
            "F-W7LGI-REV-4",
            "F-W7LGI-REV-5",
            "2c/2M/1m/0n",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE: feat/w7-linux-guest-init",
            "BRANCH: rev/w7-linux-guest-init",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */ /* Re-aim (corr-w7-linux-guest-init): merged union +1 corr END row */ /* Re-aim (rev-w7-linux-guest-init): +1 review END row */
            /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this review's END row)"
         /* heal (w25-heal-derived, r_rev_w7_linux_guest_init::bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w7-linux-guest-init |")
                || crate::successor_admits(last_row),
            "last TRACK-U row is not the rev row (and no successor admits it)"
        );
    }
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}
