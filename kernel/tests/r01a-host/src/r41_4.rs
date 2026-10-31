//! Phase 41.4 (p41/4-silicon) — the silicon column (doc): structural pins
//! over `kernel/logs/r41-k/NOTES.md` — the two-column run-ready record
//! (DQ-41-4(a) — one file, two named vendor columns).
//!
//! BOUND (P41-R1/P41-R5): every leg in the file is K/HW-pending —
//! nothing in it is evidence; these pins assert the *record's* shape
//! (the column rosters, every Intel leg carrying trigger+carrier+
//! verdict+gate verbatim, the moot set recorded verbatim and never
//! re-parked, `no vendor twin — <reason>` records named, not
//! invented). They never assert that a leg ran.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const NOTES: &str = "kernel/logs/r41-k/NOTES.md";
    const R39K: &str = "kernel/logs/r39-k/NOTES.md";
    const R38HW: &str = "kernel/logs/r38-hw/NOTES.md";
    const PLAN: &str = "PLAN-PHASE41.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-4-silicon.cmd.txt";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Slice from a `### ` header to the next `###`/`##` header.
    fn leg_body<'a>(hay: &'a str, header: &str) -> &'a str {
        let start = hay
            .find(header)
            .unwrap_or_else(|| panic!("missing leg header {header}"));
        let tail = &hay[start + header.len()..];
        let end = tail
            .find("\n### ")
            .or_else(|| tail.find("\n## "))
            .unwrap_or(tail.len());
        &hay[start..start + header.len() + end]
    }

    /// Slice the section between two `## ` banners.
    fn section<'a>(hay: &'a str, start_mark: &str, end_mark: &str) -> &'a str {
        let start = hay
            .find(start_mark)
            .unwrap_or_else(|| panic!("missing section {start_mark}"));
        let tail = &hay[start..];
        let end = tail
            .find(end_mark)
            .unwrap_or_else(|| panic!("missing section {end_mark}"));
        &tail[..end]
    }

    #[test]
    fn notes_file_exists_with_two_column_banners() {
        let meta = std::fs::metadata(anchor_path(NOTES));
        assert!(meta.is_ok(), "kernel/logs/r41-k/NOTES.md is absent");
        let n = read_anchor(NOTES);
        for banner in [
            "## AMD column — the r39-k inventory promoted verbatim",
            "## Intel column — the authored K-Intel set",
            "## HW-AMD column — the r38-hw campaign promoted verbatim",
            "## HW-Intel column — the named half",
            "## The column roster",
        ] {
            assert!(n.contains(banner), "missing column banner: {banner}");
        }
    }

    #[test]
    fn park_doctrine_verbatim() {
        let n = read_anchor(NOTES);
        assert!(n.contains("Nothing in this file is evidence"));
        assert!(n.contains("run-ready"));
        assert!(n.contains("not run — gated on Intel silicon"));
        // The self-label rule: the Intel column repeats that nothing
        // there is evidence either.
        assert!(n.contains("Nothing in this column is evidence"));
    }

    #[test]
    fn p41r5_doctrine_verbatim() {
        let n = read_anchor(NOTES);
        for s in [
            "no vendor twin — <reason>",
            "single-vendor",
            "never silently dropped",
            "closed-as-moot",
            "never re-parked",
            "DQ-41-4(a)",
            "P41-R5",
            "zero silent drops",
        ] {
            assert!(n.contains(s), "missing doctrine text: {s}");
        }
    }

    #[test]
    fn roster_table_covers_every_leg() {
        let n = read_anchor(NOTES);
        let roster = section(
            &n,
            "## The column roster",
            "## The Intel provisioning gate",
        );
        for row in [
            "| **K-1**", "| **K-2**", "| **A-29-1**", "| **K-3**", "| **K-4**",
            "| **K-5**", "| **§9.5**", "| **F-22-9**", "| **31-K1..31-K6**",
            "| **32-K1..32-K5**", "| **33-K1..33-K3**", "| **34-K1**",
            "| **35-K1**", "| **36-K1**", "| **K-36-1**", "| **K-36-2**",
            "| **36-K2**", "| **36-K3**", "| **36-K4**", "| **37-K1**",
            "| **37-K2**", "| **38-K-1**", "| **38-K-2**", "| **38-K-3**",
            "| **38-K-4**", "| **39-K-1..39-K-5**", "| **I.3B-AMD**",
            "| **KI-1..KI-7**", "| **38-HW-1..38-HW-4**",
        ] {
            assert!(
                roster.contains(row),
                "roster missing row {row} — silent drop"
            );
        }
    }

    #[test]
    fn roster_counts_verbatim() {
        let n = read_anchor(NOTES);
        assert!(n.contains("AMD column — 42 legs"));
        assert!(n.contains("Intel column — 7 legs"));
        assert!(n.contains("HW-AMD — 4 legs"));
        assert!(n.contains("HW-Intel — 2 legs"));
    }

    #[test]
    fn amd_carried_core_legs_present() {
        let n = read_anchor(NOTES);
        for h in [
            "### K-1 — the refusal leg re-run under KVM",
            "### K-2 — real `vmrun` exit matrix",
            "### K-3 — host-tick `ExternalInterrupt` preemption pin",
            "### K-4 — live pause/teardown",
            "### K-5 — bulk-map live-map sanity",
            "### §9.5 currency cleanliness",
        ] {
            assert!(n.contains(h), "missing AMD leg {h}");
        }
        // The A-29-1 traversal + F-22-9 wrapper table are named.
        assert!(n.contains("Cpuid→Io→Msr→Msr→Npf→Halt"));
        assert!(n.contains("## F-22-9 — `libveridian` wrapper coverage"));
    }

    #[test]
    fn amd_moot_set_verbatim_never_reparked() {
        let n = read_anchor(NOTES);
        assert_eq!(
            count(&n, "### 31-K"),
            6,
            "the moot set must carry all six 31-K legs verbatim"
        );
        for h in [
            "### 31-K1", "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5",
            "### 31-K6",
        ] {
            assert!(n.contains(h));
        }
        assert!(n.contains("ORPHANED — closed-as-moot"));
        assert!(n.contains("closed-as-moot"));
        assert!(n.contains("never re-parked"));
    }

    #[test]
    fn amd_repointed_set_32_present() {
        let n = read_anchor(NOTES);
        assert_eq!(count(&n, "### 32-K"), 5);
        for h in [
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
        ] {
            assert!(n.contains(h));
        }
    }

    #[test]
    fn amd_repointed_set_33_34_35_36_38k1_present() {
        let n = read_anchor(NOTES);
        assert_eq!(count(&n, "### 33-K"), 3);
        for h in [
            "### 33-K1", "### 33-K2", "### 33-K3", "### 34-K1", "### 35-K1",
            "### 36-K1 —", "### 38-K-1 —",
        ] {
            assert!(n.contains(h), "missing re-pointed leg {h}");
        }
    }

    #[test]
    fn amd_unchanged_mechanism_legs_present() {
        let n = read_anchor(NOTES);
        for h in [
            "### K-36-1", "### K-36-2", "### 36-K2", "### 36-K3", "### 36-K4",
            "### 37-K1", "### 37-K2", "### 38-K-2", "### 38-K-3",
            "### 38-K-4",
        ] {
            assert!(n.contains(h), "missing unchanged leg {h}");
        }
    }

    #[test]
    fn amd_phase39_legs_present() {
        let n = read_anchor(NOTES);
        assert_eq!(count(&n, "### 39-K-"), 5);
        for h in [
            "### 39-K-1", "### 39-K-2", "### 39-K-3", "### 39-K-4",
            "### 39-K-5",
        ] {
            assert!(n.contains(h));
        }
    }

    #[test]
    fn amd_disposition_table_verbatim() {
        let n = read_anchor(NOTES);
        for s in [
            "ORPHANED — closed-as-moot",
            "RE-POINTED — carrier changes",
            "RE-POINTED — subject re-formed",
            "**UNCHANGED**",
            "## The 39.4 removal's effect on the carried inventory — DQ-39-9(a)",
        ] {
            assert!(n.contains(s), "missing disposition text: {s}");
        }
    }

    #[test]
    fn amd_gate_verbatim() {
        let n = read_anchor(NOTES);
        for s in [
            "test -e /dev/kvm",
            "grep -m1 '^flags' /proc/cpuinfo | grep -qw svm",
            "grep -m1 '^flags' /proc/cpuinfo | grep -qw npt",
            "grep -m1 '^flags' /proc/cpuinfo | grep -qw nrip_save",
            "cat /sys/module/kvm_amd/parameters/nested",
            "must print 1 (or Y)",
        ] {
            assert!(n.contains(s), "missing AMD gate text: {s}");
        }
    }

    #[test]
    fn amd_verbatim_integrity_against_r39k() {
        let r39 = read_anchor(R39K);
        let n = read_anchor(NOTES);
        // The K-1 trigger text, the 39-K-5 verdict text, and the
        // conventions header are carried byte-verbatim.
        for probe in [
            "## The runner shape",
            "## K-leg conventions",
            "## Open items the K phase settles at first boot",
            "## Carries re-affirmed at 39.6",
        ] {
            assert!(r39.contains(probe) && n.contains(probe), "{probe}");
        }
        // Mid-body verbatim lines of K-1 and K-2 survive byte-identical.
        let k1 = leg_body(&r39, "### K-1 —");
        let k2 = leg_body(&r39, "### K-2 —");
        let probes: Vec<&str> = k1
            .lines()
            .chain(k2.lines())
            .filter(|l| l.len() > 60)
            .collect();
        for frag in &probes {
            assert!(
                n.contains(frag),
                "carried body line dropped or mutated: {frag}"
            );
        }
        assert!(!probes.is_empty(), "no substantial verbatim lines probed");
    }

    #[test]
    fn amd_i3b_leg_authored() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### I.3B-AMD");
        for s in [
            "**Trigger.**",
            "**Carrier.**",
            "**Verdict family.**",
            "**Gate.**",
            "XCPU-7",
            "L-IRQ-1",
            "WS4-CANON-1",
            "-smp",
        ] {
            assert!(body.contains(s), "I.3B-AMD missing {s}");
        }
    }

    #[test]
    fn intel_column_all_seven_legs() {
        let n = read_anchor(NOTES);
        for h in [
            "### KI-1", "### KI-2", "### KI-3", "### KI-4", "### KI-5",
            "### KI-6", "### KI-7",
        ] {
            assert!(n.contains(h), "missing Intel leg {h}");
        }
        assert_eq!(count(&n, "### KI-"), 7);
    }

    #[test]
    fn intel_legs_carry_quadruple_and_gate() {
        let n = read_anchor(NOTES);
        for h in [
            "### KI-1", "### KI-2", "### KI-3", "### KI-4", "### KI-5",
            "### KI-6", "### KI-7",
        ] {
            let body = leg_body(&n, h);
            for field in [
                "**Trigger.**",
                "**Carrier.**",
                "**Verdict family.**",
                "**Gate.**",
            ] {
                assert!(body.contains(field), "{h} missing {field}");
            }
            assert!(
                body.contains("Not run — gated on Intel silicon"),
                "{h} missing the provisioning gate verbatim"
            );
        }
    }

    #[test]
    fn intel_gate_section_verbatim() {
        let n = read_anchor(NOTES);
        let gate = section(
            &n,
            "## The Intel provisioning gate — verbatim",
            "## AMD column",
        );
        for s in [
            "not run — gated on Intel silicon",
            "nested-VMX KVM",
            "rented bare-metal",
            "DQ-RM-6",
            "grep -qw vmx",
            "kvm_intel/parameters/nested",
        ] {
            assert!(gate.contains(s), "Intel gate missing {s}");
        }
    }

    #[test]
    fn ki1_bare_payload_shape() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-1");
        for s in ["bare-payload", "vmlaunch", "e1000", "VmExit"] {
            assert!(body.contains(s), "KI-1 missing {s}");
        }
    }

    #[test]
    fn ki2_domain_side_init() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-2");
        for s in [
            "tools/linux-guest",
            "`/init`",
            "in-kernel linux-guest consumer is gone",
            "vmm_smoke",
        ] {
            assert!(body.contains(s), "KI-2 missing {s}");
        }
    }

    #[test]
    fn ki3_ept_identity_and_vtd() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-3");
        for s in [
            "EPT identity-DMA",
            "intremap=1",
            "intel-iommu",
            "IRTE",
        ] {
            assert!(body.contains(s), "KI-3 missing {s}");
        }
    }

    #[test]
    fn ki4_vmclear_doorbell() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-4");
        for s in [
            "vmclear",
            "last_cpu",
            "doorbell",
            "quarantine",
            "vmxoff",
        ] {
            assert!(body.contains(s), "KI-4 missing {s}");
        }
    }

    #[test]
    fn ki5_refusal_typed_verbatim() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-5");
        for s in [
            "VMX vmlaunch is host-gated in A3",
            "SYS_ERR_VM_UNSUPPORTED",
            "PG-41-1-2",
        ] {
            assert!(body.contains(s), "KI-5 missing {s}");
        }
    }

    #[test]
    fn ki6_decode_table_keyed() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-6");
        for s in [
            "vmx_exit_reason_to_vmexit",
            "VmxExitRecord",
            "Unknown{raw}",
            "Cpuid",
            "EptViolation",
            "0x4404",
            "0x640a",
            "PG-41-1-8/9",
            "TRIPLE_FAULT",
        ] {
            assert!(body.contains(s), "KI-6 missing {s}");
        }
    }

    #[test]
    fn ki7_i3b_intel_half() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-7");
        for s in ["I.3B", "multi-AP", "WS4-CANON-1", "XCPU-7", "-smp"] {
            assert!(body.contains(s), "KI-7 missing {s}");
        }
    }

    #[test]
    fn no_vendor_twin_records_verbatim() {
        let n = read_anchor(NOTES);
        let roster = section(
            &n,
            "## The column roster",
            "## The Intel provisioning gate",
        );
        // The three per-leg records (preamble/legend named separately).
        assert_eq!(
            count(roster, "no vendor twin — PG-41-1"),
            3,
            "exactly three no-vendor-twin records (K-3, K-36-1, K-36-2)"
        );
        assert!(roster.contains("no vendor twin — PG-41-1-10"));
        assert!(roster.contains("no vendor twin — PG-41-1-15"));
        assert!(roster.contains("named **single-vendor**"));
    }

    #[test]
    fn kernel_prerequisites_renamed_in_roster() {
        let n = read_anchor(NOTES);
        let roster = section(
            &n,
            "## The column roster",
            "## The Intel provisioning gate",
        );
        for s in [
            "svm_exitcode_to_vmexit",
            "VCPU_KICK_IPI_VECTOR",
            "handoff.rs",
            "tools/linux-guest",
            "SYS_DMA_DOMAIN_QUIESCE",
            "SYS_INTERRUPT_MSI_BIND",
            "map_leaf",
        ] {
            assert!(roster.contains(s), "roster missing prereq {s}");
        }
    }

    #[test]
    fn hw_amd_campaign_verbatim() {
        let n = read_anchor(NOTES);
        let r38 = read_anchor(R38HW);
        for h in [
            "## Leg 38-HW-1",
            "## Leg 38-HW-2",
            "## Leg 38-HW-3",
            "## Leg 38-HW-4",
            "## The provisioning flag — P38-R6 binding",
        ] {
            assert!(r38.contains(h) && n.contains(h), "missing {h}");
        }
        assert!(n.contains("RX 7600"));
        // Mid-body verbatim lines of 38-HW-2 survive byte-identical.
        let hw2 = leg_body(&r38, "## Leg 38-HW-2");
        let probes: Vec<&str> =
            hw2.lines().filter(|l| l.len() > 60).collect();
        for frag in &probes {
            assert!(
                n.contains(frag),
                "carried 38-HW-2 line dropped or mutated: {frag}"
            );
        }
        assert!(!probes.is_empty(), "no substantial verbatim lines probed");
    }

    #[test]
    fn hw_intel_named_halves() {
        let n = read_anchor(NOTES);
        for h in ["### HWI-1", "### HWI-2"] {
            let body = leg_body(&n, h);
            for field in [
                "**Trigger.**",
                "**Carrier.**",
                "**Verdict family.**",
                "**Gate.**",
                "Not run — gated on Intel silicon",
            ] {
                assert!(body.contains(field), "{h} missing {field}");
            }
        }
        let hw1 = leg_body(&n, "### HWI-1");
        assert!(hw1.contains("EPT identity-DMA"));
        let hw2 = leg_body(&n, "### HWI-2");
        assert!(hw2.contains("intremap=1") && hw2.contains("VT-d"));
    }

    #[test]
    fn single_vendor_and_neutral_dispositions_named() {
        let n = read_anchor(NOTES);
        let roster = section(
            &n,
            "## The column roster",
            "## The Intel provisioning gate",
        );
        assert!(roster.contains("vendor-neutral"));
        assert!(roster.contains("single-vendor"));
    }

    #[test]
    fn carries_for_41_5_named() {
        let n = read_anchor(NOTES);
        assert!(n.contains("## Carries re-affirmed at 41.4"));
        assert!(n.contains("41.5"));
        assert!(n.contains("Tier 1"));
        assert!(n.contains("P41-R8"));
    }

    #[test]
    fn r39k_file_of_record_unchanged() {
        let r39 = read_anchor(R39K);
        assert!(r39.contains("# r39-k — the parked K legs"));
        assert!(r39.contains("### 39-K-5"));
        let r38 = read_anchor(R38HW);
        assert!(r38.contains("## Leg 38-HW-1"));
    }

    #[test]
    fn self_registered_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r41_4;"));
    }

    #[test]
    fn amd_runner_shape_carried_verbatim() {
        let n = read_anchor(NOTES);
        for s in [
            "## The runner shape",
            "-accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save",
            "-machine q35 -m 256 -smp 4",
            "-device intel-iommu",
        ] {
            assert!(n.contains(s), "runner shape not carried: {s}");
        }
    }

    #[test]
    fn i3b_named_in_both_vendor_columns() {
        let n = read_anchor(NOTES);
        let amd = section(&n, "## AMD column", "## Intel column");
        assert!(
            amd.contains("### I.3B-AMD"),
            "the I.3B re-attempt's AMD half is missing"
        );
        let intel = section(&n, "## Intel column", "## HW-AMD column");
        assert!(
            intel.contains("### KI-7") && intel.contains("I.3B"),
            "the I.3B re-attempt's Intel half is missing"
        );
    }

    #[test]
    fn intel_floor_is_the_typed_refusal() {
        let n = read_anchor(NOTES);
        let body = leg_body(&n, "### KI-1");
        assert!(
            body.contains("typed refusal"),
            "KI-1 must name today's arm floor verbatim"
        );
        assert!(n.contains("VMX vmlaunch is host-gated in A3"));
    }

    #[test]
    fn ledger_row_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r41-4-silicon.cmd.txt sidecar is absent");
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41.4 |") )
            .expect("ledger missing the 41.4 row");
        assert!(
            row.contains("done") && row.contains("phase41 41.4:"),
            "the 41.4 ledger row is incomplete: {row}"
        );
        // Rows after 41.4's may only be the phase's remaining content
        // rows and the review row — the row lands at the table's END.
        let tail_after = ledger.split("| 41.4 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(row_id, "41.5" | "41.6" | "41-inv" | "41-corr" | "41-rev" | "41-ev"),
                "unexpected ledger row after 41.4's: {row_id}"
            );
        }
    }
}
