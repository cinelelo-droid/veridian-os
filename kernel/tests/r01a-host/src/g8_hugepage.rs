//! Track G8 (ai/g8-hugepage): hugepage grant frames — the CDT bound
//! ruling landed. The assistant's `mem_grant` provisions its declared
//! region as 2 MiB frame caps wherever the window and the ADR-0005
//! pool allow (1 CDT node per 2 MiB → the 96 MiB grant is 48 frame
//! nodes + stores, where the 4 KiB-granularity grant died verbatim at
//! page 1783 under `MAX_CDT_NODES`=2048). Head/tail residue and spans
//! the pool cannot serve at 2 MiB stay 4 KiB — `MAX_CDT_NODES` is NOT
//! raised (the ruling pays node-cost only where the region is large,
//! not for every domain).
//!
//! Pins: the retype/mint surface ({12,21} gates), the VMM huge-leaf
//! map/unmap/destroy shape, the loader's mixed-granularity loop
//! (object-counted store indexing, cursor-preserving huge probe,
//! journal CDT delta), the spec's declared 96 MiB grant, and the
//! mirror-math for the mixed-granularity plan + node accounting.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::syscall_abi::{AGENT_MEM_POOL_BYTES, ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES};

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const KERNEL_MOD: &str = "kernel/src/syscall/mod.rs";
    const KERNEL_VMM: &str = "kernel/src/mm/vmm.rs";
    const KERNEL_SPACE: &str = "kernel/src/cap/space.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_RUNTIME: &str = "init/src/runtime.rs";
    const ASSISTANT_SRC: &str = "assistant/src/main.rs";
    const G7_RUNNER: &str = "tools/run-g7-instruct-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    fn body(src: &str, signature: &str) -> String {
        let rest = &src[src.find(signature).expect("function missing")..];
        let start = rest.find('{').expect("function body missing");
        let mut depth = 0;
        for (index, byte) in rest.bytes().enumerate().skip(start) {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return rest[start..=index].to_string();
                    }
                }
                _ => {}
            }
        }
        panic!("unterminated function body");
    }

    /// The 2 MiB frame granularity exists at both ABI layers and the
    /// retype validator admits exactly {12, 21} — nothing else. The
    /// IoMem arm stays 4 KiB-only.
    #[test]
    fn size_bits_surface() {
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("pubconstFRAME_2M_SIZE_BITS:u8=21"),
            "shared ABI: FRAME_2M_SIZE_BITS=21"
        );
        let abi = flat(&read_anchor(KERNEL_ABI));
        assert!(
            abi.contains("pub(crate)constFRAME_OBJECT_SIZE_BITS_2M:u8=21"),
            "kernel ABI: FRAME_OBJECT_SIZE_BITS_2M=21"
        );
        // The mint gate accepts exactly the two frame granularities.
        let space = flat(&read_anchor(KERNEL_SPACE));
        let frame_arm = between(&space, "CapType::Frame=>{", "CapType::IoMem=>{");
        for token in [
            "object_size_bits!=FRAME_OBJECT_SIZE_BITS_4K",
            "object_size_bits!=crate::syscall::FRAME_OBJECT_SIZE_BITS_2M",
            "size_bits12,21or30",
            "object_size_bits!=crate::syscall::FRAME_OBJECT_SIZE_BITS_1G", // Re-aim (w4-sharedframe-1gib): 1G class joins the Frame retype arm
        ] {
            assert!(
                frame_arm.contains(token),
                "retype Frame arm missing {token}"
            );
        }
        // The runtime mint verb exists and mints count=1 at size 21.
        let rt = flat(&read_anchor(INIT_RUNTIME));
        let mint = between(&rt, "fnretype_frame_2m_from_into(", "}");
        assert!(
            mint.contains("CAP_TYPE_FRAME") && mint.contains("FRAME_2M_SIZE_BITSasu64"),
            "retype_frame_2m_from_into mints Frame@21"
        );
    }

    /// The VMM surface: `map_huge_page` is a PD leaf write with the
    /// shared fail-closed shape (W^X panic, 2 MiB alignment on both
    /// addrs, PDE-absent refuse, edit lock + shootdown + rollback);
    /// `unmap_page_no_flush` clears huge leaves at both leaf levels;
    /// `destroy_vspace` skips cap-owned 2 MiB leaves instead of
    /// refusing them. Re-aim (w25-vmm-destroy): F-VMM-5 ruling — a
    /// huge leaf nobody owns counts deferred-leak, never a mid-walk
    /// `Err` (fail-closed, still walked past).
    #[test]
    fn vmm_huge_surface() {
        let vmm = flat(&read_anchor(KERNEL_VMM));
        let map = body(&vmm, "fnmap_huge_page(");
        for token in [
            "PageFlags::WRITABLE",
            "panic!",               // W^X
            "HUGE_PAGE_SIZE-1)!=0", // both addrs 2 MiB-aligned
            "InstallJournal::<2,0>::new()",
            "self.map_huge_install(virt,phys,flags,&mutjournal)",
            "self.rollback_install(&journal)",
            "flush_vspace_invalidations_batched",
            "unmap_page_no_flush_deferred(virt,&mutdeferred)",
            "deferred.retain_unproven_unminted(virt,&journal)",
        ] {
            assert!(map.contains(token), "map_huge_page missing {token}");
        }
        let install = body(&vmm, "fnmap_huge_install(");
        for token in [
            "self.alloc_table_journaled(journal,",
            "pte_present(pd.entries[pd_idx])",
            "Err(\"2MiBregionalreadymapped\")",
            "|PageFlags::HUGE_PAGE.0",
        ] {
            assert!(install.contains(token), "huge install missing {token}");
        }
        let allocation = body(&vmm, "fnalloc_table_journaled<");
        assert!(allocation.contains("self.alloc_zeroed_table()"));
        assert!(allocation.contains("journal.table(parent_phys,idx,old_entry,frame)"));
        // The shootdown happens under the page-table edit lock — same
        // discipline as map_page.
        let lock = map.find("PAGE_TABLE_EDIT_LOCK.lock()");
        let flush = map.find("flush_vspace_invalidations_batched");
        assert!(
            lock.is_some() && lock < flush,
            "edit lock orders the shootdown"
        );

        let wrapper = body(&vmm, "fnunmap_page_no_flush(");
        assert!(wrapper.contains("self.unmap_page_no_flush_deferred(virt,&mutdeferred)"));
        assert!(wrapper.contains("deferred.retain_unproven(virt)"));
        let unmap = body(&vmm, "fnunmap_page_no_flush_deferred(");
        for token in [
            "pte_huge(pdpt_entry)",
            "pdpt.entries[pdpt_idx]=0",
            "pte_huge(pd_entry)",
            "pd.entries[pd_idx]=0",
            "Some(PageTable::pte_addr(pd_entry))",
        ] {
            assert!(unmap.contains(token), "unmap_page_no_flush missing {token}");
        }

        let destroy = between(&vmm, "forpd_iin0..512usize", "forpt_iin0..512usize");
        assert_in_order(
            &destroy,
            &[
                "pt_entry&PTE_PS_BIT!=0",
                "cap_space.cap_owns_phys(leaf_phys)",
                // Re-aim (w25-vmm-destroy): the refuse arm is now a
                // deferred-leak count — the walk keeps going.
                "report.deferred_leaks+=1;",
            ],
        );
    }

    /// The three syscall gates: map + vspace-map admit {12,21} with the
    /// 2 MiB-alignment refuse and the `map_huge_page` dispatch; unmap
    /// admits {12,21}; protect stays 4 KiB-only (a huge frame's flags
    /// are fixed at map time).
    #[test]
    fn syscall_gates_mixed_granularity() {
        let src = read_anchor(KERNEL_MOD);
        let flat_src = flat(&src);
        // FRAME_MAP arm.
        let map = flat(&between(&src, "SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {"));
        for token in [
            "FRAME_OBJECT_SIZE_BITS_2M",
            "hugeframemapsonlyata2MiB-alignedwindow",
            "map_huge_page(user_vaddr,frame_obj.phys_base(),page_flags)",
        ] {
            assert!(map.contains(token), "SYS_FRAME_MAP missing {token}");
        }
        // FRAME_UNMAP arm.
        let unmap = flat(&between(
            &src,
            "SYS_FRAME_UNMAP => {",
            "SYS_FRAME_PROTECT => {",
        ));
        assert!(
            unmap.contains("FRAME_OBJECT_SIZE_BITS_2M"),
            "SYS_FRAME_UNMAP admits 2 MiB frames"
        );
        // FRAME_PROTECT stays 4 KiB-only — no 2M arm may appear in it.
        let protect = flat(&between(
            &src,
            "SYS_FRAME_PROTECT => {",
            "SYS_VSPACE_MAP_FRAME => {",
        ));
        assert!(
            protect.contains("size_bits()!=FRAME_OBJECT_SIZE_BITS_4K")
                && !protect.contains("FRAME_OBJECT_SIZE_BITS_2M"),
            "SYS_FRAME_PROTECT stays 4 KiB-only"
        );
        // VSPACE_MAP_FRAME arm.
        let vmap = flat(&between(
            &src,
            "SYS_VSPACE_MAP_FRAME => {",
            "SYS_IOPORT_ENABLE => {",
        ));
        for token in [
            "FRAME_OBJECT_SIZE_BITS_2M",
            "user_vaddr%(1u64<<FRAME_OBJECT_SIZE_BITS_2M)!=0",
            "is_address_in_usable_ram(frame_phys.as_u64(),1u64<<frame_obj.size_bits(),)",
            "map_huge_page(VirtAddr::new(user_vaddr),frame_phys,final_pte_flags)",
        ] {
            assert!(vmap.contains(token), "SYS_VSPACE_MAP_FRAME missing {token}");
        }
        // Sanity: the dispatch symbols exist exactly where expected.
        assert_eq!(flat_src.matches("map_huge_page(").count(), 2);
    }

    /// The loader's mixed-granularity plan, mirrored honestly: a page
    /// span mints the huge shape iff its vaddr is 2 MiB-aligned AND at
    /// least 512 pages remain; otherwise it mints 4 KiB. The store's
    /// slot index counts minted OBJECTS, and each radix-12 store is one
    /// more CDT node.
    #[test]
    fn mixed_granularity_mirror_math() {
        const HUGE_PAGES: u64 = 512;
        const HUGE_BYTES: u64 = HUGE_PAGES * 4096;
        /// Mirror of `provision_domain_grant`'s loop guard — returns
        /// (huge frames, small frames). `huge_ok` models the pool always
        /// serving the huge shape (the G8 fresh-pool truth).
        fn provision_plan(base: u64, pages: u64) -> (u64, u64) {
            let mut huge = 0u64;
            let mut small = 0u64;
            let mut p = 0u64;
            while p < pages {
                let page_vaddr = base + p * 4096;
                if page_vaddr % HUGE_BYTES == 0 && pages - p >= HUGE_PAGES {
                    huge += 1;
                    p += HUGE_PAGES;
                } else {
                    small += 1;
                    p += 1;
                }
            }
            (huge, small)
        }
        fn nodes(huge: u64, small: u64) -> u64 {
            let objects = huge + small;
            // One node per minted frame + one per radix-12 store CNode.
            objects + objects.div_ceil(4096)
        }

        // The declared 96 MiB grant at 0x6000_0000_0000: 48 huge frames,
        // no residue — 49 nodes where the 4 KiB plan needed 24576+6.
        let (h, s) = provision_plan(ASSISTANT_WEIGHT_BASE, 24576);
        assert_eq!((h, s), (48, 0));
        assert_eq!(nodes(h, s), 49);
        // The bound being retired: 24576 4 KiB frames + 6 stores =
        // 24582 nodes ≫ MAX_CDT_NODES — the page-1783 death. (G10:
        // written against the constant — it exceeds the arena at
        // every feasible level, so the 2 MiB ruling is permanent.)
        assert!(24576 + 6 > crate::cap::cdt::MAX_CDT_NODES);

        // 5 MiB aligned (the G7 fallback): 2 huge + 1 MiB tail.
        let (h, s) = provision_plan(ASSISTANT_WEIGHT_BASE, 1280);
        assert_eq!((h, s), (2, 256));
        assert_eq!(nodes(h, s), 259);

        // Sub-hugepage region: pure 4 KiB.
        let (h, s) = provision_plan(ASSISTANT_WEIGHT_BASE, 256);
        assert_eq!((h, s), (0, 256));
        assert_eq!(nodes(h, s), 257);

        // Unaligned base: 4 KiB head to the boundary, huge middle,
        // 4 KiB tail — the honest mixed-granularity case.
        let (h, s) = provision_plan(ASSISTANT_WEIGHT_BASE + 4096, 512 + 512);
        assert_eq!((h, s), (1, 512));
        assert_eq!(nodes(h, s), 514);

        // Boundary-exact 2 MiB: one huge, zero small.
        let (h, s) = provision_plan(ASSISTANT_WEIGHT_BASE, 512);
        assert_eq!((h, s), (1, 0));
    }

    /// The loader's G8 surface: the huge leg is probed only where the
    /// span and alignment allow it; a failed huge probe does NOT move
    /// the shared source cursor (the source still serves 4 KiB); the
    /// store index counts objects; the journal line records the CDT
    /// delta the report requires (`grant_pages`, `nodes`, split,
    /// `stores`).
    #[test]
    fn loader_mixed_provision_shape() {
        let loader = read_anchor(INIT_LOADER);
        let flat_loader = flat(&loader);
        for token in [
            "constGRANT_HUGE_PAGES:u64=512",
            "GRANT_HUGE_BYTES:u64=GRANT_HUGE_PAGES*4096",
            "fngrant_mint_huge(frame_slot:u64)->bool",
            "retype_frame_2m_from_into(",
            "AGENT_MEM_NEXT_SRC.load(Ordering::Relaxed)",
        ] {
            assert!(flat_loader.contains(token), "loader missing {token}");
        }
        // Cursor semantics: the store lands inside the success arm —
        // a failed huge probe leaves AGENT_MEM_NEXT_SRC untouched.
        let helper = flat(&between(
            &loader,
            "fn grant_mint_huge(frame_slot: u64) -> bool {",
            "fn provision_zeroed_region(",
        ));
        assert_in_order(
            &helper,
            &[
                "whilesrc_idx<veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len(){",
                "retype_frame_2m_from_into(",
                "!=u64::MAX",
                "AGENT_MEM_NEXT_SRC.store(src_idx,Ordering::Relaxed);",
                "returntrue;",
                "src_idx+=1;",
                "false",
            ],
        );
        // The helper's ONLY cursor store is the success arm — the
        // failure loop's `src_idx` never reaches the atomic.
        assert_eq!(helper.matches("AGENT_MEM_NEXT_SRC.store").count(), 1);

        // The grant loop: object-counted store indexing + the journal.
        let prov = flat(&between(
            &loader,
            "fn provision_domain_grant",
            "/// Revoke the first `upto` grant stores",
        ));
        assert_in_order(
            &prov,
            &[
                "letmutparked=0u64;",
                "letstore_idx=(parked>>12)asusize;",
                "letin_store=parked&4095;",
                "page_vaddr%GRANT_HUGE_BYTES==0",
                "grant_mint_huge(AGENT_MEM_GRANT_SLOT)",
                "retype_frame_4k_from_into(",
                "cnode_move(AGENT_MEM_GRANT_SLOT,store_slot,in_store)",
                "parked+=1;",
                "p+=span;",
                "grant_pages=",
                "nodes=",
                "huge=",
                "small=",
                "stores=",
            ],
        );
        // The journal's nodes are the real CDT delta: parked frames +
        // the radix-12 stores that hold them.
        assert!(prov.contains("parked+(parked+4095)/4096"));

        // provision_zeroed_region shares the huge leg (same guard, same
        // object-counted park index — the PROVISION_STORE band).
        let zr = flat(&between(
            &loader,
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
        ));
        for token in [
            "page_vaddr%GRANT_HUGE_BYTES==0",
            "grant_mint_huge(frame_slot)",
            "retype_frame_4k_from_into(",
            "cnode_move(frame_slot,store_slot,n)",
            "p+=span;",
        ] {
            assert!(
                zr.contains(token),
                "provision_zeroed_region missing {token}"
            );
        }
        // The huge zero scratch is a disjoint 2 MiB-aligned vaddr — the
        // 4 KiB scratch's PDE permanently hosts a PT, never a leaf.
        assert!(flat_loader.contains("SCRATCH_HUGE:u64=0x7000_0200_0000"));
        assert_eq!(0x7000_0200_0000u64 % (2 * 1024 * 1024), 0);
    }

    /// The spec's declared grant is the ruled 96 MiB — inside the
    /// ADR-0005 pool (288 MiB since w13-guest-oom; the grant no longer
    /// saturates the pool, only the budget it declared) — and the
    /// spec itself re-derives it from the shared consts (never a
    /// literal).
    #[test]
    fn declared_grant_is_pool_sized() {
        assert_eq!(ASSISTANT_WEIGHT_BYTES, 96 * 1024 * 1024);
        assert!(ASSISTANT_WEIGHT_BYTES <= AGENT_MEM_POOL_BYTES);
        assert_eq!(ASSISTANT_WEIGHT_BYTES % (2 * 1024 * 1024), 0);
        let src = flat(&read_anchor(INIT_LOADER));
        assert!(src.contains(
            "mem_grant:Some(DomainMemGrant{base:ASSISTANT_WEIGHT_BASE,bytes:ASSISTANT_WEIGHT_BYTES,})"
        ));
    }

    /// The G7 runner's pins moved with the restored grant and the
    /// instruct question.
    #[test]
    fn g7_runner_pins_updated() {
        let src = flat(&read_anchor(G7_RUNNER));
        for token in [
            "memorygrantprovisionedbytes=100663296",
            "WGT_GRANTbase=0000600000000000bytes=100663296",
            "T4iinstruct-promptbytes=72",
            "G7_MODEL_FILE",
            "SmolLM2-135M-Instruct",
            "bcc3af28",
        ] {
            assert!(src.contains(token), "g7 runner missing {token}");
        }
        assert!(
            !src.contains("bytes=5242880"),
            "the 5 MiB declared fallback is retired"
        );
    }

    /// The BPE carve layout prices `&'static [u8]` at 16 bytes (fat
    /// pointer), never 8 — the under-sized offsets put `idx_carve` and
    /// `rules_carve` inside the live token-ref table (G8 field finding:
    /// provider #PF at 0x100000000 = `idx[1]<<32` written over a fat
    /// ptr's low word).
    #[test]
    fn bpe_carve_layout_uses_fat_slice_offsets() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        for token in [
            "vocab*16+vocab*4+merges_n*16",
            "grant_slice(blob_end,vocab)",
            "grant_slice(blob_end+vocab*16,vocab)",
            "grant_slice(blob_end+vocab*20,merges_n)",
        ] {
            assert!(src.contains(token), "bpe carve layout missing {token}");
        }
        for stale in [
            "vocab*8+vocab*4+merges_n*16",
            "blob_end+vocab*8,vocab",
            "blob_end+vocab*12,merges_n",
        ] {
            assert!(!src.contains(stale), "stale 8B-slice carve offset {stale}");
        }
    }
}
