//! Phase 29.1 (p29/a-charter): the LDD charter — ARCH-DECISION-3 ported
//! from `devin/1789847903-roadmap-phases-28-42` and adapted to the merged
//! tree. Pins (plan 29.1 evidence row):
//!
//! * **No phantom doors** — every `SYS_*` name the charter cites resolves
//!   to a `pub const` in `shared/src/`; unallocated future mechanism
//!   doors are named by their amendment suffix (`GMEM_MAP_IOMEM`,
//!   `VCPU_KICK`), never with the `SYS_` prefix the ABI reserves.
//! * **Doc shape** — R-LDD-1..9 ruling headings, the DQ-LDD-1..4 open
//!   question rows, and the PROPOSED status header (the planning lane
//!   presents; the architect ratifies by editing the header — the lane
//!   must not self-ratify).
//! * **Cross-reference** — ARCH-DECISION-2's status header carries the
//!   single "refined by ARCH-DECISION-3" line; the body is untouched.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use std::collections::BTreeSet;

    const CHARTER: &str = "kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md";
    const AD2: &str = "kernel/docs/ARCH-DECISION-2.md";

    /// Extract every `SYS_*` token cited in `src`. `SYS_` followed by
    /// [A-Z0-9_] is collected; a bare `SYS_` (the `SYS_*` wildcard text)
    /// is not a citation.
    fn sys_tokens(src: &str) -> BTreeSet<String> {
        let b = src.as_bytes();
        let mut out = BTreeSet::new();
        let mut i = 0;
        while i + 4 <= b.len() {
            if &b[i..i + 4] == b"SYS_" {
                let start = i;
                i += 4;
                while i < b.len()
                    && (b[i].is_ascii_uppercase() || b[i].is_ascii_digit() || b[i] == b'_')
                {
                    i += 1;
                }
                let tok = &src[start..i];
                if tok != "SYS_" {
                    out.insert(tok.to_string());
                }
            } else {
                i += 1;
            }
        }
        out
    }

    /// Concatenated `shared/src/*.rs` — the door-name universe.*/
    fn shared_sources() -> String {
        let dir = crate::source_pins::repo_root().join("shared/src");
        let mut hay = String::new();
        for ent in std::fs::read_dir(&dir)
            .unwrap_or_else(|_| panic!("shared/src unreadable at {}", dir.display()))
        {
            let p = ent.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                hay.push_str(&std::fs::read_to_string(&p).unwrap());
            }
        }
        hay
    }

    // ── No phantom doors ────────────────────────────────────────────

    /// Every `SYS_*` name the charter cites must be a real allocated
    /// constant in `shared/` — the charter may describe future doors but
    /// may not cite a `SYS_*` name that does not exist.
    #[test]
    fn every_cited_sys_name_exists_in_shared() {
        let doc = read_anchor(CHARTER);
        let shared = shared_sources();
        let cited = sys_tokens(&doc);
        assert!(
            !cited.is_empty(),
            "charter must cite the real mechanism doors it builds on"
        );
        for tok in &cited {
            assert!(
                shared.contains(&format!("const {tok}")),
                "charter cites {tok}, but no `pub const {tok}` exists in shared/src — phantom door"
            );
        }
    }

    /// The door-name universe the pin ran against really is the ABI
    /// surface (guard against an empty/misresolved shared scan).
    #[test]
    fn shared_scan_finds_the_allocated_doors() {
        let shared = shared_sources();
        for name in ["SYS_DEVICE_CLAIM", "SYS_GMEM_MAP", "SYS_DMA_MAP", "SYS_VCPU_RUN"] {
            assert!(
                shared.contains(&format!("const {name}")),
                "shared/src scan missing {name} — resolution broken"
            );
        }
    }

    /// Future mechanism doors are cited by amendment suffix with their
    /// phase tags — never as `SYS_*` constants that do not yet exist.
    #[test]
    fn future_doors_cited_by_suffix_never_as_sys_const() {
        let doc = read_anchor(CHARTER);
        assert!(
            !doc.contains("SYS_GMEM_MAP_IOMEM") && !doc.contains("SYS_VCPU_KICK"),
            "unallocated doors must not wear the SYS_ prefix in the charter"
        );
        for needle in ["GMEM_MAP_IOMEM", "VCPU_KICK"] {
            assert!(doc.contains(needle), "charter §3 missing door {needle}");
        }
        for needle in ["Phase 32", "Phase 36", "Phase 38", "amendment"] {
            assert!(doc.contains(needle), "charter §3 gains missing {needle}");
        }
    }

    // ── Doc shape ───────────────────────────────────────────────────

    /// R-LDD-1..9 and DQ-LDD-1..4 stand for architect signature — every
    /// heading and question row present.
    #[test]
    fn ruling_and_dq_lists_complete() {
        let doc = read_anchor(CHARTER);
        for n in 1..=9 {
            assert!(
                doc.contains(&format!("R-LDD-{n}")),
                "charter missing R-LDD-{n}"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("DQ-LDD-{n}")),
                "charter missing DQ-LDD-{n}"
            );
        }
    }

    /// The status header records architect ratification (flipped from the
    /// lane's PROPOSED by the architect's own commit) plus the DQ
    /// dispositions.
    #[test]
    fn status_header_is_ratified_with_dq_dispositions() {
        let doc = read_anchor(CHARTER);
        let header_end = doc.find("## 1.").expect("charter §1 exists");
        let header = &doc[..header_end];
        assert!(
            header.contains("Status: RATIFIED"),
            "charter status header must be RATIFIED post-merge"
        );
        assert!(
            header.contains("DQ dispositions (architect)"),
            "header must record the DQ-LDD dispositions"
        );
        assert!(
            header.contains("Refines ARCH-DECISION-2"),
            "header must name the refinement target"
        );
    }

    /// Merged-tree adaptations the plan names: the fixture
    /// reclassification is the real `DRIVER_DOMAINS` membership, BLK-CONF
    /// points at step 29.2, R-LDD-2 cites the shipped 27.3/28.1 band,
    /// R-LDD-9 carries the §10 evidence classes.
    #[test]
    fn merged_tree_adaptations_present() {
        let doc = read_anchor(CHARTER);
        for needle in [
            "virtio_blk_driver.elf",
            "e1000_claim_stub.elf",
            "vfs_server.elf",
            "claims-free",
            "29.2",
            "27.3",
            "28.1",
            "DOMAIN_SERVICE_",
            "host-provable",
            "TCG-provable",
            "hardware-gated",
        ] {
            assert!(doc.contains(needle), "charter missing {needle}");
        }
        assert!(
            !doc.contains("BLK-CONF v1 in Phase 28"),
            "BLK-CONF must point at step 29.2, not a prior phase"
        );
    }

    // ── Cross-reference ─────────────────────────────────────────────

    /// ARCH-DECISION-2's status header gained exactly one "refined by
    /// ARCH-DECISION-3" line; the body below the header carries no new
    /// ARCH-DECISION-3 text.
    #[test]
    fn arch_decision_2_header_refined_by_line() {
        let ad2 = read_anchor(AD2);
        let header_end = ad2.find("## 1.").expect("AD2 §1 exists");
        let header = &ad2[..header_end];
        assert!(
            header.contains("Refined by ARCH-DECISION-3"),
            "AD2 status header missing the refined-by line"
        );
        assert_eq!(
            ad2.matches("ARCH-DECISION-3").count(),
            2, // the refined-by line names the doc twice (id + filename)
            "AD2 carries the single cross-reference line only"
        );
        assert!(
            !ad2[header_end..].contains("ARCH-DECISION-3"),
            "AD2 body must stay untouched"
        );
    }
}
