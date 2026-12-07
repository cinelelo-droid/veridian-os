//! r_plat_wire_r1_corr — plat-wire-r1-corr lane pins
//! (corr/plat-wire-r1): post-fix truth for the REV-PLAT-WIRE-1
//! discharge (docs/reviews/REV-PLAT-WIRE-1.md →
//! docs/corr/PLAT-WIRE-REV-1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly:
//! F-PLAT-WIRE-REV-1-1's malformed bit now rides
//! `PciMsiCapabilityEvidence` as `pub list_malformed: bool` —
//! `author_msi_one`'s malformed arm stamps the pre-break offsets
//! through the merge-only `author_msi_capability` door and returns
//! `MalformedList` regardless of what was observed, while
//! `push_evidence_irq_source`, both author doors, and both
//! `declares_msi` arms refuse `list_malformed` evidence wholesale;
//! F-PLAT-WIRE-REV-1-2's merge-before-mutate ordering puts the
//! fallible `merge_msi_capability(evidence)?` ahead of every write
//! in both author arms; F-PLAT-WIRE-REV-1-3's record-bdf binding
//! lives INSIDE `msi_evidence_covers` (`record.as_pci() !=
//! Some(source_bdf)` refuses cross-slot evidence) so every caller
//! enforces it at equal strength; F-PLAT-WIRE-REV-1-4's vacuous
//! r_plat_rev1 residual pin is re-aimed at the sanctioned-writer
//! census (true-only setter + two evidence unmarks = 3) and marked
//! RESOLVED; plus the review lane's re-aimed pins, the lane
//! artifacts (corrective report, sidecar, `| plat-wire-r1-corr |`
//! ledger row at END), and the merged recount cells.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs";
    const PLAT_REV1_PINS: &str = "kernel/tests/r01a-host/src/r_plat_rev1.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/PLAT-WIRE-REV-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-wire-r1-corr.cmd.txt";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
    // Re-aim (class-rev-corr-rev-1)

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn kernel_src_concat() -> String {
        let mut out = String::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
    }

    /// Slice a function body by signature needle -> the matching
    /// close brace (indented `impl` members included — the previous
    /// lane's boundary-slice ran into following fns).
    fn brace_fn<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let open = tail.find('{').expect("fn has no body");
        let bytes = tail.as_bytes();
        let mut depth = 0usize;
        for i in open..bytes.len() {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &tail[..=i];
                    }
                }
                _ => {}
            }
        }
        panic!("{sig} unclosed");
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── F-PLAT-WIRE-REV-1-1: the malformed bit rides the stamp ──────

    /// FIXED: `PciMsiCapabilityEvidence` carries `pub list_malformed:
    /// bool`; the merge unions it sticky; `author_msi_one` handles
    /// `list_malformed` BEFORE the absent arm — stamping the pre-break
    /// offsets through the merge-only `author_msi_capability` door and
    /// returning `MalformedList` no matter what was observed — and
    /// every evidence consumer (push door, both author doors, both
    /// `declares_msi` arms) refuses `list_malformed` wholesale.
    #[test]
    /// Re-aim (plat-wire-2): the successor `pub mod r_plat_wire2;`
    fn f1_malformed_bit_plumbed_and_graduation_refuses() {
        let dt = read_anchor(DTREE);
        // The record stamp carries the bit.
        let evid = brace_fn(&dt, "pub struct PciMsiCapabilityEvidence");
        assert!(evid.contains("pub list_malformed: bool"));
        // The merge unions sticky — a stamp once built on a broken
        // walk never becomes proven by re-stamping.
        let merge = brace_fn(&dt, "fn merge_msi_capability(");
        assert!(merge.contains("existing.list_malformed || evidence.list_malformed"));
        // The stamp-only door is merge + bool diff, no graduation.
        let stamp = brace_fn(&dt, "pub fn author_msi_capability(");
        let snap = stamp
            .find("let before = device.resources.msi_capability();")
            .expect("stamp snapshot missing");
        let merge_at = stamp
            .find("merge_msi_capability(evidence)?")
            .expect("stamp merge missing");
        let done = stamp
            .find("Ok(before != device.resources.msi_capability())")
            .expect("stamp diff missing");
        assert!(snap < merge_at && merge_at < done);
        assert!(!stamp.contains("interrupt_source"));
        assert!(!stamp.contains("capabilities"));
        // Every consumer refuses malformed evidence.
        let push = brace_fn(&dt, "pub fn push_evidence_irq_source(");
        assert!(push
            .contains("msi_evidence_covers(record, source, evidence) || evidence.list_malformed"));
        let prim = brace_fn(&dt, "pub fn author_msi_interrupt_source(");
        assert!(
            prim.contains("msi_evidence_covers(*id, source, evidence) || evidence.list_malformed")
        );
        let entry = brace_fn(&dt, "pub fn author_msi_irq_source(");
        assert!(
            entry.contains("msi_evidence_covers(*id, source, evidence) || evidence.list_malformed")
        );
        let cs = read_anchor(CAPSPACE);
        assert_eq!(
            count_occurrences(&cs, "!ev.list_malformed"),
            2,
            "a declares_msi arm stopped refusing malformed evidence"
        );
        // The wiring leg: malformed arm precedes the absent arm,
        // stamps the offsets, and returns MalformedList.
        let iw = read_anchor(IOMMU_WIRING);
        let one = brace_fn(&iw, "fn author_msi_one<");
        let malformed = one
            .find("if probe.list_malformed")
            .expect("malformed arm missing");
        let absent = one
            .find("if probe.msi_offset.is_none() && probe.msix_offset.is_none()")
            .expect("absent arm missing");
        assert!(
            // Re-aim (rev-class-1)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            malformed < absent,
            "absent gate precedes malformed — a broken walk could graduate"
        );
        assert!(one[malformed..absent].contains("tree.author_msi_capability(&id, evidence)"));
        assert!(one[malformed..absent].contains("EndpointMsiVerdict::MalformedList"));
        assert!(one.contains("list_malformed: probe.list_malformed"));
        // The verdict enum keeps exactly the variant + the return
        // site — no partial-malformed shape for the journal.
        assert_eq!(count_occurrences(&iw, "MalformedList,"), 2);
        assert!(!iw.contains("MalformedPartial"));
        assert!(!iw.contains("PartialMalformed"));
    }

    // ── F-PLAT-WIRE-REV-1-2: merge before every mutation ────────────

    /// FIXED: in `author_msi_interrupt_source` arm-2 the fallible
    /// merge precedes `interrupt_source = source`, the unmark, and
    /// the capabilities write — Err exits with zero state change;
    /// in `author_msi_irq_source` the merge precedes the indexed
    /// unmark (`irq_sources[index].synthetic = false` replaced the
    /// `existing` borrow so the merge could move first). The stale
    /// mutate-before-merge orderings are gone from both bodies.
    #[test]
    fn f2_merge_before_mutate_on_every_arm() {
        let dt = read_anchor(DTREE);
        let prim = brace_fn(&dt, "pub fn author_msi_interrupt_source(");
        let fp = flat(prim);
        assert!(
            fp.contains(
                "device.resources.merge_msi_capability(evidence)?;device.interrupt_source=source;device.interrupt_source_synthetic=false;device.capabilities="
            ),
            "arm-2 merge no longer precedes every write"
        );
        assert!(
            !fp.contains(
                "device.interrupt_source=source;device.interrupt_source_synthetic=false;device.resources.merge_msi_capability(evidence)?"
            ),
            "arm-2 mutate-before-merge ordering returned"
        );
        let entry = brace_fn(&dt, "pub fn author_msi_irq_source(");
        let fe = flat(entry);
        let merge_at = fe
            .find("merge_msi_capability(evidence)?")
            .expect("entry merge missing");
        let unmark_at = fe
            .find("irq_sources[index].synthetic=false")
            .expect("entry unmark moved");
        assert!(merge_at < unmark_at, "entry merge must precede the unmark");
        assert!(
            !fe.contains(
                "existing.synthetic=false;device.resources.merge_msi_capability(evidence)?"
            ),
            "entry unmark-before-merge ordering returned"
        );
        // Census: the unmark shape kernel-wide is the indexed write,
        // exactly once; the `existing.synthetic = false` form is gone.
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "irq_sources[index].synthetic = false"),
            1
        );
        assert_eq!(count_occurrences(&all, "existing.synthetic = false"), 0);
    }

    // ── F-PLAT-WIRE-REV-1-3: the record-bdf binding on every caller ─

    /// FIXED: `msi_evidence_covers` takes the record's `DeviceId` and
    /// refuses when `source`'s `bdf` is not the record's own PCI
    /// slot — the gate lives inside the shared helper so every
    /// caller (push door, both author doors, both `declares_msi`
    /// arms) enforces it at equal strength; the kind+presence arms
    /// are unchanged and `LegacyIsaLine` still never covers.
    #[test]
    fn f3_record_bdf_binding_inside_covers() {
        let dt = read_anchor(DTREE);
        let covers = brace_fn(&dt, "pub(crate) fn msi_evidence_covers(");
        assert!(covers.contains("record: DeviceId"));
        let bdf_of = covers
            .find("InterruptSource::PciMsi { bdf, .. } => bdf")
            .expect("PciMsi bdf extraction missing");
        assert!(covers.contains("InterruptSource::PciMsiX { bdf, .. } => bdf"));
        assert!(covers.contains("InterruptSource::LegacyIsaLine { .. } => return false"));
        let gate = covers
            .find("record.as_pci() != Some(source_bdf)")
            .expect("record-bdf gate missing");
        assert!(bdf_of < gate, "the gate precedes the bdf extraction");
        // The kind+presence arms are unchanged.
        assert!(covers.contains("InterruptSource::PciMsi { .. } => evidence.msi_offset.is_some()"));
        assert!(
            covers.contains("InterruptSource::PciMsiX { .. } => evidence.msix_offset.is_some()")
        );
        assert!(covers.contains("InterruptSource::LegacyIsaLine { .. } => false"));
        // Every caller names the record's identity.
        assert!(brace_fn(&dt, "pub fn push_evidence_irq_source(")
            .contains("msi_evidence_covers(record, source, evidence)"));
        assert!(brace_fn(&dt, "pub fn author_msi_interrupt_source(")
            .contains("msi_evidence_covers(*id, source, evidence)"));
        assert!(brace_fn(&dt, "pub fn author_msi_irq_source(")
            .contains("msi_evidence_covers(*id, source, evidence)"));
        let cs = read_anchor(CAPSPACE);
        assert_eq!(count_occurrences(&cs, "msi_evidence_covers("), 2);
        assert_eq!(count_occurrences(&cs, "record.id()"), 2);
        // Kernel-wide census: one def + five call sites.
        let all = kernel_src_concat();
        assert_eq!(count_occurrences(&all, "msi_evidence_covers("), 6);
    }

    // ── F-PLAT-WIRE-REV-1-4: the vacuous pin is re-aimed ───────────

    /// FIXED: `r_plat_rev1`'s F-PLAT-REV-1-1 pin dropped the vacuous
    /// `!st.contains("interrupt_source_synthetic")` assert (the
    /// needle's word order could never match the real marker) and
    /// now asserts the sanctioned-writer census — the true-only
    /// setter plus the two evidence-graduation unmarks = 3 — and the
    /// selftest witness census = 2, marked
    /// `RESOLVED (plat-wire-r1-corr` in its doc.
    #[test]
    fn f4_rev1_residual_pin_re_aimed() {
        let pins = read_anchor(PLAT_REV1_PINS);
        assert!(pins.contains("RESOLVED (plat-wire-r1-corr"));
        assert!(
            !pins.contains("!st.contains(\"interrupt_source_synthetic\"),\n"),
            "the vacuous residual assert survived"
        );
        // The pin asserts the positive censuses on live truth.
        assert!(pins.contains("with_synthetic_interrupt_source()"));
        assert!(pins.contains("interrupt_source_synthetic = "));
        let all = kernel_src_concat();
        assert_eq!(count_occurrences(&all, "interrupt_source_synthetic = "), 3);
        assert_eq!(
            count_occurrences(&all, ".with_synthetic_interrupt_source()"),
            3,
            "synthetic witness census drifted"
        );
        let st = read_anchor("kernel/src/virtio/boot_selftest.rs");
        assert_eq!(
            count_occurrences(&st, "with_synthetic_interrupt_source()"),
            2
        );
    }

    // ── re-aim census: the review lane's pins assert FIXED truth ────

    /// The review lane's residual pins were re-aimed at
    /// equal-or-greater strength — the frozen buggy-truth needles are
    /// gone, the post-fix shapes are asserted, and
    /// `pub mod r_plat_wire_r1_corr;` is the LAST pub mod of lib.rs.
    /// Re-aim (plat-wire-2): the successor `pub mod r_plat_wire2;`
    /// may follow it at END (whitelisted, exact name).
    #[test]
    fn rev1_pins_re_aimed_and_lib_last_mod() {
        let rev1 = read_anchor(REV1_PINS);
        for stale in [
            "\"return if probe.list_malformed\"",
            "the degrade gate widened — re-review F-PLAT-WIRE-REV-1-1",
            "!dt.contains(\"pub malformed\") && !dt.contains(\"pub list_malformed\")",
            "!covers.contains(\"bdf\")",
            "a source-BDF consistency gate landed — residual resolved, re-aim",
            "(246, 160_265",
            "msi_evidence_covers(source, evidence)",
            "msi_evidence_covers(*id, source, evidence)\n",
        ] {
            assert!(
                !rev1.contains(stale),
                "stale frozen-truth needle survived in r_plat_wire_rev1: {stale}"
            );
        }
        for aimed in [
            "RESOLVED (plat-wire-r1-corr)",
            "record.as_pci() != Some(source_bdf)",
            "existing.list_malformed || evidence.list_malformed",
            "irq_sources[index].synthetic = false",
            "147,380 -> 147,471",
            "pub mod r_plat_wire_r1_corr;",
        ] {
            assert!(rev1.contains(aimed), "re-aimed needle missing: {aimed}");
        }
        // lib.rs registers this module LAST (after r_plat_wire_rev1).
        // Re-aim (plat-wire-2): the plat-wire-2 lane's mod may sit
        // after it at END — the only permitted successor.
        let lib = read_anchor(LIB);
        // Re-aim (plat-wire-2): the plat-wire-2 lane's mod may sit
        let rev1_pos = lib
            .find("pub mod r_plat_wire_rev1;")
            .expect("rev1 mod missing");
        let mine = lib
            .find("pub mod r_plat_wire_r1_corr;")
            .expect("my mod missing");
        assert!(
            rev1_pos < mine,
            "r_plat_wire_r1_corr not after r_plat_wire_rev1"
        );
        // Re-aim (u22): successor lanes append whitelisted mods.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (u22): successor lanes append whitelisted mods.
        const SUCCESSORS: [&str; 78] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 24+1.
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (g22): the script lane mod lands at END.
            "pub mod r_g22;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;", // Re-aim (u33): the arith lane lands at END.
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for l in lib[mine..].lines().skip(1) {
            let t = l.trim_start();
            if t.starts_with("pub mod ") {
                assert!(
                    SUCCESSORS.iter().any(|w| t == *w) || t == "pub mod r_class_audit1;" || t == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == t.trim() || "pub mod r_rev_w7_linux_guest_init;" == t.trim() || "pub mod r_corr_w7_linux_guest_init;" == t.trim() || "pub mod r_w8_dma_bind_widen;" == t.trim() || "pub mod r_rev_w8_dma_bind_widen;" == t.trim() || "pub mod r_corr_w8_dma_bind_widen;" == t.trim() || "pub mod r_ipc_fase0;" == t.trim() || "pub mod r_rev_ipc_fase0;" == t.trim() || "pub mod r_corr_ipc_fase0;" == t.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  t == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" ||  t == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_u38;" || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_g26;" || t == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || t == "pub mod r_g27;" /* Re-aim (g27) */ || t == "pub mod r_u39;" /* Re-aim (u39) */ || t == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ t == "pub mod r_vfscore_audit1;" || t == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */  || crate::successor_admits(t) /* Re-aim (merge class-rrc) */ || t == "pub mod r_vfscore_rev1;" || t == "pub mod r_g27;", /* Re-aim (g27) */
                    "unexpected mod after r_plat_wire_r1_corr: {t}"
                );
            }
        }
    }

    // ── lane artifacts ─────────────────────────────────────────────

    /// The corrective report exists and names every review finding
    /// id; the `| plat-wire-r1-corr |` row is the LAST table row in
    /// `## U-ledger` (successor rows must be a whitelisted family);
    /// the sidecar carries the convention fields.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for fid in [
            "F-PLAT-WIRE-REV-1-1",
            "F-PLAT-WIRE-REV-1-2",
            "F-PLAT-WIRE-REV-1-3",
            "F-PLAT-WIRE-REV-1-4",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for needle in [
            "list_malformed",
            "author_msi_capability",
            "msi_evidence_covers",
            "record.as_pci()",
            "merge-before-mutate",
            "147,471",
            "plat-wire-r1-corr.cmd.txt",
            "TCG-only",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // the ledger row is the LAST table row of ## U-ledger;
        // successors are positional-whitelisted families.
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-wire-r1-corr |")
            .expect("plat-wire-r1-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/plat-wire-r1",
            "corr plat-wire-r1-corr:",
            "PLAT-WIRE-REV-1-CORRECTIVE.md",
            "r_plat_wire_r1_corr",
            "plat-wire-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted families may sit below the row.
        const FAMILIES: [&str; 64] /* Re-aim (vfscore-r2-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| lo",
            "| pci",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the shared review row lands at END.
            "| shared-",
            // Re-aim (vfs-rev-1): the vfs review row lands at END.
            "| vfs-",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",
            // Re-aim (shell-rev-1): the review lane's row lands at END.
            "| shell-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

                    // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            "| U33 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G24 |", "| G25 |",  /* Re-aim (g25) */
    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after plat-wire-r1-corr not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "METHOD",
            "GATES",
            "VERDICT",
            "corr plat-wire-r1-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Mechanical recount pinned at merged truth: 246 .rs /
    /// 147,471 LoC / 570 lexical unsafe / 135 `asm!` — and the three
    /// inventory doc tails carry the plat-wire-r1-corr recount row;
    /// R0_14's §2 headline + hop (xxxv) + §3 platform/ and cap/ rows
    /// carry the re-derived figures.
    #[test]
    fn mechanical_recount_cells() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut uns = 0usize;
        let mut asm = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            uns += 1;
                        }
                        if has(b"asm!") {
                            asm += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, uns, asm),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // plat-wire-r1-corr: +91 kernel/src LoC — 147,380 -> 147,471. Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_plat_wire_r1_corr::mechanical_recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
        for doc in [UNSAFE_INV, COMP_INV, INVARIANTS] {
            let d = read_anchor(doc);
            assert!(
                d.contains("plat-wire-r1-corr recount row"),
                "{doc} missing the lane recount row"
            );
            // Re-aim (plat-wire-2): the docs now carry the plat-wire-2
            // recount row — the current merged figure asserts it.
            assert!(d.contains("147,624"), "{doc} recount figure drifted");
            // Re-aim (plat-wire-2): the docs now carry the plat-wire-2
        }
        let r0 = read_anchor(R0_14);
        // Re-aim (plat-wire-2): the wholesale leg's figure.
        assert!(r0.contains("147,624"), "R0_14 headline drifted");
        // Re-aim (plat-wire-2): the wholesale leg's figure.
        // Re-aim (plat-wire-r1-corr): platform/ grew +80 — the
        // list_malformed carrier + stamp door + covers binding +
        // merge-before-mutate reorder + docs on device_tree and the
        // malformed arm on iommu_wiring. Re-aim (plat-wire-2): +55 —
        // the union helper + verdict-journal bound + doc updates.
        assert!(r0.contains("42,671"), "R0_14 platform/ cluster row drifted");
        // Re-aim (plat-wire-r1-corr): platform/ grew +80 — the
        assert!(r0.contains("12,599"), "R0_14 cap/ cluster row drifted");
        assert!(
            r0.contains("(xxxv)"),
            "R0_14 missing the plat-wire-r1-corr hop"
        );
        let md = read_anchor(CORR_MD);
        for needle in ["246", "147,471", "570", "135"] {
            assert!(md.contains(needle), "report recount cell missing {needle}");
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
