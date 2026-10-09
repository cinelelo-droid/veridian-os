//! KERNEL-FIX LANE -- `w25-fix-untyped-retype` (branched off
//! `origin/wave1-integration` tip
//! `2addd45455039fe09ec8a470c49e5d4bd76f80e7`): heals the seven
//! findings of the `w25-audit-untyped-retype` record lane (PR
//! #745, docs `docs/tracku/reviews/w25-untyped-retype.md` +
//! `docs/audits/AUDIT-UNTYPED-RETYPE-W1.md`, ledger rows
//! F-UR-1..7 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-UR-1 (M, CONFIRMED) -- carved phys reached userspace
//!     unscrubbed: `UntypedMemory::retype` was pure accounting,
//!     the Frame arm minted a bare `phys_base`, and
//!     `SYS_FRAME_MAP` installed it raw while the PMM never
//!     scrubs. The heal is **scrub-at-carve** (seL4 retype-clear):
//!     inside `retype_into_slot`, after the watermark advances
//!     and before the registry alloc, the carved Frame range is
//!     zeroed once through the direct map -- covering
//!     SYS_FRAME_MAP and the DMA/gmem legs at a single point.
//!     Frame is the only phys-bearing RAM type: IoMem carves
//!     device ranges that must never be written and the
//!     registry-only types expose no phys to the cap holder.
//!     Bare-metal only (`#[cfg(target_os = "none")]`): the host
//!     build has no direct map (the scrub would write a wild
//!     address).
//!   * F-UR-2 (m, CONFIRMED) -- **quota implemented** (the honest
//!     read, not the contract ruling): each untyped may mint at
//!     most `MAX_REGISTRY_*/4` live children per registry table,
//!     counted by exact `ParentRef` before the watermark moves;
//!     a lone untyped can no longer fill a 256-entry global
//!     table. Phys-bearing types keep the byte bound -- their
//!     carve consumes the range the object names.
//!   * F-UR-3 (n) -- the non-RAM refusal now reads "retyped to
//!     IoMem" (the arm it actually guards).
//!   * F-UR-4 (n) -- the slot-20 scan now skips any page that
//!     overlaps the framebuffer range, a bootloader-reserved
//!     range, a kernel-owned MMIO window, or that overruns its
//!     own descriptor.
//!   * F-UR-5 (n) -- the guessing `new()` constructor is gone;
//!     `new_owned` states the PMM order explicitly at all four
//!     call sites.
//!   * F-UR-6 (n) -- the `0xFEC00000` fallback is deleted: an
//!     ineligible slot-20 is left absent (fails closed) instead
//!     of minting a retypeable cap over the IOAPIC/LAPIC page.
//!   * F-UR-7 (n) -- the `MAX_RETYPE_COVERED_DEVICES` comment now
//!     matches the {12,21,30} validator.
//!
//! The audit pin's `defect_state_pins` flips red on F-UR-3/4/5/6/7
//! (honest message literal gone, `overlaps(` present in the
//! slot-20 window, the `0xFEC00000` fallback literal gone,
//! `saturating_sub(12)` gone, the stale comment gone) -- its
//! F-UR-1 anchors (untyped.rs/pmm.rs write_bytes censuses, the
//! Frame-mint and SYS_FRAME_MAP windows) stay green BY DESIGN:
//! the scrub lives in `retype_into_slot`, not at the mint or
//! the map. F-UR-2's presence needles stay green (the registries
//! are intact; the quota is new code). `lexical_recount_matches_
//! doc` goes red by construction (pre-fix census). The audit
//! module itself is untouched -- zero records-side re-aims.
//!
//! Evidence: `kernel/logs/fix-w25-untyped-retype/` (own-pins log
//! + audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_UNTYPED_RETYPE.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-untyped-retype.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "7704f946c4513df3f3189059a8cf13dac5b14138";
    const BASE: &str = "2addd45455039fe09ec8a470c49e5d4bd76f80e7";
    const LANE: &str = "w25-fix-untyped-retype";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const UNTYPED_RS: &str = "kernel/src/cap/untyped.rs";
    const CAP_MOD_RS: &str = "kernel/src/cap/mod.rs";
    /// Compile-forced caller migration: r20_f20_2's fixtures
    /// built untypeds through the removed `new()` guesser.
    const F20_TEST_RS: &str = "kernel/tests/r01a-host/src/r20_f20_2.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_UNTYPED_RETYPE.md";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- `kernel/src/cap/*` per the dispatch grant.
    const PROD: &[&str] = &[CAP_MOD_RS, SPACE_RS, UNTYPED_RS];

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The raw text of the window: the line carrying `open` up
    /// to (not including) the line carrying `next`.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-UR-1: the carved Frame range is zeroed once, inside
    //     retype_into_slot, before the registry alloc.

    /// The bare-metal scrub sits between the watermark advance
    /// (`untyped.retype`) and the first-cap mint
    /// (`created_rights`); Frame is gated explicitly and IoMem /
    /// registry types are untouched. `untyped.rs` stays pure
    /// accounting (the self-test at cap/mod.rs exercises
    /// `retype()` on fabricated phys -- a scrub there would zero
    /// real RAM on host). The F-22-13 MAP_ANON zero is intact.
    #[test]
    fn fix_ur1_frame_carve_scrubbed_at_retype() {
        let s = read_anchor(SPACE_RS);
        for needle in [
            "#[cfg(target_os = \"none\")]",
            "if object_type == CapType::Frame {",
            /* Re-aim (corr-w25-untyped-rev): the F-UR-REV-4 heal
            chunks the scrub memset -- the bound burst literal. */
            "core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)",
            "crate::mm::address::DIRECT_MAP_OFFSET",
            "checked_add(crate::mm::address::DIRECT_MAP_OFFSET)",
        ] {
            assert!(s.contains(needle), "F-UR-1 heal needle missing: {needle}");
        }
        // Ordering: carve (watermark advance) -> scrub -> mint.
        let carve = s
            .find("untyped.retype(object_type, object_size_bits, count)")
            .expect("retype call");
        let scrub = s
            /* Re-aim (corr-w25-untyped-rev): same scrub, chunked
            into FRAME_SCRUB_CHUNK_BYTES bursts. */
            .find("core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)")
            .expect("scrub");
        let mint = s
            .find("let created_rights = created_cap_rights(object_type, source_rights);")
            .expect("created_rights");
        assert!(
            carve < scrub && scrub < mint,
            "F-UR-1: the scrub must sit between the carve and the mint"
        );
        // The carve->map chain outside the scrub keeps its
        // audited shape: untyped.rs holds no write_bytes, the PMM
        // keeps its lone alloc-map init, the Frame mint arm keeps
        // the bare phys_base (the scrub already ran by then), and
        // SYS_FRAME_MAP stays scrub-free (the F-22-13 MAP_ANON
        // control is the sibling's own zero).
        let untyped = read_anchor(UNTYPED_RS);
        assert!(
            !untyped.contains("write_bytes"),
            "F-UR-1: retype() must stay pure accounting -- scrub lives in retype_into_slot"
        );
        let pmm = read_anchor(PMM_RS);
        assert_eq!(
            pmm.matches("write_bytes").count(),
            1,
            "F-UR-1: the PMM gained a scrub site it was not granted"
        );
        let frame_arm = s
            .find("self.alloc_frame(FrameObject {")
            .expect("frame mint arm");
        let arm_window = &s[frame_arm..frame_arm + 900];
        assert!(
            arm_window.contains("phys_base,") && !arm_window.contains("write_bytes"),
            "F-UR-1: the Frame mint arm drifted"
        );
        let syscall = read_anchor(SYSCALL_RS);
        let map_arm = syscall
            .find("SYS_FRAME_MAP => {")
            .expect("SYS_FRAME_MAP arm");
        let map_window = &syscall[map_arm..map_arm + 6_000];
        assert!(
            map_window.contains("frame_obj.phys_base()") && !map_window.contains("write_bytes"),
            "F-UR-1: the SYS_FRAME_MAP arm drifted"
        );
        assert!(
            syscall.contains("write_bytes(frame_ptr, 0, PAGE_SIZE"),
            "F-UR-1: the F-22-13 MAP_ANON zero (the control) is missing"
        );
    }

    // === F-UR-2: per-untyped registry quota -- the seL4 contract
    //     ("the untyped IS the quota") made real on the scarce
    //     resource the carve actually consumes.

    /// Each untyped mints at most a quarter of each 256-entry
    /// registry table, counted by generation-exact `ParentRef`
    /// before the watermark moves; the request's own `count`
    /// rides the bound. Frame/IoMem keep the byte bound.
    #[test]
    fn fix_ur2_registry_quota_enforced() {
        let s = read_anchor(SPACE_RS);
        for needle in [
            "let live_children = match object_type {",
            "CapType::Endpoint => MAX_REGISTRY_ENDPOINTS / 4,",
            "CapType::Notification => MAX_REGISTRY_NOTIFICATIONS / 4,",
            "CapType::CNode => MAX_REGISTRY_CNODES / 4,",
            "CapType::Tcb => MAX_REGISTRY_TCBS / 4,",
            "slot.has_parent(parent_ref)",
            "live_children.saturating_add(count as usize) > registry_quota",
            "untyped registry-object quota exhausted",
        ] {
            assert!(s.contains(needle), "F-UR-2 heal needle missing: {needle}");
        }
        // The quota is consulted before the carve (the watermark
        // must not move on a refused retype).
        let quota = s
            .find("live_children.saturating_add(count as usize) > registry_quota")
            .expect("quota check");
        let watermark = s
            .find("pre_watermark = untyped.watermark;")
            .expect("watermark capture");
        assert!(
            quota < watermark,
            "F-UR-2: the quota must refuse before the watermark moves"
        );
        // The shared registries and their table-full refusal are
        // intact -- the quota is a bound ON TOP of the tables,
        // not a replacement.
        for kept in [
            "const MAX_REGISTRY_ENDPOINTS: usize = 256;",
            "const MAX_REGISTRY_NOTIFICATIONS: usize = 256;",
            "const MAX_REGISTRY_CNODES: usize = 256;",
            "pub(crate) const MAX_REGISTRY_TCBS: usize = 256;",
            "\"capability space table full\"",
        ] {
            assert!(s.contains(kept), "F-UR-2: registry surface drifted: {kept}");
        }
    }

    // === F-UR-3: the non-RAM refusal names the arm it guards.

    #[test]
    fn fix_ur3_refusal_message_honest() {
        let s = read_anchor(SPACE_RS);
        assert!(
            s.contains("\"Non-RAM/Reserved memory can only be retyped to IoMem\""),
            "F-UR-3: honest refusal text missing"
        );
        assert!(
            !s.contains("retyped to normal kernel objects"),
            "F-UR-3: the inverted message survived"
        );
    }

    // === F-UR-4 + F-UR-6: the slot-20 foreign untyped is
    //     overlap-checked, and the kernel-MMIO fallback is gone.

    /// The scan now computes the framebuffer range first, then
    /// refuses any candidate page overlapping kernel-owned MMIO
    /// (KERNEL_OWNED_MMIO via `MmioWindow::overlaps`), a
    /// bootloader-reserved range, or the framebuffer -- and any
    /// candidate that overruns its own descriptor.
    #[test]
    fn fix_ur4_slot20_overlap_guarded() {
        let s = read_anchor(SPACE_RS);
        for needle in [
            "const KERNEL_OWNED_MMIO: &[(u64, u64)]",
            "(0xFEC0_0000, 0x1000), // IOAPIC -- mm/mod.rs identity map",
            "(0xFEE0_0000, 0x1000), // LAPIC -- mm/tlb.rs LAPIC_BASE",
            "let fb_range = boot_info",
            "fb.address.checked_add(fb.size)",
            "MmioWindow::new(base, 1u64 << size_bits)",
            "kwin.overlaps(candidate)",
            ".reserved_ranges",
            "region.size < (1u64 << size_bits)",
        ] {
            assert!(s.contains(needle), "F-UR-4 heal needle missing: {needle}");
        }
        // The fb range precedes the scan (the guard set is
        // complete before the first candidate is judged).
        let fb = s.find("let fb_range = boot_info").expect("fb_range");
        let scan = s
            .find("for region in regions {")
            .expect("slot-20 region scan");
        assert!(
            fb < scan,
            "F-UR-4: the framebuffer range must precede the slot-20 scan"
        );
        // The exact window the audit pins (6500 chars past
        // `let mut found_reserved = false;`) now carries the
        // overlap check.
        let mk = s
            .find("let mut found_reserved = false;")
            .expect("slot-20 anchor");
        let mk_window = &s[mk..mk + 6_500];
        assert!(
            mk_window.contains("overlaps("),
            "F-UR-4: the audited slot-20 window still lacks an overlap check"
        );
    }

    /// The `0xFEC00000` fallback mint is deleted; an ineligible
    /// slot-20 is left absent with an honest log line (mint
    /// copies tolerate the empty slot -- init's `let _ =`
    /// BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT mint is a documented
    /// no-op on absence).
    #[test]
    fn fix_ur6_no_kernel_mmio_fallback() {
        let s = read_anchor(SPACE_RS);
        assert!(
            !s.contains("let base = 0xFEC00000u64;"),
            "F-UR-6: the IOAPIC-page fallback untyped survived"
        );
        assert!(
            s.contains("No eligible Reserved/MMIO region for slot 20"),
            "F-UR-6: the absent-slot honest log is missing"
        );
        assert!(
            !s.contains("Created fallback MMIO/Reserved Untyped"),
            "F-UR-6: the fallback mint log survived"
        );
    }

    // === F-UR-5 + F-UR-7: the record nits healed.

    /// `new()` is gone -- the PMM order is stated explicitly at
    /// every construction site (two self-test callers, two
    /// foreign constructors in space.rs, the four r20_f20_2
    /// fixtures).
    #[test]
    fn fix_ur5_order_is_explicit() {
        let u = read_anchor(UNTYPED_RS);
        assert!(
            !u.contains("saturating_sub(12)"),
            "F-UR-5: the order guess survived"
        );
        assert!(
            !u.contains("pub fn new("),
            "F-UR-5: the guessing constructor survived"
        );
        let t = read_anchor(F20_TEST_RS);
        assert!(
            !t.contains("UntypedMemory::new("),
            "F-UR-5: an r20_f20_2 fixture still guesses the order"
        );
        let c = read_anchor(CAP_MOD_RS);
        assert!(
            !c.contains("UntypedMemory::new("),
            "F-UR-5: the cap self-test still guesses the order"
        );
    }

    /// The `MAX_RETYPE_COVERED_DEVICES` comment now matches the
    /// {12,21,30} validator; the validator itself is intact.
    #[test]
    fn fix_ur7_covered_devices_comment_corrected() {
        let s = read_anchor(SPACE_RS);
        assert!(
            !s.contains("always exactly one 4 KiB page"),
            "F-UR-7: the stale comment survived"
        );
        assert!(
            s.contains("`size_bits` in {12,21,30}"),
            "F-UR-7: the corrected comment is missing the validator set"
        );
        assert!(
            s.contains("IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits)"),
            "F-UR-7: the {{12,21,30}} validator gate drifted"
        );
    }

    /// The audit pin module is untouched -- its defect asserts
    /// still pin the pre-heal literals, and the heals flip each
    /// reachable one red at run time (the integrator re-aims at
    /// merge). This pin re-verifies each flip is REAL on the
    /// live text, and discloses the anchors that stay green by
    /// design (F-UR-1's mint/map/pmm/untyped anchors -- the
    /// scrub lives one level up -- and F-UR-2's presence pins).
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "!untyped.contains(\"write_bytes\")",
            "pmm.matches(\"write_bytes\").count()",
            "self.alloc_frame(FrameObject {",
            "SYS_FRAME_MAP => {",
            "\\\"capability space table full\\\"",
            "Non-RAM/Reserved memory can only be retyped to normal kernel objects",
            "let mut found_reserved = false;",
            "let base = 0xFEC00000u64;",
            "!mk_window.contains(\"overlaps(\")",
            "let order = size_bits.saturating_sub(12);",
            "always exactly one 4 KiB page",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // The flips that LAND on the live text.
        let s = read_anchor(SPACE_RS);
        let u = read_anchor(UNTYPED_RS);
        assert!(
            !s.contains("retyped to normal kernel objects"),
            "F-UR-3 flip did not land"
        );
        let mk = s
            .find("let mut found_reserved = false;")
            .expect("slot-20 anchor");
        let mk_window = &s[mk..mk + 6_500];
        assert!(mk_window.contains("overlaps("), "F-UR-4 flip did not land");
        assert!(
            !s.contains("let base = 0xFEC00000u64;"),
            "F-UR-6 flip did not land"
        );
        assert!(
            !u.contains("saturating_sub(12)"),
            "F-UR-5 flip did not land"
        );
        assert!(
            !s.contains("always exactly one 4 KiB page"),
            "F-UR-7 flip did not land"
        );
        // Disclosed: the anchors that stay green by design.
        // F-UR-1's four defect anchors point at surfaces the
        // scrub deliberately does not touch.
        assert!(
            !u.contains("write_bytes"),
            "F-UR-1 premise: untyped.rs must stay scrub-free (carve-side heal)"
        );
        let pmm = read_anchor(PMM_RS);
        assert_eq!(
            pmm.matches("write_bytes").count(),
            1,
            "F-UR-1 premise: PMM keeps its lone alloc-map init"
        );
        // F-UR-2's presence needles persist under the quota.
        for kept in [
            "const MAX_REGISTRY_ENDPOINTS: usize = 256;",
            "\"capability space table full\"",
        ] {
            assert!(
                s.contains(kept),
                "F-UR-2 premise drifted (the registries stay): {kept}"
            );
        }
    }

    /// The ledger rows keep the recorded state: each F-UR row
    /// stays OPEN (the integrator flips the status cell at
    /// merge, so the live rows assert the pre-merge state);
    /// F-UR-5/F-UR-7 carry `--` (records-only, no fix lane). The
    /// lane doc dispositions each finding; the TRACK-U row
    /// carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in [
            "F-UR-1", "F-UR-2", "F-UR-3", "F-UR-4", "F-UR-5", "F-UR-6", "F-UR-7",
        ] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("OPEN"), "{id} row lost the OPEN cell");
            if ["F-UR-5", "F-UR-7"].contains(&id) {
                assert!(
                    row.contains("| -- |"),
                    "{id} is a record finding (-- assignee) and drifted"
                );
            } else {
                assert!(row.contains(LANE), "{id} row lost the lane");
            }
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-UR-1", "F-UR-2", "F-UR-3", "F-UR-4", "F-UR-5", "F-UR-6", "F-UR-7", LANE,
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-fix-untyped-retype |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(
            row.contains("lane/w25-fix-untyped-retype"),
            "row lost the branch"
        );
        assert!(row.contains("F-UR-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the three granted cap files;
    /// nothing else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the cap grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the three
    /// production sites + the compile-forced r20_f20_2 fixture
    /// migration (F-UR-5 removed `new()`; its four call sites
    /// take `new_owned` with the stated order) + this pin +
    /// lib.rs + tracker + lane doc + .gitignore only -- sidecar
    /// + evidence land above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == F20_TEST_RS
                || p == ".gitignore"
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-fix-untyped-retype |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-fix-untyped-retype |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_untyped_retype;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_untyped_retype;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_untyped_retype\""), "MODS admit");
        assert!(lib.contains("\"| w25-fix-untyped-retype |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_loader" <
        // "r_fix_w25_untyped_retype" < "r_fix_w25_virtio_dev".
        assert!(
            "r_fix_w25_loader" < "r_fix_w25_untyped_retype"
                && "r_fix_w25_untyped_retype" < "r_fix_w25_virtio_dev",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| corr-w25-fix-capspace-rev |" <
        // "| w25-fix-untyped-retype |" < "| w25-fix-vspace-ucv-rev |".
        assert!(
            "| corr-w25-fix-capspace-rev |" < "| w25-fix-untyped-retype |"
                && "| w25-fix-untyped-retype |" < "| w25-fix-vspace-ucv-rev |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib
            .find("\"r_fix_w25_untyped_retype\"")
            .expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_loader\"").expect("loader MODS") < mods_pos
                && mods_pos < lib.find("\"r_fix_w25_virtio_dev\"").expect("virtio MODS"),
            "MODS seat is not between loader and virtio_dev"
        );
        let rows_pos = lib
            .find("\"| w25-fix-untyped-retype |\"")
            .expect("ROWS entry");
        assert!(
            lib.find("\"| corr-w25-fix-capspace-rev |\"")
                .expect("capspace-rev ROWS")
                < rows_pos
                && rows_pos
                    < lib
                        .find("\"| w25-fix-vspace-ucv-rev |\"")
                        .expect("ucv ROWS"),
            "ROWS seat is not between corr-w25-fix-capspace-rev and w25-fix-vspace-ucv-rev"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains(LANE), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
