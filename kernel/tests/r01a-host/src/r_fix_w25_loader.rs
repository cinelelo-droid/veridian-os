//! KERNEL-FIX LANE -- `fix-w25-loader` (branched off
//! `origin/wave1/integration` tip
//! `5d2b61e440eeac18e75a289ef8b21f3baab82f79`): heals the five
//! findings of the `w25-audit-loader` record lane (PR #733,
//! doc `docs/tracku/reviews/w25-loader.md`, ledger rows
//! F-LD-1..5 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-LD-1 (n, CONFIRMED) -- `loader/mod.rs` initramfs map
//!     leg: `(size + PAGE_SIZE-1)/PAGE_SIZE` wrapped in usize
//!     on a BootInfo-declared `initramfs_size`, and the page
//!     loop `.expect`ed every map over a device-supplied count.
//!     The heal validates the window once up front -- a
//!     page-rounded extent under checked arithmetic, a
//!     page-aligned phys base, a non-wrapping phys range inside
//!     the architected width (else `PhysAddr::new` truncates
//!     into an alias), and a VA end at or below the first
//!     loader-reserved band above the window (the user stacks)
//!     -- then refuses out-of-bounds windows and rolls a
//!     partial map back to the absent shape (0/0 exported to
//!     init) instead of panicking.
//!   * F-LD-2 (n, CONFIRMED) -- initramfs + inventory publish
//!     maps were R+X (`PRESENT|USER`, no `NO_EXECUTE`) vs the
//!     tree's own n-WAVE5-4 NX convention (the telemetry arm
//!     two legs up, the user stacks). Both user-data windows
//!     now carry NO_EXECUTE.
//!   * F-LD-3 (n, CONFIRMED) -- `spawn_component` handed
//!     page-aligned `STACK_TOP` verbatim as initial RSP where
//!     the roottask arm uses `stack_top.0 - 8`; the component
//!     path now passes `STACK_TOP - 8` (RSP % 16 == 8 on
//!     function entry, simulating a pushed return address).
//!   * F-LD-4 (n, CONFIRMED) -- the `e_entry` gate was
//!     page-granular (any loaded page accepted: NX pages, W
//!     pages, alignment slack); entry must now land inside the
//!     byte range of a PT_LOAD that declares PF_X. A
//!     `p_flags == 0` ("no access") PT_LOAD now materializes
//!     nothing instead of silently gaining R.
//!   * F-LD-5 (n, SUSPECT) -- the three `.expect` panic sites
//!     inside `load_elf` (remap / frame alloc / map) reachable
//!     on unauthenticated initrd bytes; all three are now
//!     honest `return None` refusals, and the
//!     allocated-but-never-mapped frame returns to the PMM.
//!
//! The audit pin's `defect_state_pins` flips red on all five
//! findings (wrapping-count needle gone, initramfs map
//! `.expect` gone, `tar_flags` R+X literal gone, inventory
//! flags literal gone, the spawn_call `STACK_TOP,` census
//! flips, both page-granular entry needles gone, all three
//! ELF `.expect` literals gone); `lexical_recount_matches_doc`
//! goes red by construction (it pins the pre-fix census --
//! expected-red, integrator re-aims). The audit module itself
//! is untouched -- zero records-side re-aims this lane.
//!
//! Evidence: `kernel/logs/fix-w25-loader/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_LOADER.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-loader.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_loader.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "eb0ba4261fc460b284174c35155528398fc78e68";
    const BASE: &str = "5d2b61e440eeac18e75a289ef8b21f3baab82f79";
    const LANE: &str = "w25-loader";
    const MOD_RS: &str = "kernel/src/loader/mod.rs";
    const INV_RS: &str = "kernel/src/loader/inventory.rs";
    const ELF_RS: &str = "kernel/src/loader/elf.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_LOADER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-loader.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- `kernel/src/loader/*` + `kernel/src/component/*`
    /// per the dispatch grant.
    const PROD: &[&str] = &[CONSUMER_RS, ELF_RS, INV_RS, MOD_RS];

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

    /// Occurrence count of `needle` in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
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

    // === F-LD-1: initramfs window validated once, up front,
    //     under checked arithmetic -- and bounded by the first
    //     loader-reserved band above it.

    /// The wrapping usize page-count expression is gone; the
    /// page-rounded extent, aligned phys base, architected-width
    /// phys end, and VA ceiling are all checked arithmetic.
    #[test]
    fn fix_ld1_initramfs_window_checked_and_bounded() {
        let m = read_anchor(MOD_RS);
        for needle in [
            "let window_top = USER_STACK_TOPS[0] - USER_STACK_PAGES * PAGE_SIZE;",
            "size.checked_add(PAGE_SIZE - 1)",
            "phys_start.checked_add(len)",
            "INITRAMFS_USER_VA.checked_add(len)",
            "phys_end <= (1u64 << 52)",
            "va_end <= window_top",
            "phys_start % PAGE_SIZE != 0",
        ] {
            assert!(m.contains(needle), "F-LD-1 heal needle missing: {needle}");
        }
        for gone in [
            "let pages = (size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize;",
            ".expect(\"Failed to map initramfs page\")",
            ".expect(\"[LOADER] initramfs physical address overflow\")",
            ".expect(\"[LOADER] initramfs virtual address overflow\")",
        ] {
            assert!(!m.contains(gone), "F-LD-1 defect survived: {gone}");
        }
        // The refused shape is the absent shape.
        assert!(
            m.contains("let mut initramfs_user_va = 0;")
                && m.contains("let mut initramfs_size = 0;"),
            "F-LD-1: the absent-initramfs export arm drifted"
        );
    }

    /// A half-failed map rolls its pages back instead of
    /// exporting a truncated archive; the exports to init are
    /// gated behind `mapped == pages`.
    #[test]
    fn fix_ld1_initramfs_map_rolls_back() {
        let m = read_anchor(MOD_RS);
        let win = window_text(
            &m,
            "if let Some((phys_start, size)) = initramfs_info",
            "[LOADER] User entry point",
        );
        for needle in [
            "let mut mapped = 0u64;",
            "while mapped < pages",
            ".is_err()",
            "let rv = INITRAMFS_USER_VA + i * PAGE_SIZE;",
            /* Re-aim (r01a-candidatos): 50f6792d0 (F-VSM-REV-2) hoisted the VA into `rv` and replaced the silent `let _ =` with a matched result + shootdown retry; rollback still unmaps every one of the `mapped` pages */
            ".unmap_page(VirtAddr(rv))",
            "retry_vspace_shootdown(",
            "[LOADER] Refusing initramfs window",
            "[LOADER] Initramfs map failed at page",
        ] {
            assert!(win.contains(needle), "initramfs leg missing: {needle}");
        }
        // Exports run only on the fully-mapped arm.
        let gate = win.find("if mapped == pages").expect("map gate");
        let export = win
            .find("initramfs_user_va = INITRAMFS_USER_VA;")
            .expect("user_va export");
        let export2 = win.find("initramfs_size = size;").expect("size export");
        assert!(
            gate < export && gate < export2,
            "F-LD-1: initramfs exports are not behind the full-map gate"
        );
    }

    // === F-LD-2: initramfs + inventory user maps take the
    //     n-WAVE5-4 NX convention (NO_EXECUTE on read-only data).

    #[test]
    fn fix_ld2_user_data_windows_nx() {
        let m = read_anchor(MOD_RS);
        // The convention arm (telemetry page) and the healed tar
        // arm now read identically.
        assert!(
            count(
                &m,
                "PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"
            ) >= 2,
            "F-LD-2: initramfs tar arm did not adopt the NX convention"
        );
        assert!(
            !m.contains("let tar_flags = PageFlags::PRESENT | PageFlags::USER;"),
            "F-LD-2: initramfs arm kept the R+X literal"
        );
        let inv = read_anchor(INV_RS);
        assert!(
            inv.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE,"),
            "F-LD-2: inventory publish map did not gain NO_EXECUTE"
        );
        assert!(
            !inv.contains("PageFlags::PRESENT | PageFlags::USER,"),
            "F-LD-2: inventory arm kept the R+X literal"
        );
        // The convention sites themselves are intact: stack arm
        // keeps W|NX, telemetry arm keeps its flags.
        assert!(
            m.contains("| PageFlags::NO_EXECUTE;") && m.contains("PageFlags::WRITABLE"),
            "F-LD-2: the n-WAVE5-4 convention sites drifted"
        );
    }

    // === F-LD-3: spawn_component's initial RSP carries the
    //     roottask arm's -8 ABI fix.

    #[test]
    fn fix_ld3_spawn_rsp_abi_aligned() {
        let c = read_anchor(CONSUMER_RS);
        let spawn = &c[c.find("fn spawn_component").expect("spawn_component")..];
        let cut = spawn
            .find("crate::sched::scheduler::create_user_thread(")
            .expect("create_user_thread call");
        let call = &spawn[cut..cut + 400];
        assert!(
            call.contains("STACK_TOP - 8") && !call.contains("STACK_TOP,"),
            "F-LD-3: spawn_component RSP did not take the -8 ABI fix"
        );
        let m = read_anchor(MOD_RS);
        assert!(
            m.contains("stack_top.0 - 8"),
            "F-LD-3: the roottask reference arm drifted"
        );
        // The arithmetic the convention encodes: the fixed rsp
        // is congruent to 8 mod 16 on function entry.
        assert_eq!((0x7FFF_FFFF_F000u64 - 8) % 16, 8);
        assert_eq!(0x7FFF_FFFF_F000u64 % 16, 0);
    }

    // === F-LD-4: entry inside an executable byte range; a
    //     p_flags==0 PT_LOAD materializes nothing.

    /// The `e_entry` gate is armed only by a PT_LOAD that
    /// declares PF_X and is consulted once after the phdr loop;
    /// the page-granular "any loaded page" needles are gone.
    #[test]
    fn fix_ld4_entry_inside_exec_byte_range() {
        let e = read_anchor(ELF_RS);
        let load = &e[e.find("pub fn load_elf(").expect("load_elf")..];
        for needle in [
            "let mut entry_in_exec_segment = false;",
            "(phdr.p_flags & PF_X) != 0",
            "header.e_entry >= phdr.p_vaddr",
            "header.e_entry < end_vaddr",
            "entry_in_exec_segment = true;",
            "if !entry_in_exec_segment",
            "Entry point outside every executable PT_LOAD byte range",
        ] {
            assert!(
                load.contains(needle),
                "F-LD-4 heal needle missing: {needle}"
            );
        }
        assert!(
            load.find("entry_in_exec_segment = true;")
                .expect("arming site")
                < load.find("if !entry_in_exec_segment").expect("gate"),
            "F-LD-4: the arming site must precede the entry gate"
        );
        for gone in [
            "header.e_entry >= p.vaddr_page",
            "p.vaddr_page.saturating_add(PAGE_SIZE as u64)",
            "[ELF] Entry point outside every loaded segment",
        ] {
            assert!(!load.contains(gone), "F-LD-4 defect survived: {gone}");
        }
    }

    /// A `p_flags == 0` ("no access") PT_LOAD is skipped before
    /// the flags mint -- bytes uncopied, VA range unmapped. The
    /// `segment_page_flags` base arm keeps its documented shape
    /// for real flags (regression guard on the shared base).
    #[test]
    fn fix_ld4_pflags_zero_materializes_nothing() {
        let e = read_anchor(ELF_RS);
        let load = &e[e.find("pub fn load_elf(").expect("load_elf")..];
        let skip = load.find("phdr.p_flags == 0").expect("zero-flags skip");
        let mint = load
            .find("segment_page_flags(phdr.p_flags)")
            .expect("flags mint");
        assert!(
            skip < mint,
            "F-LD-4: the zero-flags skip must precede the flags mint"
        );
        let arm = &load[skip..skip + 120];
        assert!(
            arm.contains("continue;"),
            "F-LD-4: the zero-flags arm does not skip"
        );
        let spf = &e[e.find("fn segment_page_flags").expect("segment_page_flags")..];
        let spf_end = spf.find("fn merge_page_flags").expect("merge_page_flags");
        let spf = &spf[..spf_end];
        assert!(
            spf.contains("PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED"),
            "F-LD-4: the flags-mint base arm drifted"
        );
    }

    // === F-LD-5: load_elf's alloc sites are honest refusals.

    /// The three `.expect` panic sites are gone; each carries
    /// the same message text on a `return None` refusal, and
    /// the map-failure arm returns the allocated frame to the
    /// PMM (a frame the destroy walk could never reach).
    #[test]
    fn fix_ld5_load_elf_honest_errors() {
        let e = read_anchor(ELF_RS);
        for gone in [
            ".expect(\"Failed to remap ELF segment page\")",
            ".expect(\"Failed to allocate physical frame for ELF segment\")",
            ".expect(\"Failed to map ELF segment page\")",
        ] {
            assert!(!e.contains(gone), "F-LD-5 defect survived: {gone}");
        }
        for kept in [
            "[ELF] Failed to remap ELF segment page",
            "[ELF] Failed to allocate physical frame for ELF segment",
            "[ELF] Failed to map ELF segment page",
        ] {
            assert!(e.contains(kept), "F-LD-5 honest message missing: {kept}");
        }
        assert!(
            e.contains("crate::mm::pmm::PMM.lock().free(frame, 0)"),
            "F-LD-5: the unmapped frame is not returned to the PMM"
        );
        // Zero panic-on-alloc remains inside load_elf.
        let load = &e[e.find("pub fn load_elf(").expect("load_elf")..];
        assert!(
            !load.contains(".expect(\""),
            "F-LD-5: an .expect() survived inside load_elf"
        );
    }

    /// The audit pin module is untouched -- its five defect
    /// asserts still pin the pre-heal literals, and the healed
    /// code flips each one red at run time (the integrator
    /// re-aims them at merge). This pin re-verifies each flip
    /// is REAL on the live text.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "let pages = (size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize;",
            // The defect literals ride the audit source as
            // escaped string contents (`\"`) -- the escaped
            // forms are the code-level needles.
            ".expect(\\\"Failed to map initramfs page\\\")",
            "let tar_flags = PageFlags::PRESENT | PageFlags::USER;",
            "call.contains(\"STACK_TOP,\") && !call.contains(\"STACK_TOP - 8\")",
            "header.e_entry >= p.vaddr_page",
            "header.e_entry < p.vaddr_page.saturating_add(PAGE_SIZE as u64)",
            ".expect(\\\"Failed to remap ELF segment page\\\")",
            ".expect(\\\"Failed to allocate physical frame for ELF segment\\\")",
            ".expect(\\\"Failed to map ELF segment page\\\")",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // F-LD-1 flip: the wrapping page-count and its map
        // `.expect` are both gone from the live mod.rs.
        let m = read_anchor(MOD_RS);
        assert!(
            !m.contains(
                "let pages = (size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize;"
            ) && !m.contains(".expect(\"Failed to map initramfs page\")"),
            "F-LD-1 flip did not land"
        );
        // F-LD-2 flip: neither user-data window keeps the R+X
        // literal.
        let inv = read_anchor(INV_RS);
        assert!(
            !m.contains("let tar_flags = PageFlags::PRESENT | PageFlags::USER;")
                && !inv.contains("PageFlags::PRESENT | PageFlags::USER,"),
            "F-LD-2 flip did not land"
        );
        // F-LD-3 flip: the spawn call window now carries the
        // -8 form, not `STACK_TOP,`.
        let c = read_anchor(CONSUMER_RS);
        let spawn = &c[c.find("fn spawn_component").expect("spawn_component")..];
        let cut = spawn
            .find("crate::sched::scheduler::create_user_thread(")
            .expect("create_user_thread call");
        let call = &spawn[cut..cut + 400];
        assert!(
            call.contains("STACK_TOP - 8") && !call.contains("STACK_TOP,"),
            "F-LD-3 flip did not land"
        );
        // F-LD-4 flip: the page-granular entry needles are gone.
        let e = read_anchor(ELF_RS);
        assert!(
            !e.contains("header.e_entry >= p.vaddr_page")
                && !e.contains("header.e_entry < p.vaddr_page.saturating_add(PAGE_SIZE as u64)"),
            "F-LD-4 flip did not land"
        );
        // F-LD-5 flip: all three panic literals are gone.
        for site in [
            ".expect(\"Failed to remap ELF segment page\")",
            ".expect(\"Failed to allocate physical frame for ELF segment\")",
            ".expect(\"Failed to map ELF segment page\")",
        ] {
            assert!(!e.contains(site), "F-LD-5 flip did not land: {site}");
        }
    }

    /// The ledger rows keep the recorded state: each F-LD row
    /// names this lane and stays OPEN (the integrator flips the
    /// status cell at merge, so the live rows assert the
    /// pre-merge state). The lane doc dispositions each
    /// finding; the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in ["F-LD-1", "F-LD-2", "F-LD-3", "F-LD-4", "F-LD-5"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("fix-w25-loader"), "{id} row lost the lane");
            assert!(row.contains("OPEN"), "{id} row lost the OPEN cell");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-LD-1", "F-LD-2", "F-LD-3", "F-LD-4", "F-LD-5", LANE] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-loader |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-loader"), "row lost the branch");
        assert!(row.contains("F-LD-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the four granted files
    /// (loader/{mod,inventory,elf}.rs + component/consumer.rs);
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
            "kernel/src touched outside the loader/component grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the four
    /// production sites + this pin + lib.rs + tracker + lane
    /// doc + .gitignore only -- sidecar + evidence land above
    /// LANE_HEAD by convention.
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
            last_row.starts_with("| w25-loader |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-loader |"))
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
            last_mod == "pub mod r_fix_w25_loader;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_loader;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_loader\""), "MODS admit");
        assert!(lib.contains("\"| w25-loader |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_capspace" <
        // "r_fix_w25_loader" < "r_fix_w25_virtio_dev".
        assert!(
            "r_fix_w25_capspace" < "r_fix_w25_loader"
                && "r_fix_w25_loader" < "r_fix_w25_virtio_dev",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| corr-w25-landlock |" <
        // "| w25-loader |" < "| w25-loader-harden |".
        assert!(
            "| corr-w25-landlock |" < "| w25-loader |"
                && "| w25-loader |" < "| w25-loader-harden |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_loader\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_capspace\"").expect("capspace MODS") < mods_pos
                && mods_pos < lib.find("\"r_fix_w25_virtio_dev\"").expect("virtio MODS"),
            "MODS seat is not between capspace and virtio_dev"
        );
        let rows_pos = lib.find("\"| w25-loader |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| corr-w25-landlock |\"")
                .expect("landlock ROWS")
                < rows_pos
                && rows_pos < lib.find("\"| w25-loader-harden |\"").expect("harden ROWS"),
            "ROWS seat is not between corr-w25-landlock and w25-loader-harden"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-loader"), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
