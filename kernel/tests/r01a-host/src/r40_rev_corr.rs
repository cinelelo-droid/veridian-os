//! Phase 40-rev-corr (p40/rev-corr): the corrective lane's structural
//! pins — the m-40rev-1 watch-set extension landed (§7 wire `.rs`
//! sources' `pub const` surface extracted, non-`pub` struct fields
//! watched, the `//`-comment const swallow fixed), the m-40rev-2
//! `abi_gates` CI wiring landed, n-40rev-2's citation is refreshed,
//! and the amendment record (§13 row + ADR-0012) makes the manifest
//! regen legal under the guard's own convention. One pin re-performs
//! the review's mutation leg mechanically: a §7 const drifted in a
//! scratch tree must now surface in the derived manifest — the gate
//! FAIL leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use std::process::Command;

    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const EXTRACTOR: &str = "tools/freeze_manifest.py";
    const WORKFLOW: &str = ".github/workflows/abi-freeze.yml";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const PLAN: &str = "PLAN-PHASE40.md";
    const ADR: &str = "docs/ring0/decisions/ADR-0012-ABI-FREEZE-WATCH-EXTENSION.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r40-rev-corr.cmd.txt";

    /// Every §7 wire source is a manifest watch section — the reviewed
    /// file list, each carrying its extracted `pub const` surface.
    #[test]
    fn wire_const_sections_cover_the_s7_sources() {
        let manifest = read_anchor(MANIFEST);
        for src in [
            "d3_contract", "d3_session", "spawn_contract", "assist_contract",
            "console_contract", "vbridge_contract", "ddenv", "inventory",
            "slot_layout", "g3_contract", "component_abi", "boot_info",
        ] {
            assert!(
                manifest.contains(&format!("[consts shared/src/{src}.rs]")),
                "manifest missing the {src} watch section"
            );
        }
    }

    /// Spot members of the new watch set — one §7-quoted value per
    /// frozen wire verdict, asserted against the committed manifest.
    #[test]
    fn wire_const_members_pinned_verbatim() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "D3_OP_LOAD_RANGE: u64 = 0x31",          // the review's repro const
            "D3_VFS_MAX_SESSIONS: usize = 4",
            "SPAWN_OP_KILL: u64 = 0x79",
            "SPAWN_OP_BUDGET: u64 = 0x7A",
            "ASSIST_VERSION: u16 = 2",
            "VB_VERSION: u16 = 1",
            "DDENV_VERSION: u32 = 3", // Re-aim (spawn-runv): manifest rebakes at v3
            "INVENTORY_VERSION: u32 = 2",
            "G3_DMA_VADDR_BASE: u64 = 0x4002_0000",
            "COMPONENT_ABI_V1: ComponentAbiVersion = ComponentAbiVersion::new(1, 0)",
            "MAX_MEMORY_MAP_ENTRIES: usize = 256",
            "MAGIC: u64 = 0x5645_5249_4449_414E",    // "VERIDIAN"
            // the swallow fix — previously dropped from the core twins
            "SYS_THREAD_ID: u64 = 5",
            "IPC_MAX_DATA_WORDS: usize = 8",
            "TCB_SIZE_BITS: u8 = 11",
        ] {
            assert!(manifest.contains(needle), "manifest missing `{needle}`");
        }
    }

    /// The extractor carries the watch extension: the §7 source list,
    /// the non-`pub` `FIELD_RE`, and the comment-safe terminator.
    #[test]
    fn extractor_names_wire_sources_and_watches_nonpub_fields() {
        let extractor = read_anchor(EXTRACTOR);
        for needle in [
            "WIRE_SOURCES",
            "shared/src/d3_contract.rs",
            "shared/src/boot_info.rs",
            "shared/src/assist_contract.rs",
            "(pub(?:\\([^)]*\\))?\\s+)?",
            "decl_end",
        ] {
            assert!(
                extractor.contains(needle),
                "freeze_manifest.py missing `{needle}`"
            );
        }
    }

    /// The review's repro leg, re-run mechanically: a scratch tree with
    /// `D3_OP_LOAD_RANGE` 0x31→0x3F derives a manifest that drifts from
    /// the committed one — the gate's FAIL leg on a §7 wire const.
    #[test]
    fn s7_const_mutation_surfaces_in_derived_manifest() {
        let root = anchor_path("");
        let scratch = std::env::temp_dir().join("r40_rev_corr_scratch");
        if scratch.exists() {
            std::fs::remove_dir_all(&scratch).expect("scratch cleanup");
        }
        let inputs = [
            "shared/src/syscall_abi.rs",
            "shared/src/d3_contract.rs",
            "shared/src/d3_session.rs",
            "shared/src/spawn_contract.rs",
            "shared/src/assist_contract.rs",
            "shared/src/console_contract.rs",
            "shared/src/vbridge_contract.rs",
            "shared/src/ddenv.rs",
            "shared/src/inventory.rs",
            "shared/src/slot_layout.rs",
            "shared/src/g3_contract.rs",
            "shared/src/component_abi.rs",
            "shared/src/boot_info.rs",
            "kernel/src/syscall/abi.rs",
            "kernel/src/syscall/mod.rs",
            "docs/ring0/ABI-FREEZE-1.0.md",
        ];
        for rel in inputs {
            let dst = scratch.join(rel);
            std::fs::create_dir_all(dst.parent().unwrap()).expect("scratch mkdir");
            std::fs::copy(root.join(rel), &dst).expect("scratch copy");
        }
        std::fs::create_dir_all(scratch.join("docs/ring0/decisions"))
            .expect("scratch decisions dir");
        for entry in std::fs::read_dir(root.join("docs/ring0/decisions")).expect("decisions dir") {
            let p = entry.unwrap().path();
            if p.is_file() {
                std::fs::copy(&p, scratch.join("docs/ring0/decisions").join(p.file_name().unwrap()))
                    .expect("scratch decisions copy");
            }
        }
        // the review's exact mutation: D3_OP_LOAD_RANGE 0x31 → 0x3F
        let d3 = scratch.join("shared/src/d3_contract.rs");
        let text = std::fs::read_to_string(&d3).unwrap();
        let mutated = text.replace(
            "pub const D3_OP_LOAD_RANGE: u64 = 0x31;",
            "pub const D3_OP_LOAD_RANGE: u64 = 0x3F;",
        );
        assert!(mutated != text, "scratch mutation needle must land");
        std::fs::write(&d3, mutated).unwrap();

        let _generator_turn = crate::source_pins::generator_turn();
        let out = Command::new("python3")
            .arg(root.join(EXTRACTOR))
            .arg("--repo-root")
            .arg(&scratch)
            .output()
            .expect("[R01A-HARNESS-ENV] python3/freeze_manifest.py not runnable");
        assert!(out.status.success(), "extractor failed on scratch tree");
        let derived = String::from_utf8(out.stdout).unwrap();
        std::fs::remove_dir_all(&scratch).expect("scratch cleanup");

        let committed = read_anchor(MANIFEST);
        assert!(
            derived.contains("D3_OP_LOAD_RANGE: u64 = 0x3F"),
            "mutated wire const absent from the derived surface"
        );
        assert_ne!(
            derived, committed,
            "a §7 const drift must differ the manifest — the gate FAILs it"
        );
    }

    /// The m-40rev-2 wiring: the workflow runs the `abi_gates` module
    /// slice under the pinned toolchain from a neutral cwd.
    #[test]
    fn workflow_ci_wires_the_abi_gates_module() {
        let workflow = read_anchor(WORKFLOW);
        for needle in [
            "abi-gates-pins",
            "tools/check-abi-freeze.sh",
            "rust-toolchain",
            "abi_gates::",
            "RUST_MIN_STACK",
        ] {
            assert!(workflow.contains(needle), "workflow missing `{needle}`");
        }
    }

    /// n-40rev-2 (re-aim a-virt-corr): the `entry.window` needle is
    /// cited at :362 in both the freeze doc and the carries table —
    /// the F-VIRT-1-2 `validate_caps_against_grant` block above it
    /// shifted the line; substance verified there
    /// (`entry.window.get_or_insert(window)`, first window wins).
    #[test]
    fn citation_refreshed_to_handoff_327() {
        let handoff = read_anchor("kernel/src/virtio/handoff.rs");
        assert!(
            handoff.lines().nth(378).unwrap().contains("get_or_insert"),
            "the entry.window needle no longer sits at handoff.rs:362"
        );
        for rel in [FREEZE_DOC, PLAN] {
            let text = read_anchor(rel);
            assert!(
                text.contains("handoff.rs:362"),
                "{rel} must cite handoff.rs:362"
            );
        }
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            !doc.contains("handoff.rs:327"),
            "freeze doc still cites the drifted line 327"
        );
    }

    /// The amendment record: §13 carries the m-40rev discharge row and
    /// ADR-0012 exists in the watch markers — the regen is legal.
    #[test]
    fn amendment_record_carries_the_corrective() {
        let doc = read_anchor(FREEZE_DOC);
        let adr = read_anchor(ADR);
        for needle in [
            "m-40rev-1/m-40rev-2 discharge",
            "ADR-0012",
            "watch-set extension",
        ] {
            assert!(doc.contains(needle), "freeze doc missing `{needle}`");
        }
        assert!(adr.contains("m-40rev-1") && adr.contains("m-40rev-2"));
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("ADR-0012-ABI-FREEZE-WATCH-EXTENSION.md"),
            "manifest decisions section must list ADR-0012"
        );
    }

    /// The lane's own record: the `40-rev-corr` row stands and only
    /// Phase-40 closing/disposition rows may follow it before
    /// `## Sign-off` (wfix-1's amendment-or-fix row is such a row —
    /// never another phase's); the sidecar exists.
    #[test]
    fn ledger_row_is_last_and_sidecar_present() {
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let after = ledger
            .split("| 40-rev-corr |")
            .nth(1)
            .expect("ledger missing the 40-rev-corr row");
        for row_id in after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                row_id.starts_with("40-") || row_id.starts_with("40."),
                "unexpected ledger row after 40-rev-corr: {row_id}"
            );
        }
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 40-rev-corr |") )
            .expect("ledger missing the 40-rev-corr row");
        for needle in [
            "m-40rev-1",
            "m-40rev-2",
            "n-40rev-1",
            "n-40rev-2",
            "done",
            "phase40 rev-corr:",
            "r40-rev-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "40-rev-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH: p40/rev-corr"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
