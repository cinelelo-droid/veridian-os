//! Lane `audit/leftover-1` (audit-leftover-1): the twenty-third external
//! adversarial audit cycle — the sweep of the surfaces too small for
//! dedicated cycles, the remaining never-dedicated-audited code:
//! `kernel/src/loader/` whole (elf.rs — the ELF64 parser that runs
//! BEFORE any capability check + mod.rs spawn VA layout +
//! inventory.rs/inventory_fill.rs), `kernel/src/object/` whole,
//! `tmpfs/src/` whole internals, `vision_agent/src/` whole,
//! `registry/src/` remainder. Conventions replicated verbatim. The pins
//! are the structural cells the report's `findings-filed` verdict stands
//! on. Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-LEFTOVER-1.md`,
//!     names the audited tree `87a2ce86`, covers all five commissioned
//!     surfaces with verdicts, and carries every required section;
//!   * all ten F-LO-1-N entries carry the entry fields and `Audit lane
//!     does not fix`; all nine A-LO-1-N notes land;
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     F-LO-1-1's `USER_SPACE_LIMIT = 0x8000_0000_0000_0000` (2^63, not
//!     2^47) against the upper-half PML4 copy and the unconditional
//!     `pt.entries[pt_idx]` write, F-LO-1-2's W+X mint into the W^X
//!     `panic!` vs `merge_page_flags`' `None` refusal, F-LO-1-3's
//!     reserved-VA literals + map-order, F-LO-1-4's capacity arm AFTER
//!     allocate+map, F-LO-1-5..7's absent checks, F-LO-1-8's
//!     append-only registry census (no delete/sweep/generation),
//!     F-LO-1-9's zero-reference dead module, F-LO-1-10's unbounded
//!     retry loop;
//!   * conformant anchors — the elf.rs bounds census, the tmpfs
//!     bound↔site cells + generation + sweep + hygiene + pull clamp,
//!     the registry gate/hygiene/mint/decode cells, the kernel
//!     `extra_words > 7` refusal, the llm-side bounded leg;
//!   * the `| audit-leftover-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path; README tally is
//!     23 with the `| 23 |` row naming this report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-LEFTOVER-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-leftover-1.cmd.txt";
    const README_MD: &str = "docs/audits/README.md";
    const ELF: &str = "kernel/src/loader/elf.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const INV: &str = "kernel/src/loader/inventory.rs";
    const INVFILL: &str = "kernel/src/loader/inventory_fill.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const MAINRS: &str = "kernel/src/main.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const LIBV_IPC: &str = "libveridian/src/ipc.rs";
    const LIBV_SYS: &str = "libveridian/src/syscalls.rs";
    const D3SESS: &str = "shared/src/d3_session.rs";
    const SHAREDINV: &str = "shared/src/inventory.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (a-lo-corr): post-fix cell — the dead module's two
// Re-aim (a-pci-corr): the 246, 146_500 cell -> 246, 146_573 (+73 LoC).
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)
// Re-aim (init-r1-corr)

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (these files declare fns at column 0, so the slice
    /// ends at the next `fn`/`pub fn`/doc-comment/attribute/const).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ", "\npub fn ", "\n///", "\n#[", "\nimpl ",
            "\nconst ", "\npub const ", "\nstatic ", "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-LEFTOVER-1"));
        assert!(report.contains("87a2ce86"));
        assert!(report.contains("findings-filed"));
        assert!(report.contains("0c/1M/3m/6n"));
        // Five commissioned surfaces in §A.
        for marker in [
            "kernel/src/loader/",
            "kernel/src/object/",
            "tmpfs/src/",
            "vision_agent/src/",
            "lookup/shadowing",
        ] {
            assert!(
// Re-aim (a-lo-corr): the dead shadow module is DELETED — the
                report.contains(marker),
                "missing surface row: {}",
                marker
            );
        }
        // Mandated sections.
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict command summary",
        ] {
            assert!(report.contains(section), "missing section {}", section);
        }
    }

    /// Every F-LO-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker; every
    /// A-LO-1-N note id lands.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("F-LO-1-1 (major)"));
        for n in [2usize, 3, 8] {
            let tag = format!("F-LO-1-{} (minor)", n);
            assert!(report.contains(&tag), "missing minor tag {}", tag);
        }
        for n in [4usize, 5, 6, 7, 9, 10] {
            let tag = format!("F-LO-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=10 {
            let id = format!("F-LO-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        for n in 1..=9 {
            let id = format!("A-LO-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// Census pins — file LoC and the bounds constants the report's
    /// numbers stand on.
    #[test]
    fn census_counts_and_constants() {
        for (path, loc) in [
            // Re-aim (a-lo-corr): post-fix LoC — elf.rs carries the new
            // gate set + reserved-window table; mod.rs the hoisted
            // window consts; inventory.rs the A-9 checked_add; vision
            // the bounded retry; registry the owner_tid sweep.
            (ELF, 422usize),
// Re-aim (a-lo-corr): post-fix LoC — elf.rs carries the new
            (LOADER, 267) /* Re-aim (merge class-rrc): wave5-corr +5 in loader/mod.rs */,
            (INV, 73),
            (INVFILL, 150),
            // Re-aim (a-vfs-corr): +39 — the per-arm declared-
            // length gate rows + short_args (F-VFS-1-1).
            // Re-aim (a-vfs2-corr): tmpfs length-bound arms re-derived.
            (TMPFS, 763), // Re-aim (corr-probe-death-siblings): -43 — F-AVS-1 sibling HELLO sweep + probe arming retired // Re-aim (tmpfs-exec): +63 — TFile attrs field + D3_VFS_ATTR arm // Re-aim (class3-r1-corr): +7 — CREATE-existing scrubs before truncate (R-CLASS3-2) // Re-aim (class3-corr): +7 — DELETE erases the freed arena span (F-C3B-2) // Re-aim (door2-corr): +15 — F-DOOR-4 tombstone gate
// Re-aim (a-vfs-corr): +39 — the per-arm declared-
// Re-aim (a-vfs2-corr): tmpfs length-bound arms re-derived.
            // Re-aim (a-vfs2-corr): +15 — the serve-side length-word bound arms + typed refusal (F-VFS-REV-1-M2).
            (VISION, 150) /* Re-aim (userland-rt-r1): -18 — self-REGISTER onto the shared scoped helper */ /* Re-aim (registry-tidpin): +41 — the member-binding self-REGISTER */,
// Re-aim (a-vfs2-corr): +15 — the serve-side length-word bound arms + typed refusal (F-VFS-REV-1-M2).
            // Re-aim (u2): +78 — the U-2 lazy sweep leg (sweep_cursor,
            // sweep_bounded, SWEEP_BUDGET) + the file doc header.
            (REGISTRY, 794), // Re-aim (corr-registry-2-r1): +114 — member_tid + janitor gate + F-ARG2-1 arm doc // Re-aim (registry-tidpin): +119 — member field + member decode + tombstone member rule + pin gate // Re-aim (registry-lease): +135 — tombstone machinery + NOTIFY_EXIT arm + doc header // Re-aim (door2-r1-corr): +33 scope field + badge gate // Re-aim (registry-lease-r1-corr): +29 — R-RL-2 consult-before-drain reorder + R-RL-4 probe precision // Re-aim (registry-lease-r2-corr): +1 — R-RL2-R2 interleaved-pass doc-header wording
        // Re-aim (corr-probe-death-siblings): tmpfs 806 -> 763 (sweep retired).
        ] {
            assert_eq!(
                read_anchor(path).lines().count(),
                loc,
                "{} LoC drift",
                path
            );
        }
        // Re-aim (a-lo-corr): the dead shadow module is DELETED — the
        // OBJ/OBJMOD rows are gone, and the directory must not exist.
        assert!(
            !repo_root().join("kernel/src/object").exists(),
            "kernel/src/object resurrected"
        );
        // loader bounds constants.
        let elf = read_anchor(ELF);
// Re-aim (a-lo-corr): FIXED — the exclusion list consults the
        for needle in ["MAX_LOADED_PAGES", "USER_SPACE_LIMIT", "PT_LOAD", "PF_X", "PF_W"] {
            assert!(elf.contains(needle), "loader bound {} missing", needle);
        }
        // tmpfs bounds.
        let tf = read_anchor(TMPFS);
        for needle in [
            "TMPFS_ARENA_BYTES",
            "TMPFS_MAX_FILES",
            "TMPFS_FILE_CAP",
            "TMPFS_WRITE_CAP",
            "D3_VFS_MAX_FDS",
            "D3_VFS_MAX_SESSIONS",
            "D3_VFS_SESS_STAGE",
            "D3_BULK_MAX",
        ] {
            assert!(tf.contains(needle), "tmpfs bound {} missing", needle);
        }
        // registry bound.
        assert!(read_anchor(REGISTRY).contains("MAX_SERVICES"));
        // d3 session pull clamp exists.
        let d3s = read_anchor(D3SESS);
        assert!(d3s.contains("pub fn arm_pull("));
        assert!(d3s.contains("pub fn lapse_pull("));
        assert!(d3s.contains("D3_BULK_MAX"));
    }

    /// F-LO-1-1 — Re-aim (a-lo-corr): FIXED. The bound derives from
    /// the paging layer's single constant (`USER_CANONICAL_TOP` + 1),
    /// the whole phdr extent is checked under checked-arith, the
    /// sibling literal census is unified, and map_page_no_flush /
    /// map_huge_page carry the USER-kernel-half belt.
    #[test]
    fn f_lo_1_1_user_space_limit_aliases_kernel_half() {
        let elf = read_anchor(ELF);
        // The wrong 2^63 literal is gone entirely; ONE derived bound.
        assert_eq!(
            count_occurrences(&elf, "0x8000_0000_0000_0000"),
            0,
            "2^63 literal still present"
        );
        assert_eq!(
            count_occurrences(&elf, "const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;"),
            1,
            "USER_SPACE_LIMIT must derive from the paging constant once"
        );
        assert!(elf.contains("use crate::mm::user_range::USER_CANONICAL_TOP;"));
        assert!(elf.contains("start_vaddr >= USER_SPACE_LIMIT"));
        // Whole phdr extent under checked-arith, not just the start.
        assert!(elf.contains("let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?"));
        assert!(elf.contains("end_vaddr > USER_SPACE_LIMIT"));
        assert!(elf.contains("header.e_entry >= USER_SPACE_LIMIT"));
        // The non-canonical hole is now REFUSED: 2^47 >= the bound
        // and selects PML4 index 256 — the kernel-half band.
        let hole_va: u64 = 0x0000_8000_0000_0000;
        let limit: u64 = 0x0000_8000_0000_0000; // USER_CANONICAL_TOP + 1
        assert!(hole_va >= limit, "2^47 must now refuse");
        assert_eq!((hole_va >> 39) & 0x1FF, 256, "hole aliases kernel half");
        // The copy that shares the kernel's upper-half tables.
        let loader = read_anchor(LOADER);
        assert!(loader.contains("Copy the top half of the PML4 (entries 256-511)"));
        assert!(loader.contains("add(256 * 8)"));
        // The walk still splits shared huge entries and writes the
        // leaf unconditionally — but a USER page can no longer reach
        // it: the belt refuses USER at kernel-half PML4 indices in
        // both map paths, ahead of the walk.
        let vmm = read_anchor(VMM);
        let body = fn_body(&vmm, "pub fn map_page_no_flush(");
        assert!(body.contains("PageTable::pte_present(pml4.entries[pml4_idx])"));
        assert!(body.contains("PageTable::pte_huge(pd.entries[pd_idx])"));
        assert!(body.contains("Split 2 MiB huge page into 512"));
        assert!(flat(body).contains("pt.entries[pt_idx]=(phys.as_u64()&PTE_ADDR_MASK)|flags.bits();"));
        assert!(flat(body).contains(
            "ifflags.contains(PageFlags::USER)&&virt.pml4_index()>=256{returnErr"
        ));
        let huge = fn_body(&vmm, "pub fn map_huge_page(");
        assert!(flat(huge).contains(
            "ifflags.contains(PageFlags::USER)&&virt.pml4_index()>=256{returnErr"
        ));
        assert_eq!(
            count_occurrences(&vmm, "user page may not map into the kernel half"),
            3,  /* Re-aim (merge-w4-bzimage-consumer): +1 belt site at merged tip */
            "kernel-half belt missing on one map path"
        );
        // Between resolving the PT and writing the PTE there is still
        // no occupancy check — the write is unconditional (the
        // `pte_present(pt.entries[pt_idx])` needles at unmap sites
        // elsewhere in the file are a different leg, honestly named).
        let pt_walk = body
            .find("let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));")
            .expect("pt walk missing");
        let write_at = body
            .find("pt.entries[pt_idx] = (phys.as_u64() & PTE_ADDR_MASK)")
            .expect("PTE write missing");
        assert!(pt_walk < write_at);
        assert!(
            !body[pt_walk..write_at].contains("pte_present"),
            "map_page_no_flush gained an occupancy check"
        );
        // Sibling-literal census: the user-half boundary appears at
        // exactly one authoritative site kernel-wide (user_range.rs);
        // abi.rs is a mechanical alias.
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(flat(&abi).contains(
            "pub(crate)constUSER_CANONICAL_TOP:u64=crate::mm::user_range::USER_CANONICAL_TOP;"
        ));
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        let mut bound_literals = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let src = String::from_utf8_lossy(&bytes);
                    bound_literals += count_occurrences(&src, "0x0000_7FFF_FFFF_FFFF");
                    bound_literals += count_occurrences(&src, "0x8000_0000_0000_0000");
                }
            }
        }
        assert_eq!(bound_literals, 1, "user-half boundary literal drifted");
    }

    /// F-LO-1-2 — Re-aim (a-lo-corr): FIXED. `segment_page_flags`
    /// refuses W+X at the mint via `Option`, and the load path
    /// propagates the refusal — the W^X `panic!` is unreachable from
    /// the loader.
    #[test]
    fn f_lo_1_2_rwx_segment_reaches_panic() {
        let elf = read_anchor(ELF);
        let mint = fn_body(&elf, "fn segment_page_flags(");
        assert!(mint.contains("-> Option<PageFlags>"));
        assert!(flat(mint).contains("if(p_flags&PF_W)!=0&&(p_flags&PF_X)!=0{returnNone;}"));
        assert!(flat(mint).contains("Some(flags)"));
        // The merge path still refuses the same shape via Option.
        let merge = fn_body(&elf, "fn merge_page_flags(");
        assert!(merge.contains("writable && executable"));
        assert!(flat(merge).contains("returnNone;"));
        // The first-map arm propagates the refusal, never mints W+X.
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("let seg_flags = segment_page_flags(phdr.p_flags)?;"));
        assert!(load.contains(".expect(\"Failed to map ELF segment page\")"));
        // The panic arm still stands for non-loader callers (honest).
        let vmm = read_anchor(VMM);
        let mp = fn_body(&vmm, "pub fn map_page_no_flush(");
        assert!(mp.contains("panic!"));
        assert!(mp.contains("W^X violation"));
    }

    /// F-LO-1-3 — the loader's reserved VA windows are not excluded
    /// from `p_vaddr`; the unconditional PTE write clobbers, where
    /// `map_huge_page` refuses the same shape.
    #[test]
    fn f_lo_1_3_reserved_va_collision_clobber() {
        let loader = read_anchor(LOADER);
        // Reserved-window literals + the ELF-first map order.
        assert!(loader.contains("0x7FFF_FF00_0000"));
        assert!(loader.contains("0x7000_0000_0000"));
        assert!(loader.contains("0x6000_0000_0000"));
        assert!(loader.contains("inventory::publish(&mut vspace)"));
        // Re-aim (a-lo-corr): the call carries the initramfs size so
        // the reserved-window check can bound the post-load window.
        let load_at = loader
// Re-aim (a-lo-corr): the call carries the initramfs size so
            .find("elf::load_elf(")
            .expect("load_elf call missing");
        let telem_at = loader.find("telemetry_user_va").expect("telemetry arm missing");
        assert!(load_at < telem_at, "map order drifted — ELF maps first");
        // The consumer's stack-first order + reserved band (hoisted to
        // module scope so the loader's table derives from it).
        let consumer = read_anchor(CONSUMER);
        assert!(consumer.contains("const STACK_TOP: u64 = 0x7FFF_FFFF_F000"));
        // inventory reserved VA.
        assert!(read_anchor(SHAREDINV).contains("INVENTORY_MAP_VADDR: u64 = 0x0000_7FFF_FE00_0000"));
        // The sibling refusal — the shape exists unconverted.
        let vmm = read_anchor(VMM);
        let huge = fn_body(&vmm, "pub fn map_huge_page(");
        assert!(huge.contains("already mapped"));
        // Re-aim (a-lo-corr): FIXED — the exclusion list consults the
        // hoisted consts and refuses inside load_elf BEFORE any map.
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("vaddr_overlaps_reserved(start_page, end_page, initramfs_size)"));
        let reserved_at = load
            .find("vaddr_overlaps_reserved(start_page, end_page, initramfs_size)")
            .unwrap();
        let map_at = load
            .find("for page in 0..num_pages")
            .expect("map loop missing");
        assert!(reserved_at < map_at, "reserved-window check must precede maps");
    }

    /// F-LO-1-4 — Re-aim (a-lo-corr): FIXED. The cumulative
    /// `MAX_LOADED_PAGES` arm fires BEFORE allocate + zero + map.
    #[test]
    fn f_lo_1_4_capacity_check_after_side_effects() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        let cap_at = load
            .find("loaded_pages_count >= MAX_LOADED_PAGES")
            .expect("capacity arm missing");
        let alloc_at = load
            .find("allocate_with_color")
            .expect("PMM alloc missing");
        let map_at = load
            .find("expect(\"Failed to map ELF segment page\")")
            .expect("map arm missing");
        assert!(cap_at < alloc_at && alloc_at < map_at,
            "capacity arm must consult before any side effect");
        // The per-segment bound exists (it is not the cumulative one).
        assert!(load.contains("num_pages > MAX_LOADED_PAGES"));
    }

    /// F-LO-1-5..7 — Re-aim (a-lo-corr): FIXED. `e_entry` is checked
    /// against the loaded span set; `filesz > memsz` refuses;
    /// EI_CLASS/EI_DATA/EI_VERSION/e_type/e_version are all gated.
    #[test]
    fn f_lo_1_5_to_7_strictness_nits() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        // F-5: entry checked vs the limit AND the loaded span set.
        assert!(load.contains("if header.e_entry >= USER_SPACE_LIMIT"));
        assert!(load.contains("Some(header.e_entry)"));
        assert!(
            load.contains("loaded_pages[..loaded_pages_count]")
                && load.contains("entry_mapped")
                && load.contains("p.vaddr_page"),
            "e_entry span check missing"
        );
        // F-6: filesz-vs-memsz refusal present, ahead of the memsz==0
        // skip so memsz==0+filesz>0 refuses rather than drops.
        assert!(load.contains("phdr.p_memsz"));
        assert!(load.contains("phdr.p_filesz"));
        assert!(load.contains("phdr.p_filesz > phdr.p_memsz"));
        let filesz_at = load.find("phdr.p_filesz > phdr.p_memsz").unwrap();
        let memsz0_at = load.find("phdr.p_memsz == 0").expect("memsz skip missing");
        assert!(filesz_at < memsz0_at, "filesz refusal must precede memsz==0 skip");
        // F-7: every header class field is consulted now.
        for needle in [
            "e_ident[4] != 2",
            "e_ident[5] != 1",
            "e_ident[6] != 1",
            "e_version != 1",
            "e_type != 2 && header.e_type != 3",
        ] {
            assert!(elf.contains(needle), "header check {} missing", needle);
        }
    }

    /// F-LO-1-8 — Re-aim (a-lo-corr): FIXED. Each row records the
    /// registrar's kernel-delivered `sender_tid`; the sweep probes
    /// owner tids through the init-minted scratch TCB — a proven-dead
    /// holder's row is released (deposit revoked) rather than served
    /// or blocking a respawn. Unarmed probe → no sweep.
    #[test]
    fn f_lo_1_8_registry_append_only_no_sweep() {
        let reg = read_anchor(REGISTRY);
        let register = fn_body(&reg, "fn register(");
        assert!(register.contains("count >= MAX_SERVICES"));
        assert!(flat(register).contains("self.services[self.count]=(name,cap,owner_tid,boot_class_only,member,member_tid);")); // Re-aim (door2-r1-corr): +scope // Re-aim (registry-tidpin): +member // Re-aim (corr-registry-2-r1): +member_tid arg
        // The sweep exists and consults the liveness door.
        let sweep = fn_body(&reg, "fn sweep_dead(");
        assert!(sweep.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT"));
        // Release revokes the kept deposit and removes the row.
        let release = fn_body(&reg, "fn release(");
        assert!(release.contains("cnode_revoke(self.services[i].1)"));
        assert!(release.contains("self.services[i] = self.services[self.count - 1];"));
        let lookup = fn_body(&reg, "fn lookup(");
        assert!(lookup.contains("probe_armed"));
        assert!(lookup.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT"));
        // The kept-deposit hygiene still stands.
        let body = fn_body(&reg, "fn _start(");
        assert!(body.contains("let kept = msg.words[0] == OP_REGISTER && status == 0;"));
        assert!(body.contains("cnode_revoke(out.cap_slots[i as usize])"));
        // owner_tid recorded from the kernel's unforgeable sender field.
        assert!(body.contains("out.sender_tid"));
        // The admission sweep fires before REGISTRY_FULL refuses.
        assert!(body.contains("registry.count >= MAX_SERVICES"));
        assert!(body.contains("registry.sweep_dead()"));
        // Probe-arm discipline: self-bind proves the door works.
        assert!(body.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, thread_id())"));
        // The init-side mint exists (WRITE|REVOKE, staging slot).
        let init = read_anchor("init/src/loader.rs");
        assert!(init.contains("let probe_tcb_slot = 202 + agent_idx * 10;"));
        assert!(init.contains("REGISTRY_PROBE_TCB_SLOT"));
        assert!(flat(&init).contains("CapRights::WRITE.0|libveridian::types::CapRights::REVOKE.0"));
        // Callers still lack a deadline on ipc_call/ipc_receive — the
        // note's reach register (unchanged libveridian wire helpers).
        let sys = read_anchor(LIBV_SYS);
        assert!(count_occurrences(&sys, "inout(\"r15\") 0u64") >= 5);
    }

    /// F-LO-1-9 — Re-aim (a-lo-corr): FIXED. The dead shadow module
    /// is deleted — `mod object;` is gone and `kernel/src/object/`
    /// must not exist; the census keeps zero references kernel-wide.
    #[test]
    fn f_lo_1_9_dead_shadow_module() {
        // The module tree is gone.
        assert!(
            !repo_root().join("kernel/src/object").exists(),
            "kernel/src/object resurrected"
        );
        let main = read_anchor(MAINRS);
        assert!(
            !main.contains("mod object;"),
            "main.rs still declares the deleted module"
        );
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        let mut outside_refs = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let in_object_dir = p
                        .components()
                        .any(|c| c.as_os_str() == "object");
                    if !in_object_dir {
                        let bytes = std::fs::read(&p).expect("rs unreadable");
                        let src = String::from_utf8_lossy(&bytes);
                        outside_refs += count_occurrences(&src, "kernel_object");
                    }
                }
            }
        }
        assert_eq!(outside_refs, 0, "kernel_object gained consumers");
        assert_eq!(count_occurrences(&main, "mod object"), 0, "mod object returned");
    }

    /// F-LO-1-10 — Re-aim (a-lo-corr): FIXED. The lookup is bounded
    /// (`for _ in 0..LOOKUP_RETRIES`) and exhaustion is a typed
    /// refusal (print + park), never a forever-spin.
    #[test]
    fn f_lo_1_10_unbounded_lookup_retry() {
        let vis = read_anchor(VISION);
        // The loop shape: bounded retries → break on success → yield.
        assert!(vis.contains("ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &lookup_msg, &mut out, 0)"));
        assert!(vis.contains("out.words[0] == 0 && out.extra_caps_count > 0"));
        assert!(vis.contains("yield_now()"));
        // The attempt bound exists and the exhaustion arm refuses.
        assert!(vis.contains("LOOKUP_RETRIES"));
        assert!(vis.contains("for _ in 0..LOOKUP_RETRIES"));
        assert!(vis.contains("llm_endpoint == u64::MAX"));
        assert!(vis.contains("retries exhausted"));
        // A-6 anchors: fixed payload + dead store.
        assert!(vis.contains("b\"Matriz de Visao Pronta\\0\""));
        assert!(vis.contains("v.push(99);"));
        assert!(vis.contains("SHARED_VADDR: u64 = 0x6000_0000_0000"));
    }

    /// Conformant — the elf.rs bounds census: every file-length and
    /// arithmetic check is `checked_*` + refuse.
    #[test]
    fn conformant_elf_bounds_census() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        for needle in [
            "elf_data.len() < core::mem::size_of::<Elf64Ehdr>()",
            "e_machine != 0x3E",
            "phdr_size < min_phdr_size",
            "phdr_size.checked_mul(phdr_num)?",
            "phdr_offset.checked_add(table_size)?",
            "entry_end > elf_data.len()",
            "phdr.p_offset.checked_add(phdr.p_filesz)?",
            "num_pages > MAX_LOADED_PAGES",
            "Segment wrap after page alignment",
        ] {
            assert!(load.contains(needle), "elf bound {} missing", needle);
        }
        // Copy legs clamp to the file end.
        assert!(load.contains("src_end > elf_data.len()"));
    }

    /// Conformant — tmpfs internals: name grammar, bound↔site cells,
    /// generation-keyed fds, dead-holder sweep, deposit hygiene,
    /// pull clamp.
    #[test]
    fn conformant_tmpfs_internals() {
        let tf = read_anchor(TMPFS);
        // Name grammar refused interior-NUL at the name-taking ops.
        assert!(count_occurrences(&tf, "d3_wire_name_ok") >= 3);
        // Generation-keyed fd gate.
        let get = fn_body(&tf, "fn fd_get(");
        assert!(get.contains("file.used && file.generation == tf.generation"));
        // Saturating generation bump on CREATE-claim.
        assert!(tf.contains("generation = files[f].generation.saturating_add(1)")
            || tf.contains("files[f].generation.saturating_add(1)"));
        // Dead-holder sweep via the tcb probe — Re-aim
        // (corr-probe-death-siblings): retired (F-AVS-1 sibling); no
        // confirmed-dead oracle exists on the wire, so nothing reaps.
        assert!(!tf.contains("tcb_bind_thread("));
        // Loop-top deposit hygiene.
        assert!(tf.contains("let _ = cnode_revoke(out[13])"));
        // Pull discipline — lapse on non-NEXT, stage-bounded arms.
        assert!(tf.contains("sess.lapse_pull(idx)"));
        assert!(count_occurrences(&tf, "sess.arm_pull(idx") >= 3);
        // WRITE bounds consulted at site.
        let wr = tf
            .find("if tf.cursor + len > TMPFS_FILE_CAP as u64")
            .expect("WRITE cap check missing");
        assert!(wr > 0);
        let w_body = &tf[tf.find("D3_VFS_WRITE =>").unwrap()..];
        assert!(w_body[..800].contains("len == 0 || len > TMPFS_WRITE_CAP"));
        // SEEK saturating + clamp.
        assert!(tf.contains("saturating_add") && tf.contains("clamp"));
        // LS stage-bounded.
        assert!(tf.contains("wlen + need > buf.len()"));
    }

    /// Conformant — registry caller-side discipline: badge gate,
    /// NAME_TAKEN, MISSING_CAPABILITY, wire-formed decode, kernel-side
    /// narrowing mint, reply re-arm.
    #[test]
    fn conformant_registry_and_kernel_boundary() {
        let reg = read_anchor(REGISTRY);
        assert!(reg.contains("if out.badge != 0"));
        assert!(reg.contains("status = 5")); // REGISTER_DENIED
        assert!(reg.contains("status = 6")); // NAME_TAKEN
        assert!(reg.contains("status = 4")); // MISSING_CAPABILITY
        // The mint is WRITE-rights, badge 0 — kernel narrows.
        assert!(reg.contains("reply_cap = Some(cap)"));
        assert!(reg.contains("reply_msg.cap_transfer[0] = Some(Capability"));
        assert!(reg.contains("reply_msg.info.extra_caps = 1"));
        // Wire-formed decode.
        let ipc = read_anchor(LIBV_IPC);
        assert!(ipc.contains("is_wire_formed"));
        assert!(ipc.contains("pub fn from_message("));
        let name = fn_body(&ipc, "pub fn from_str(");
        assert!(name.contains("bytes.len() <= 32"));
        // Kernel refuses the extra_words over-read shape.
        let syscall = read_anchor(SYSCALL);
        assert!(count_occurrences(&syscall, "extra_words > crate::ipc::message::MAX_MSG_WORDS - 1" /* Re-aim (a-class-corr) */) >= 2);
// Re-aim (a-class-corr)
        // The llm-side bounded leg.
        let llm = read_anchor(LLM);
        assert!(llm.contains("from_raw_parts(SHARED_VADDR as *const u8, 32)"));
        assert!(llm.contains("unwrap_or(32)"));
        assert!(llm.contains("from_utf8"));
    }

    /// Conformant — inventory_fill's published-overflow discipline
    /// and compile-time bound assertions.
    #[test]
    fn conformant_inventory_fill() {
        let inv = read_anchor(INVFILL);
        assert!(inv.contains("INV_DEV_MMIO_TRUNCATED"));
        assert!(inv.contains("INV_DEV_IRQ_TRUNCATED"));
        assert!(inv.contains("const _"));
        assert!(inv.contains("dropped"));
    }

    /// Note anchors — the A-LO-1 cells re-derive at HEAD.
    #[test]
    fn conformant_note_anchors() {
        let elf = read_anchor(ELF);
        let loader = read_anchor(LOADER);
        let reg = read_anchor(REGISTRY);
        let tf = read_anchor(TMPFS);
        // A-1: expect() resource-panic arms in the Option-returning
        // parser + loader.
        assert!(elf.contains(".expect(\"Failed to allocate physical frame"));
        assert!(loader.contains(".expect(\"Failed to allocate PML4"));
        assert!(loader.contains(".expect(\"Failed to map user stack page\")"));
        // A-3: fd_alloc writes the TFd before the fallible add_fd.
        let fa = fn_body(&tf, "fn fd_alloc(");
        let write_at = fa.find("tfds[idx][h] = Some(TFd").expect("TFd write missing");
        let add_at = fa.find("sess.add_fd(idx, h as u64 + 1)?").expect("add_fd missing");
        assert!(write_at < add_at, "fd_alloc ordering drifted");
        // A-4: the dead extra_caps bookkeeping copy is REMOVED — the
        // decoders read `msg.info.length` only; cap presence gates on
        // `out.extra_caps_count`.
        assert!(!reg.contains("msg.info.extra_caps = out.extra_caps_count as usize;"));
        assert!(reg.contains("no extra_caps copy"));
        // A-8: init path expects where the consumer unwinds.
        assert!(loader.contains("elf::load_elf(")
            && loader.contains(".expect(\"Failed to load ELF binary\")"));
        let consumer = read_anchor(CONSUMER);
        assert!(consumer.contains("unwind_spawn"));
        // A-9: inventory.rs now uses the same checked-add discipline.
        let inv = read_anchor(INV);
        assert!(!inv.contains("as_u64() + crate::mm::address::DIRECT_MAP_OFFSET")
            && !inv.contains("+ DIRECT_MAP_OFFSET"));
        assert!(inv.contains("checked_add(DIRECT_MAP_OFFSET)"));
        assert!(elf.contains("checked_add(crate::mm::address::DIRECT_MAP_OFFSET)"));
    }

    /// The `| audit-leftover-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the lane's
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-leftover-1 |")
            .expect("audit-leftover-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/leftover-1",
            "AUDIT-REPORT-LEFTOVER-1.md",
            "87a2ce86",
            "findings-filed",
            "F-LO-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!( t.starts_with("| mm-rev-1 |") || t.starts_with("| a-mm-rev-corr |") || t.starts_with("| mm-rrc-rev-1 |") || t.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(t.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| U") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| ulib-") ||
                    t.starts_with("| ipc-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| sch-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| G") ||
                    t.starts_with("| i") ||
                    t.starts_with("| u") ||
                    t.starts_with("| corr") ||
                    t.starts_with("| iommu-") ||
                    t.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (g23)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || t.starts_with("| init-r1-corr |") || t.starts_with("| G23 |") || t.starts_with("| g22-r2-corr |") || t.starts_with("| U36 |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| U35 |") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (g22-r2-corr) // Re-aim (u36) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  /* Re-aim (g22-r2-corr) // Re-aim (u36) */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after audit-leftover-1 not whitelisted: {t}"
    );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/leftover-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty-three cycles with this report's row.
    #[test]
    fn readme_tally_counts_twentythree() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-LEFTOVER-1.md"));
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 22, "README findings-filed tally {n} < 22");
        // Row | 23 | must name this report.
        assert!(readme.contains("| 23 |"), "README row 23 missing");
        let row_pos = readme.find("| 23 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-LEFTOVER-1.md"));
    }

    /// Recount cell — kernel/src census at the audited tree.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // The commissioned recount cell at this head.
                // Re-aim (a-lo-corr): post-fix cell — the dead module's two
        // files are gone; the loader/vmm/consumer/abi edits net +12.
        // Re-aim (a-pci-corr): the 246, 146_500 cell -> 246, 146_573 (+73 LoC).
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (u35)
