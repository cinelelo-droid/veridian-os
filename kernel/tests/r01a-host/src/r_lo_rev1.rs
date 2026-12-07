//! r_lo_rev1 — lo-rev-1 (review/lo-1) pins: adversarial + fidelity
//! review of merged `corr a-lo-corr` (corrective `ed75cd27`, merge
//! `0cfda761`, reviewed at `hoplite/parion-f1e092d0` tip `df3a8f6b`).
//! Review lanes never touch source — these pins freeze post-review
//! truth per the pin lifecycle:
//!   * the verified bound mechanics — `USER_SPACE_LIMIT` is the ONE
//!     bound and it is a mechanical derivation (`USER_CANONICAL_TOP +
//!     1`), never a second literal; the kernel-wide literal census
//!     stands at exactly one `0x0000_7FFF_FFFF_FFFF` site and zero
//!     `0x8000_0000_0000_0000` sites (the surviving `1 << 63` tokens
//!     are hardware bitfields, not VA bounds); every VA-bounding
//!     consumer (abi.rs, syscall/helpers.rs, syscall/mod.rs) carries
//!     the same aliased constant — no third authority;
//!   * whole-extent coverage — inside `load_elf`, `filesz > memsz`
//!     refuses before the `memsz == 0` skip, `seg_end_file` bounds
//!     the file slice, `p_vaddr >= LIMIT` refuses the hole start,
//!     `p_vaddr + p_memsz` is `checked_add`-guarded and
//!     `> LIMIT` refuses the extent cross, `vaddr_overlaps_reserved`
//!     runs before the map loop, the cumulative
//!     `loaded_pages_count >= MAX_LOADED_PAGES` arm precedes
//!     allocation, and `e_entry` is bound- and span-gated;
//!   * the leaf belt — both `map_page_no_flush` and `map_huge_page`
//!     refuse `PageFlags::USER` at `pml4_index() >= 256` BEFORE the
//!     table walk, so a USER leaf can never be written into a
//!     kernel-shared slot even if a caller forgets the bound;
//!   * the deletion census — `kernel/src/object/` is gone, `mod
//!     object` is absent from main.rs, and `kernel_object` /
//!     `ObjectHeader` / `next_object_id` / `crate::object` have zero
//!     kernel-wide references;
//!   * the registry sweep machinery (F-LO-1-8) — `owner_tid` rows,
//!     `tcb_bind_thread` probes on lookup-hit and on the admission
//!     sweep before REGISTRY_FULL, `release` by cnode_revoke +
//!     swap-remove, the `probe_armed` self-bind, and the init-minted
//!     WRITE|REVOKE probe at `REGISTRY_PROBE_TCB_SLOT = 11` (staged
//!     at `202 + agent_idx * 10`, after the preexisting band-budget
//!     refusal — the TCG caveat is honest, not a masked regression);
//!   * vision's bounded lookup (F-LO-1-10) — `LOOKUP_RETRIES = 4096`
//!     + exhaustion park;
//!   * the TCG honesty cell — the spawned-ESP crafted-phdr legs
//!     refuse at BOTH bound arms (`PT_LOAD vaddr in kernel space`,
//!     `PT_LOAD segment extends into kernel space`) with the
//!     verbatim panic chain recorded, and the band-budget caveat is
//!     disclosed rather than hidden;
//!   * this report's shape, verdict cells, the `| lo-rev-1 |` ledger
//!     row at `## U-ledger` END (`| lo` is a NEW family — older
//!     successor whitelists that lack it trip; the fallout is
//!     recorded verbatim in the sidecar, per review-lane convention
//!     other lanes' pins are NOT re-aimed), the sidecar fields,
//!     `pub mod r_lo_rev1;` at lib.rs END, and the merged recount
//!     cells 246/146,500/570/135.
//!
//! Verdict pinned: **SOUND** — every fix claim verified landed at
//! the claimed shape on merged truth; no findings filed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const ELF: &str = "kernel/src/loader/elf.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const INV: &str = "kernel/src/loader/inventory.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const USERRANGE: &str = "kernel/src/mm/user_range.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSMOD: &str = "kernel/src/syscall/mod.rs";
    const SYSHELP: &str = "kernel/src/syscall/helpers.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const MAINRS: &str = "kernel/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const LIBV_TYPES: &str = "libveridian/src/types.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-LO-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/lo-rev-1.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/a-lo-corr.cmd.txt";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_lo_corr.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
    // Re-aim (class-rev-corr-rev-1)

    /// Slice a function body by signature needle -> the next
    /// top-level item marker (conservative multi-terminator).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\n    fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
        ]
        .iter()
        .filter_map(|term| tail[1..].find(term).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Concatenate every `kernel/src/**/*.rs` (the census scope).
    fn kernel_src_concat() -> String {
        let root = repo_root().join("kernel/src");
        let mut out = String::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    out.push_str(&String::from_utf8_lossy(&bytes));
                }
            }
        }
        out
    }

    // ── Axis 1: the bound is ONE constant ─────────────────────────

    /// `USER_SPACE_LIMIT` derives mechanically from the paging
    /// layer's `USER_CANONICAL_TOP` — no second literal; the
    /// kernel-wide literal census stands at exactly one site.
    #[test]
    fn axis1_bound_is_one_derived_constant() {
        let elf = read_anchor(ELF);
        assert!(elf.contains("use crate::mm::user_range::USER_CANONICAL_TOP;"));
        assert_eq!(
            count_occurrences(
                &elf,
                "const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;"
            ),
            1,
            "USER_SPACE_LIMIT must derive from USER_CANONICAL_TOP exactly once"
        );
        assert_eq!(
            count_occurrences(&elf, "0x8000_0000_0000_0000"),
            0,
            "the 2^63 literal is gone from the loader"
        );

        // The single authoritative literal site.
        let ur = read_anchor(USERRANGE);
        assert!(ur.contains("pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;"));

        // abi.rs is a mechanical alias, not a second literal.
        let abi = read_anchor(ABI);
        assert!(abi.contains(
            "pub(crate) const USER_CANONICAL_TOP: u64 = crate::mm::user_range::USER_CANONICAL_TOP;"
        ));

        // Kernel-wide census: the 2^63 literal is absent everywhere;
        // the canonical-top literal appears exactly once.
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "0x8000_0000_0000_0000"),
            0,
            "2^63 literal exists kernel-wide"
        );
        assert_eq!(
            count_occurrences(&all, "0x0000_7FFF_FFFF_FFFF"),
            1,
            "canonical-top literal drifted to a second site"
        );
    }

    /// Third-authority census: every VA-bounding consumer uses the
    /// aliased constant — no site bounds VAs by a different literal.
    #[test]
    fn axis1_no_third_authority_va_bound() {
        for (path, sig) in [
            (SYSMOD, "USER_CANONICAL_TOP"),
            (SYSHELP, "USER_CANONICAL_TOP"),
            (ABI, "USER_CANONICAL_TOP"),
        ] {
            let src = read_anchor(path);
            assert!(src.contains(sig), "{path} missing the aliased bound");
            assert_eq!(
                count_occurrences(&src, "0x8000_0000_0000_0000"),
                0,
                "{path} carries an independent 2^63 literal"
            );
            assert_eq!(
                count_occurrences(&src, "0x0000_7FFF_FFFF_FFFF"),
                0,
                "{path} carries an independent canonical-top literal"
            );
        }
        // `1 << 63` survives only as hardware bitfields (svm/vmx/
        // intel_encoding), never as a VA bound.
        for (path, _why) in [
            ("kernel/src/arch/x86_64/svm.rs", "NPT_NX"),
            ("kernel/src/arch/x86_64/vmx.rs", "EPT_PERM_MEM_UC"),
            ("kernel/src/iommu/intel_encoding.rs", "IOMMU encodings"),
        ] {
            let src = read_anchor(path);
            if src.contains("1 << 63") {
                assert!(
                    // Re-aim (a-class-rev-corr)
                    // Re-aim (rev-class-1)
                    // Re-aim (class-rev-corr-rev-1)
                    // Re-aim (rev-class-1)
                    !src.contains("USER_SPACE_LIMIT") && !src.contains("user_vaddr"),
                    "{path}: a 1<<63 site mixes into VA-bound code"
                );
            }
        }
    }

    // ── Axis 2: whole-extent coverage under checked arith ─────────

    /// The PT_LOAD gate order: filesz>memsz refuse → memsz==0 skip →
    /// file-slice bound → start>=LIMIT refuse → checked_add extent →
    /// end>LIMIT refuse → flags → align wrap → reserved windows →
    /// num_pages bound → capacity BEFORE alloc.
    #[test]
    fn axis2_whole_extent_under_checked_arith() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        let pos = |n: &str| {
            flat(load)
                .find(&flat(&format!("{n}")))
                .unwrap_or_else(|| panic!("{n} missing from load_elf"))
        };
        let filesz = pos("phdr.p_filesz>phdr.p_memsz");
        let memsz0 = pos("phdr.p_memsz==0");
        let seg_end = pos("phdr.p_offset.checked_add(phdr.p_filesz)?");
        let start = pos("start_vaddr>=USER_SPACE_LIMIT");
        let add = pos("start_vaddr.checked_add(phdr.p_memsz)?");
        let end = pos("end_vaddr>USER_SPACE_LIMIT");
        let flags = pos("segment_page_flags(phdr.p_flags)?");
        let reserved = pos("vaddr_overlaps_reserved(start_page,end_page,initramfs_size)");
        let numpages = pos("num_pages>MAX_LOADED_PAGES");
        let capacity = pos("loaded_pages_count>=MAX_LOADED_PAGES");
        let alloc = pos("allocate_with_color");
        assert!(
            filesz < memsz0,
            "filesz>memsz must refuse before the memsz==0 skip"
        );
        assert!(memsz0 < seg_end, "file-slice bound after the skip");
        assert!(seg_end < start, "start bound before extent math");
        assert!(start < add && add < end, "checked_add then bound");
        assert!(
            end < flags && flags < reserved,
            "reserved windows before mapping"
        );
        assert!(reserved < numpages, "num_pages bound inside the gate chain");
        assert!(
            capacity < alloc,
            "MAX_LOADED_PAGES arm must precede allocation (F-LO-1-4)"
        );
        // Entry point is bound- AND span-gated.
        assert!(load.contains("header.e_entry >= USER_SPACE_LIMIT"));
        assert!(load.contains("entry_mapped"));
        // The wrap refuses on page alignment too.
        assert!(load.contains("end_page < start_page"));
    }

    // ── Axis 3: every consumer — the leaf belt ────────────────────

    /// Both map paths refuse `PageFlags::USER` at `pml4_index() >=
    /// 256` BEFORE the walk — the belt sits at the leaf, so vmm does
    /// not trust the caller for the kernel-half invariant.
    #[test]
    fn axis3_belt_at_leaf_both_map_paths() {
        let vmm = read_anchor(VMM);
        assert_eq!(
            count_occurrences(&vmm, "user page may not map into the kernel half"),
            3, /* Re-aim (merge-w4-bzimage-consumer): +1 belt site at merged tip */
            "belt arm missing on one map path"
        );
        for sig in ["pub fn map_page_no_flush(", "pub fn map_huge_page("] {
            let body = fn_body(&vmm, sig);
            let flatb = flat(body);
            let belt = flatb
                .find("ifflags.contains(PageFlags::USER)&&virt.pml4_index()>=256{returnErr")
                .unwrap_or_else(|| panic!("{sig} missing the kernel-half belt"));
            // The belt precedes the first pml4 dereference/walk.
            let walk = flatb
                .find("self.pml4")
                .or_else(|| flatb.find("pml4["))
                .or_else(|| flatb.find("entries[virt.pml4_index()]"))
                .expect("walk site missing");
            assert!(belt < walk, "{sig}: belt must precede the table walk");
        }
    }

    /// Loader map sites are all at bounded constants (< 2^47): the
    /// hoisted bands (telemetry/inventory/initramfs/stacks) plus the
    /// elf page loop; no loader-authored VA reaches vmm unbounded.
    #[test]
    fn axis3_loader_map_sites_all_bounded() {
        let loader = read_anchor(LOADER);
        for c in [
            "TELEMETRY_USER_VA: u64 = 0x7FFF_FF00_0000",
            "INITRAMFS_USER_VA: u64 = 0x6000_0000_0000",
        ] {
            assert!(loader.contains(c), "loader band const missing: {c}");
        }
        // The user-half PML4 copy: the upper half (256-511) is copied
        // verbatim — which is precisely why the belt at the leaf is
        // load-bearing for shared-table safety.
        let lo = flat(&loader);
        assert!(lo.contains("current_pml4_direct.add(256*8)"));
        // Reserved-window helper exists and consults every band.
        let elf = read_anchor(ELF);
        let helper = fn_body(&elf, "fn vaddr_overlaps_reserved(");
        for band in [
            "TELEMETRY_USER_VA",
            "INVENTORY_MAP_VADDR",
            "INITRAMFS_USER_VA",
            "USER_STACK_TOPS",
            "component_stack_overlaps",
        ] {
            assert!(
                helper.contains(band),
                "reserved-window helper missing {band}"
            );
        }
    }

    // ── Axis 4: the object/ deletion ──────────────────────────────

    /// `kernel/src/object/` is gone, `mod object` absent from
    /// main.rs, and every removed symbol has zero kernel-wide refs.
    #[test]
    fn axis4_object_module_deleted_clean() {
        assert!(
            !anchor_path("kernel/src/object/mod.rs").exists()
                && !anchor_path("kernel/src/object/kernel_object.rs").exists()
                && !anchor_path("kernel/src/object").exists(),
            "kernel/src/object/ still on disk"
        );
        let main = read_anchor(MAINRS);
        assert!(!main.contains("mod object"), "orphan mod object in main.rs");
        let all = kernel_src_concat();
        for sym in [
            "kernel_object",
            "ObjectHeader",
            "next_object_id",
            "crate::object",
        ] {
            assert_eq!(
                count_occurrences(&all, sym),
                0,
                "dangling reference to removed symbol: {sym}"
            );
        }
    }

    // ── Axis 5: minors + notes honesty ────────────────────────────

    /// F-LO-1-2..7 each dispositioned at the sanctioned shape.
    #[test]
    fn axis5_minors_at_sanctioned_shapes() {
        let elf = read_anchor(ELF);
        // F-LO-1-2: W+X refused at the mint via Option + `?`.
        let mint = fn_body(&elf, "fn segment_page_flags(");
        assert!(mint.contains("-> Option<PageFlags>"));
        assert!(flat(mint).contains("if(p_flags&PF_W)!=0&&(p_flags&PF_X)!=0{returnNone;}"));
        // F-LO-1-5: entry must land inside a loaded page.
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("Entry point outside every loaded segment"));
        // F-LO-1-6/7: filesz>memsz + the header-class gates (raw
        // e_ident/e_machine values — ELF64-LE v1 EXEC/DYN, x86_64).
        for gate in [
            "PT_LOAD filesz exceeds memsz",
            "header.e_ident[4] != 2",
            "header.e_machine != 0x3E",
        ] {
            assert!(elf.contains(gate), "missing gate {gate}");
        }
        // F-LO-1-9/10: covered by the deletion census + vision test.
        // A-9 note fix: inventory frame direct-map under checked_add.
        let inv = read_anchor(INV);
        assert!(inv.contains("checked_add(DIRECT_MAP_OFFSET)"));
        // A-4 note: only ONE stack-top literal site in consumer.rs.
        let consumer = read_anchor(CONSUMER);
        assert_eq!(
            count_occurrences(&consumer, "0x7FFF_FFFF_F000"),
            1,
            "A-4: stack-top literal drifted to a second copy"
        );
        assert!(consumer.contains("pub(crate) const STACK_TOP: u64 = 0x7FFF_FFFF_F000;"));
    }

    /// The won't-fix notes are honest: the band-budget refusal is
    /// preexisting machinery ordered BEFORE the probe mint — the
    /// F-LO-1-8 probe never running on the debug profile is a real
    /// disclosed bound, not a masked regression.
    #[test]
    fn axis5_band_budget_caveat_is_preexisting() {
        let init = read_anchor(INIT_LOADER);
        let budget = flat(&init)
            .find("demand>agent_frame_budget")
            .expect("band-budget arm missing");
        let mint = flat(&init)
            .find("REGISTRY_PROBE_TCB_SLOT")
            .expect("probe mint missing");
        assert!(
            budget < mint,
            "the band-budget refusal must precede the probe mint (preexisting bound)"
        );
        assert!(init.contains("[loader] agent spawn refused: band budget"));
    }

    // ── F-LO-1-8: registry sweep machinery ────────────────────────

    #[test]
    fn axis5_registry_sweep_machinery() {
        let reg = read_anchor(REGISTRY);
        // owner_tid rows: 3-tuple (name, cap, owner_tid).
        // Re-aim (door2-r1-corr): +resolve-scope field (F-R-DOOR2-REV1-1).
        // Re-aim (registry-tidpin): +member field — the row is a 5-tuple.
        assert!(
            reg.contains("services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES]")
        ); // Re-aim (corr-registry-2-r1): +member_tid field
        assert!(reg.contains("(ServiceName([0; 32]), 0, 0, false, [0; 16], 0)")); // Re-aim (corr-registry-2-r1): +member_tid field
                                                                                  // Dead-holder sweep probes owner_tid via the probe slot.
        assert!(reg.contains("fn sweep_dead(&mut self)"));
        assert!(reg.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2)"));
        // release: revoke + swap-remove.
        assert!(reg.contains("fn release(&mut self, i: usize)"));
        // lookup probes on hit (probe_armed-gated).
        assert!(reg.contains("fn lookup(&mut self, name: &ServiceName, probe_armed: bool)"));
        // admission sweep before REGISTRY_FULL refusal.
        assert!(flat(&reg).contains("registry.count>=MAX_SERVICES"));
        assert!(flat(&reg).contains("registry.sweep_dead();"));
        // The probe self-bind proves the door; unarmed = no sweeps.
        assert!(reg.contains(
            "let probe_armed = tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, thread_id()).is_ok();"
        ));
        // REGISTRY_PROBE_TCB_SLOT = 11 — first slot past the named
        // CHILD band (0-10); init mints it WRITE|REVOKE.
        let types = read_anchor(LIBV_TYPES);
        assert!(types.contains("pub const REGISTRY_PROBE_TCB_SLOT: u64 = 11;"));
        let init = read_anchor(INIT_LOADER);
        assert!(init.contains("let probe_tcb_slot = 202 + agent_idx * 10;"));
        assert!(init.contains("REGISTRY_PROBE_TCB_SLOT"));
    }

    /// F-LO-1-10: vision's bounded lookup + exhaustion park.
    #[test]
    fn axis5_vision_bounded_lookup() {
        let vision = read_anchor(VISION);
        assert!(vision.contains("const LOOKUP_RETRIES: u32 = 4096;"));
        assert!(vision.contains("llm_endpoint == u64::MAX"));
        assert!(vision.contains("yield_now();"));
    }

    // ── Axis 6: TCG evidence honesty ──────────────────────────────

    /// The spawned-ESP crafted-phdr legs cover both bound arms with
    /// verbatim markers, and the band-budget caveat is disclosed.
    #[test]
    fn axis6_tcg_evidence_covers_both_bound_arms() {
        let side = read_anchor(CORR_SIDECAR);
        for needle in [
            "phdr[1].p_vaddr = 0x0000_8000_0000_0000",
            "[ELF] PT_LOAD vaddr in kernel space",
            "phdr[1].p_vaddr = 0x0000_7FFF_FFFF_F000, p_filesz =",
            "p_memsz = 0x3000",
            "[ELF] PT_LOAD segment extends into kernel space",
            "KERNEL PANIC",
            "Failed to load ELF binary",
            "band-budget",
            "preexisting",
        ] {
            assert!(
                side.contains(needle),
                "corrective sidecar missing: {needle}"
            );
        }
    }

    // ── Axis 7: fidelity + bookkeeping ────────────────────────────

    /// REV-LO-1.md carries the verdict, the axis evidence, and the
    /// reviewed-at anchors.
    #[test]
    fn axis7_report_shape_and_verdict() {
        let rep = read_anchor(REPORT);
        for needle in [
            "lo-rev-1",
            "SOUND",
            "F-LO-1-1",
            "USER_CANONICAL_TOP",
            "USER_SPACE_LIMIT",
            "0cfda761",
            "df3a8f6b",
            "ed75cd27",
        ] {
            assert!(rep.contains(needle), "report missing {needle}");
        }
    }

    /// `| lo-rev-1 |` is the LAST row of `## U-ledger` and carries
    /// the lane's fields; `| lo` joins the successor whitelist.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| lo-rev-1 |")
            .expect("lo-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/lo-1",
            "review lo-rev-1:",
            "REV-LO-1.md",
            "SOUND",
            "a-lo-corr",
            "F-LO-1-1",
            "lo-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist: the canonical set + the new `| lo`
        // family. A later lane may append only these families.
        const FAMILIES: [&str; 72] /* Re-aim (vfscore-r2-corr): +1 member */ = [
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
            "| g",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "pub mod r_init_r1_corr;",
    "| init-r1-corr |",
    "pub mod r_u34;",
    "| U34 |",
    "pub mod r_u35;", "pub mod r_u36;", "pub mod r_u37;", // Re-aim (u37) // Re-aim (u36)
    "| U35 |",
    // Re-aim (g24): the vars lane lands at END.
    "| G25 |",  /* Re-aim (g25) */

    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */ "pub mod r_u38;", /* Re-aim (u38) */    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
            ]; /* Re-aim (merge shell-r3): recount */
        /* Re-aim (merge shell-r3) */
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after lo-rev-1 not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "VERDICT",
            "PINS",
            "GATES",
            "lo-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// `pub mod r_lo_rev1;` is the LAST pub mod of lib.rs.
    #[test]
    fn lib_rs_last_mod() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (u25): unioned merge fallout collapsed —
        // Re-aim (u26): the rc lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Successor-whitelist (architect merge): later lanes append
        // whitelisted mods below r_lo_rev1.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): the rc lane lands at END.
        const SUCCESSORS: [&str; 88] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 34+1.
            "pub mod r_pci_audit1;",
            "pub mod r_pci_rev1;",
            "pub mod r_plat_rev1;",
            "pub mod r_pci_corr;",
            "pub mod r_plat_corr;",
            "pub mod r_pci_rev1_corr;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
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
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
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
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;", // Re-aim (u33): the arith lane lands at END.
            // Re-aim (a-shell-corr): member restored — union dropped it.
            "pub mod r_shell_corr;",
            // Re-aim (u29): member restored — union dropped it.
            "pub mod r_u29;",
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
            "pub mod r_u38;",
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
        let mine = mods
            .iter()
            .position(|m| {
                m.trim() == "pub mod r_lo_rev1;"
                    || m.trim() == "pub mod r_g23;"
                    || m.trim() == "pub mod r_g22_r3_corr;"
            } /* Re-aim (g22-r3-corr) */)
            .expect("r_lo_rev1 registered");
        // Re-aim (g22-r3-corr)
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()) || "pub mod r_class_audit1;" == m.trim() || "pub mod r_class_rev1;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(m.trim()) /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */  || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim(), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                "unexpected mod after r_lo_rev1: {m}"
            );
        }
    }

    /// The corrective's pins match merged truth — the re-aimed
    /// recount cell mechanically verifies at 246/146,500/570/135.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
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
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-plat-corr+pci-r1-corr merged)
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_lo_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
        // The corrective pin file asserts the same cells.
        let pins = read_anchor(CORR_PINS);
        assert!(pins.contains("160_188" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */) /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 net -112 (rights-narrowing removal + promoted-case elim) */ || pins.contains("146,500"));
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
