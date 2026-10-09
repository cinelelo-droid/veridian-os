//! r_audit_untyped_retype -- lane w25-audit-untyped-retype
//! (lane/w25-audit-untyped-retype): the record-only static audit of the
//! untyped retype + object-creation machinery -- the ownership
//! conversion boundary at the bottom of the capability tree -- pinned
//! at wave1/integration merge base
//! `7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf` (the lane's merge base --
//! the audited SHA is the pinned base itself; the window above it is
//! records-only).
//!
//!   * Scope: `cap/untyped.rs` + `cap/cdt.rs` (retype-side edges) +
//!     `cap/mod.rs` + `cap/cnode.rs` + `cap/capability.rs` +
//!     `syscall/helpers.rs` + `mm/pmm.rs` whole; `cap/space.rs` in 8
//!     windows (registry bounds, alloc + CDT helpers + insert funnel,
//!     validate + retype + abort + retype_alloc, dma/cap_owns_phys,
//!     free retype fn, is_address_in_usable_ram, free_untyped_object +
//!     free_frame_object, slot_matches..has_live_child_with_parent);
//!     `syscall/mod.rs` in 3 windows (SYS_RETYPE door, SYS_FRAME_MAP
//!     door, MAP_ANON zero control); `platform/device_tree.rs`
//!     `MmioWindow` -- 10 files, 5,909 lines.
//!   * Verdicts: 0C/1M/1m/5n -- F-UR-1 (M) unscrubbed carved phys
//!     reaches userspace (the unpatched sibling of the F-22-13
//!     MAP_ANON zero); F-UR-2 (m) the per-domain bound is untyped
//!     bytes while objects land in shared global registries (a 4 MiB
//!     untyped exhausts the 256-slot tables -> cross-domain object-
//!     creation DoS); F-UR-3 inverted refusal message; F-UR-4
//!     foreign-untyped overlap window; F-UR-5 `new()` order guess;
//!     F-UR-6 undeclared foreign untyped reaches kernel MMIO;
//!     F-UR-7 stale covered-devices comment.
//!   * Findings F-UR-1..7 in
//!     `docs/tracku/reviews/w25-untyped-retype.md`; audit doc
//!     `docs/audits/AUDIT-UNTYPED-RETYPE-W1.md`; self-audit
//!     re-verified 12 verdicts -- 0 withdrawals.
//!   * `| w25-untyped-retype |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/audit-untyped-retype.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-untyped-retype.md";
    const AUDIT: &str = "docs/audits/AUDIT-UNTYPED-RETYPE-W1.md";
    const CARD: &str = "docs/tracku/AUDIT_UNTYPED_RETYPE_W1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-untyped-retype.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BASE: &str = "7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "a0209ac7211902018493ec553ed300552821b172";

    /// The enumerated audit set: whole files audited end-to-end.
    const SCOPE_FULL: &[&str] = &[
        "kernel/src/cap/untyped.rs",
        "kernel/src/cap/cdt.rs",
        "kernel/src/cap/mod.rs",
        "kernel/src/cap/cnode.rs",
        "kernel/src/cap/capability.rs",
        "kernel/src/syscall/helpers.rs",
        "kernel/src/mm/pmm.rs",
    ];

    /// The enumerated audit set: (file, first_line, last_line) windows
    /// -- the retype machinery and its free-side peers inside files too
    /// large to claim whole-file coverage for.
    const SCOPE_WINDOWS: &[(&str, usize, usize)] = &[
        ("kernel/src/cap/space.rs", 95, 344),
        ("kernel/src/cap/space.rs", 2199, 2551),
        ("kernel/src/cap/space.rs", 2723, 3353),
        ("kernel/src/cap/space.rs", 5786, 5941),
        ("kernel/src/cap/space.rs", 14576, 14603),
        ("kernel/src/cap/space.rs", 14697, 14731),
        ("kernel/src/cap/space.rs", 15787, 15914),
        ("kernel/src/cap/space.rs", 16514, 16655),
        ("kernel/src/syscall/mod.rs", 1803, 1864),
        ("kernel/src/syscall/mod.rs", 1898, 2010),
        ("kernel/src/syscall/mod.rs", 6561, 6700),
        ("kernel/src/platform/device_tree.rs", 100, 160),
    ];

    fn scope_text() -> String {
        let root = repo_root();
        let mut text = String::new();
        for f in SCOPE_FULL {
            let bytes = std::fs::read(root.join(f)).expect("scope file");
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
        for (f, a, b) in SCOPE_WINDOWS {
            let src = std::fs::read_to_string(root.join(f)).expect("scope file");
            let lines: Vec<&str> = src.lines().collect();
            text.push_str(&lines[*a - 1..*b].join("\n"));
            text.push('\n');
        }
        text
    }

    fn scope_lines() -> usize {
        let root = repo_root();
        let mut n = 0usize;
        for f in SCOPE_FULL {
            n += std::fs::read_to_string(root.join(f))
                .expect("scope file")
                .lines()
                .count();
        }
        for (_, a, b) in SCOPE_WINDOWS {
            n += *b - *a + 1;
        }
        n
    }

    /// The three records exist at the recorded paths, name the pinned
    /// audited SHA, and carry the coverage + lexical tables.
    #[test]
    fn audit_docs_exist_and_pin_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "w25-untyped-retype",
            "7a7fc467e",
            "## Coverage table",
            "| set | files | lines |",
            "| **total** | **10** | **5,909** |",
        ] {
            assert!(r.contains(needle), "w25-untyped-retype.md missing {needle}");
        }
        let a = read_anchor(AUDIT);
        for needle in [
            "AUDIT-UNTYPED-RETYPE-W1",
            "7a7fc467e",
            "## Retype funnel (re-derived)",
            "## Scope / coverage table",
            "## Focus-area analysis",
            "## Findings summary",
        ] {
            assert!(
                a.contains(needle),
                "AUDIT-UNTYPED-RETYPE-W1.md missing {needle}"
            );
        }
        let c = read_anchor(CARD);
        for needle in [
            "AUDIT-UNTYPED-RETYPE-W1 -- lane card",
            "w25-audit-untyped-retype",
            "0C/1M/1m/5n",
        ] {
            assert!(
                c.contains(needle),
                "AUDIT_UNTYPED_RETYPE_W1.md missing {needle}"
            );
        }
    }

    /// Recount the lexical classes over the enumerated set (7 whole
    /// files + 12 windows) and assert the doc's claimed totals equal
    /// the live recount.
    #[test]
    fn lexical_recount_matches_doc() {
        let text = scope_text();
        assert_eq!(scope_lines(), 5_909, "scope line total drifted");
        for (needle, n) in [
            ("retype", 81usize),
            ("watermark", 47),
            ("write_bytes", 2),
            ("zeroed", 1),
            ("unsafe {", 21),
            (".expect(", 17),
            (".unwrap()", 10),
            ("panic!", 0),
            ("unreachable!", 1),
            ("checked_add", 19),
            ("saturating_", 4),
            (" as u64", 23),
            ("size_bits", 88),
            ("cdt_node", 27),
            ("ParentRef", 15),
            ("phys_base", 19),
            ("in_usable", 5),
            ("generation", 147),
            ("revoke", 41),
            ("CAP_SPACE", 19),
            ("PhysAddr", 45),
            ("provenance", 10),
            ("alloc_", 65),
            ("Err(", 131),
            ("Ok(", 69),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "| **lines** | **5909** |",
            "| `retype` | 81 |",
            "| `watermark` | 47 |",
            "| `write_bytes` | 2 |",
            "| `checked_add` | 19 |",
        ] {
            assert!(r.contains(needle), "w25-untyped-retype.md missing {needle}");
        }
    }

    /// Every finding row F-UR-1..7 is present with its severity, and
    /// the verdict line reads 0C/1M/1m/5n.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-UR-1 | M |",
            "| F-UR-2 | m |",
            "| F-UR-3 | n |",
            "| F-UR-4 | n |",
            "| F-UR-5 | n |",
            "| F-UR-6 | n |",
            "| F-UR-7 | n |",
            "**Verdict: 0C/1M/1m/5n**",
            "CONFIRMED",
        ] {
            assert!(r.contains(needle), "w25-untyped-retype.md missing {needle}");
        }
    }

    /// The self-audit section exists, samples 12 verdicts, and records
    /// zero withdrawals; the honest-negatives section is present.
    #[test]
    fn self_audit_section() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Self-audit (12 random verdicts re-verified)",
            "Withdrawals: 0 of 12",
            "## Honest negatives",
            "## Checked-and-clean surfaces",
        ] {
            assert!(r.contains(needle), "w25-untyped-retype.md missing {needle}");
        }
    }

    /// Defect-state pins: assert the audited (defective) shapes so a
    /// corrective leg's heal flips them and the integrator re-aims.
    #[test]
    fn defect_state_pins() {
        let root = repo_root();
        let untyped =
            std::fs::read_to_string(root.join("kernel/src/cap/untyped.rs")).expect("untyped.rs");
        let space =
            std::fs::read_to_string(root.join("kernel/src/cap/space.rs")).expect("space.rs");
        let syscall = std::fs::read_to_string(root.join("kernel/src/syscall/mod.rs"))
            .expect("syscall/mod.rs");
        let pmm = std::fs::read_to_string(root.join("kernel/src/mm/pmm.rs")).expect("pmm.rs");

        // F-UR-1: no scrub anywhere on the carve->map chain. The only
        // write_bytes on the PMM side is the 0xFF alloc-map bitmap
        // init (marks pages allocated -- not a data scrub).
        assert!(
            !untyped.contains("write_bytes"),
            "F-UR-1 healed: untyped.rs now scrubs the carved range"
        );
        assert_eq!(
            pmm.matches("write_bytes").count(),
            1,
            "F-UR-1: PMM write_bytes site count drifted (a data scrub would add a site)"
        );
        assert!(
            pmm.contains("alloc_map), 0xFF"),
            "F-UR-1: PMM's lone write_bytes is no longer the alloc-map init"
        );
        // The Frame arm mints a bare phys_base (pmm_order: None = the
        // untyped-parented, non-PMM-owned marker). Anchor on the mint
        // itself -- `CapType::Frame => {` also matches the earlier
        // validate_retype_request arm.
        let frame_arm = space
            .find("self.alloc_frame(FrameObject {")
            .expect("F-UR-1: frame arm drifted");
        let arm_window = &space[frame_arm..frame_arm + 900];
        assert!(
            arm_window.contains("phys_base,") && arm_window.contains("pmm_order: None,"),
            "F-UR-1: frame arm no longer mints a bare phys_base"
        );
        assert!(
            !arm_window.contains("write_bytes"),
            "F-UR-1 healed: the Frame mint now scrubs"
        );
        // The SYS_FRAME_MAP arm installs the frame's phys_base without
        // a scrub; the MAP_ANON control still carries the F-22-13 zero.
        let map_arm = syscall
            .find("SYS_FRAME_MAP => {")
            .expect("F-UR-1: SYS_FRAME_MAP arm drifted");
        let map_window = &syscall[map_arm..map_arm + 6_000];
        assert!(
            map_window.contains("frame_obj.phys_base()"),
            "F-UR-1: FRAME_MAP no longer maps frame_obj.phys_base()"
        );
        assert!(
            !map_window.contains("write_bytes"),
            "F-UR-1 healed: SYS_FRAME_MAP now zeroes before mapping"
        );
        assert!(
            syscall.contains("write_bytes(frame_ptr, 0, PAGE_SIZE"),
            "F-UR-1 control drifted: the MAP_ANON F-22-13 zero is missing"
        );

        // F-UR-2: the registries are the single global CAP_SPACE
        // tables -- no per-domain quota; the door's only bound is the
        // untyped byte budget.
        for needle in [
            "const MAX_REGISTRY_ENDPOINTS: usize = 256;",
            "const MAX_REGISTRY_NOTIFICATIONS: usize = 256;",
            "const MAX_REGISTRY_CNODES: usize = 256;",
            "pub(crate) const MAX_REGISTRY_TCBS: usize = 256;",
            "pub static CAP_SPACE: Mutex<CapabilitySpace>",
            "\"capability space table full\"",
        ] {
            assert!(
                space.contains(needle),
                "F-UR-2 healed: {needle} drifted (per-domain quota or new bound)"
            );
        }

        // F-UR-3: the non-IoMem refusal over non-RAM states the
        // permission backwards.
        assert!(
            space.contains("Non-RAM/Reserved memory can only be retyped to normal kernel objects"),
            "F-UR-3 healed: the inverted refusal message was corrected"
        );

        // F-UR-4/F-UR-6: the slot-20 foreign untyped (first non-Usable
        // region, 0xFEC00000 fallback) and slot-21 framebuffer untyped
        // coexist with no cross-overlap check in create_root_cspace.
        assert!(
            space.contains("let mut found_reserved = false;"),
            "F-UR-4: slot-20 region scan drifted"
        );
        assert!(
            space.contains("let base = 0xFEC00000u64;"),
            "F-UR-6: the LAPIC-base fallback untyped drifted"
        );
        assert!(
            space.contains("Created Framebuffer Untyped at slot 21"),
            "F-UR-4: slot-21 fb untyped drifted"
        );
        let mk = space
            .find("let mut found_reserved = false;")
            .expect("F-UR-4: foreign-untyped window drifted");
        let mk_window = &space[mk..mk + 6_500];
        assert!(
            mk_window.contains("Created Framebuffer Untyped at slot 21"),
            "F-UR-4: slot-20/21 window no longer adjacent"
        );
        assert!(
            !mk_window.contains("overlaps("),
            "F-UR-4 healed: an overlap check now guards the two foreign untypeds"
        );

        // F-UR-5: `new()` still derives the PMM order by
        // saturating_sub(12) -- a guess that poisons PmmOwned frees.
        assert!(
            untyped.contains("let order = size_bits.saturating_sub(12);"),
            "F-UR-5 healed: new() no longer guesses the order"
        );

        // F-UR-7: the covered-devices comment still claims the retype
        // IoMem window is always one 4 KiB page while the validator
        // admits {12,21,30}.
        assert!(
            space.contains("always exactly one 4 KiB page"),
            "F-UR-7 healed: the stale comment was corrected"
        );
        assert!(
            space.contains("IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits)"),
            "F-UR-7: the {{12,21,30}} validator gate drifted"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker +
    /// pin + lib.rs + sidecar + evidence + .gitignore).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            AUDIT,
            REPORT,
            CARD,
            TRACKER,
            "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs",
            LIB,
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/audit-untyped-retype/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-untyped-retype |"),
            "TRACK-U missing | w25-untyped-retype | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_untyped_retype\""),
            "lib.rs MODS missing r_audit_untyped_retype"
        );
        assert!(
            lib.contains("| w25-untyped-retype |"),
            "lib.rs ROWS missing | w25-untyped-retype |"
        );
        assert!(
            lib.contains("pub mod r_audit_untyped_retype;"),
            "lib.rs missing END decl pub mod r_audit_untyped_retype;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("audit-untyped-retype"),
            "sidecar missing lane marker"
        );
    }
}
