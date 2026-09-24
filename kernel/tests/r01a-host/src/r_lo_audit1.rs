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
    const OBJ: &str = "kernel/src/object/kernel_object.rs";
    const OBJMOD: &str = "kernel/src/object/mod.rs";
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
            (ELF, 306usize),
            (LOADER, 241),
            (INV, 67),
            (INVFILL, 143),
            (OBJ, 148),
            (OBJMOD, 5),
            (TMPFS, 660),
            (VISION, 113),
            (REGISTRY, 215),
        ] {
            assert_eq!(
                read_anchor(path).lines().count(),
                loc,
                "{} LoC drift",
                path
            );
        }
        // loader bounds constants.
        let elf = read_anchor(ELF);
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

    /// F-LO-1-1 — `USER_SPACE_LIMIT` is 2^63: the non-canonical hole
    /// aliases the kernel-half PML4 slots the new vspace shares; the
    /// walk writes into kernel-shared tables unconditionally. Pin the
    /// buggy shape, not the fix — audit lane does not fix.
    #[test]
    fn f_lo_1_1_user_space_limit_aliases_kernel_half() {
        let elf = read_anchor(ELF);
        // The wrong constant at both check sites.
        assert_eq!(
            count_occurrences(&elf, "const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000"),
            2,
            "USER_SPACE_LIMIT const drift"
        );
        assert!(elf.contains("start_vaddr >= USER_SPACE_LIMIT"));
        assert!(elf.contains("end_vaddr > USER_SPACE_LIMIT"));
        assert!(elf.contains("header.e_entry >= USER_SPACE_LIMIT"));
        // The non-canonical hole arithmetic: 2^47 passes the check
        // and selects PML4 index 256 — the kernel-half band.
        let hole_va: u64 = 0x0000_8000_0000_0000;
        let limit: u64 = 0x8000_0000_0000_0000;
        assert!(hole_va < limit, "2^47 is refused today");
        assert_eq!((hole_va >> 39) & 0x1FF, 256, "hole aliases kernel half");
        // The copy that shares the kernel's upper-half tables.
        let loader = read_anchor(LOADER);
        assert!(loader.contains("Copy the top half of the PML4 (entries 256-511)"));
        assert!(loader.contains("add(256 * 8)"));
        // The walk: present upper-half entries are walked into shared
        // tables; a shared huge PD entry is split; the final PTE write
        // is unconditional (no occupancy check).
        let vmm = read_anchor(VMM);
        let body = fn_body(&vmm, "pub fn map_page_no_flush(");
        assert!(body.contains("PageTable::pte_present(pml4.entries[pml4_idx])"));
        assert!(body.contains("PageTable::pte_huge(pd.entries[pd_idx])"));
        assert!(body.contains("Split 2 MiB huge page into 512"));
        assert!(flat(body).contains("pt.entries[pt_idx]=(phys.as_u64()&PTE_ADDR_MASK)|flags.bits();"));
        // Between resolving the PT and writing the PTE there is no
        // occupancy check — the write is unconditional (the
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
    }

    /// F-LO-1-2 — `segment_page_flags` mints WRITABLE+executable for
    /// `PF_W|PF_X`; the first-map arm feeds it to `map_page`'s W^X
    /// `panic!` — `merge_page_flags` refuses the same shape via
    /// `Option` but is consulted only on the dedup path.
    #[test]
    fn f_lo_1_2_rwx_segment_reaches_panic() {
        let elf = read_anchor(ELF);
        let mint = fn_body(&elf, "fn segment_page_flags(");
        assert!(flat(mint).contains("if(p_flags&PF_W)!=0{flags=flags.union(PageFlags::WRITABLE);}"));
        assert!(flat(mint).contains("if(p_flags&PF_X)==0{flags=flags.union(PageFlags::NO_EXECUTE);}"));
        // The refusal exists — on the merge path only.
        let merge = fn_body(&elf, "fn merge_page_flags(");
        assert!(merge.contains("writable && executable"));
        assert!(flat(merge).contains("returnNone;"));
        // The first-map arm feeds seg_flags straight into map_page.
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("let seg_flags = segment_page_flags(phdr.p_flags);"));
        assert!(load.contains(".expect(\"Failed to map ELF segment page\")"));
        // The panic arm.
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
        let load_at = loader
            .find("elf::load_elf(elf_data, pml4_frame, cache_color)")
            .expect("load_elf call missing");
        let telem_at = loader.find("telemetry_user_va").expect("telemetry arm missing");
        assert!(load_at < telem_at, "map order drifted — ELF maps first");
        // The consumer's stack-first order + reserved band.
        let consumer = read_anchor(CONSUMER);
        assert!(consumer.contains("const STACK_TOP: u64 = 0x7FFF_FFFF_F000"));
        // inventory reserved VA.
        assert!(read_anchor(SHAREDINV).contains("INVENTORY_MAP_VADDR: u64 = 0x0000_7FFF_FE00_0000"));
        // The sibling refusal — the shape exists unconverted.
        let vmm = read_anchor(VMM);
        let huge = fn_body(&vmm, "pub fn map_huge_page(");
        assert!(huge.contains("already mapped"));
    }

    /// F-LO-1-4 — the cumulative `MAX_LOADED_PAGES` arm fires after
    /// allocate + zero + map.
    #[test]
    fn f_lo_1_4_capacity_check_after_side_effects() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        let alloc_at = load
            .find("allocate_with_color")
            .expect("PMM alloc missing");
        let map_at = load
            .find("expect(\"Failed to map ELF segment page\")")
            .expect("map arm missing");
        let cap_at = load
            .find("loaded_pages_count >= MAX_LOADED_PAGES")
            .expect("capacity arm missing");
        assert!(alloc_at < map_at && map_at < cap_at,
            "capacity arm ordering drifted");
        // The per-segment bound exists (it is not the cumulative one).
        assert!(load.contains("num_pages > MAX_LOADED_PAGES"));
    }

    /// F-LO-1-5..7 — the strictness nits: `e_entry` never checked
    /// against the loaded span set; `p_memsz < p_filesz` accepted;
    /// EI_CLASS/EI_DATA/e_type/e_version never read.
    #[test]
    fn f_lo_1_5_to_7_strictness_nits() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        // F-5: entry checked vs the limit, returned raw — never
        // compared to `loaded_pages`/segment ranges.
        assert!(load.contains("if header.e_entry >= USER_SPACE_LIMIT"));
        assert!(load.contains("Some(header.e_entry)"));
        assert!(
            !load.contains("loaded_pages.iter().any"),
            "e_entry span check appeared"
        );
        // F-6: no filesz-vs-memsz comparison anywhere.
        assert!(load.contains("phdr.p_memsz"));
        assert!(load.contains("phdr.p_filesz"));
        assert!(
            !load.contains("p_filesz > phdr.p_memsz")
                && !load.contains("p_memsz < phdr.p_filesz")
                && !load.contains("filesz > phdr.p_memsz"),
            "memsz/filesz refusal appeared"
        );
        // F-7: the header class fields are declared but never read —
        // each name occurs exactly once (the struct declaration).
        for field in ["e_type", "e_version", "e_ehsize", "e_shoff", "e_shentsize", "e_shnum"] {
            assert_eq!(
                count_occurrences(&elf, field),
                1,
                "{} now consulted — pin re-aim needed",
                field
            );
        }
        assert!(!elf.contains("e_ident[4]") && !elf.contains("e_ident[5]")
            && !elf.contains("e_ident[6]"));
    }

    /// F-LO-1-8 — the registry is append-only: no delete/unregister
    /// op, no liveness sweep, no generation; the keep-copy pins the
    /// deposited endpoint alive.
    #[test]
    fn f_lo_1_8_registry_append_only_no_sweep() {
        let reg = read_anchor(REGISTRY);
        let register = fn_body(&reg, "fn register(");
        assert!(register.contains("count >= MAX_SERVICES"));
        assert!(flat(register).contains("self.services[self.count]=(name,cap);"));
        let lookup = fn_body(&reg, "fn lookup(");
        assert!(lookup.contains("for i in 0..self.count"));
        // Absent disciplines: no delete/unregister/sweep/generation.
        for absent in ["unregister", "tcb_bind_thread", "generation"] {
            assert!(
                !reg.contains(absent),
                "registry gained {} — pin re-aim needed",
                absent
            );
        }
        assert!(!reg.contains("fn delete") && !reg.contains("fn release"));
        // The kept-deposit hygiene pins the stale copy alive.
        let body = fn_body(&reg, "fn _start(");
        assert!(body.contains("let kept = msg.words[0] == OP_REGISTER && status == 0;"));
        assert!(body.contains("cnode_revoke(out.cap_slots[i as usize])"));
        // Callers block forever — no deadline on ipc_call/ipc_receive.
        let sys = read_anchor(LIBV_SYS);
        assert!(count_occurrences(&sys, "inout(\"r15\") 0u64") >= 5);
    }

    /// F-LO-1-9 — `kernel/src/object/` is a dead shadow module: every
    /// item `#[allow(dead_code)]`, zero references outside the module,
    /// live equivalents elsewhere.
    #[test]
    fn f_lo_1_9_dead_shadow_module() {
        let obj = read_anchor(OBJ);
        let objmod = read_anchor(OBJMOD);
        assert!(objmod.contains("pub mod kernel_object;"));
        assert!(obj.contains("exclusively through capabilities"));
        // Every item is dead-allowed — the shadow vocabulary.
        assert!(count_occurrences(&obj, "#[allow(dead_code)]") >= 11);
        for shadow in ["pub struct Endpoint", "pub struct Notification",
                       "pub struct VSpace", "pub struct FrameObject",
                       "next_object_id"] {
            assert!(obj.contains(shadow), "shadow item {} missing", shadow);
        }
        // Fixed 16-slot queues — the wired-in hazard the note names.
        assert!(count_occurrences(&obj, "[u64; 16]") >= 3);
        // Zero references outside kernel/src/object/ — the census.
        let main = read_anchor(MAINRS);
        assert!(main.contains("mod object;"));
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
    }

    /// F-LO-1-10 — vision_agent's registry lookup is an unbounded
    /// retry loop with no attempt bound and no deadline.
    #[test]
    fn f_lo_1_10_unbounded_lookup_retry() {
        let vis = read_anchor(VISION);
        // The loop shape: ipc_call → break only on success → yield.
        assert!(vis.contains("ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &lookup_msg, &mut out, 0)"));
        assert!(vis.contains("out.words[0] == 0 && out.extra_caps_count > 0"));
        assert!(vis.contains("yield_now()"));
        // No attempt bound / deadline machinery in the file.
        for absent in ["LOOKUP_RETRIES", "retries", "deadline"] {
            assert!(
                !vis.contains(absent),
                "vision_agent gained {} — pin re-aim needed",
                absent
            );
        }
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
        // Dead-holder sweep via the tcb probe.
        assert!(tf.contains("tcb_bind_thread("));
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
        assert!(count_occurrences(&syscall, "extra_words > 7") >= 2);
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
        // A-4: the dead extra_caps bookkeeping copy.
        assert!(reg.contains("msg.info.extra_caps = out.extra_caps_count as usize;"));
        // A-8: init path expects where the consumer unwinds.
        assert!(loader.contains("elf::load_elf(elf_data, pml4_frame, cache_color).expect"));
        let consumer = read_anchor(CONSUMER);
        assert!(consumer.contains("unwind_spawn"));
        // A-9: inventory.rs's unchecked `as` add vs elf.rs checked_add.
        let inv = read_anchor(INV);
        assert!(inv.contains("as_u64() + crate::mm::address::DIRECT_MAP_OFFSET")
            || inv.contains("+ DIRECT_MAP_OFFSET"));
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
                assert!(
                    t.starts_with("| audit-")
                        || t.starts_with("| a-")
                        || t.starts_with("| tcb-")
                        || t.starts_with("| cnode-")
                        || t.starts_with("| vmm-")
                        || t.starts_with("| U")
                        || t.starts_with("| sys")
                        || t.starts_with("| virt-")
                        || t.starts_with("| arch-")
                        || t.starts_with("| boot-")
                        || t.starts_with("| comp-")
                        || t.starts_with("| ulib-")
                        || t.starts_with("| ipc-")
                        || t.starts_with("| mem-")
                        || t.starts_with("| sch-")
                        || t.starts_with("| cap-")
                        || t.starts_with("| contrib")
                        || t.starts_with("| G")
                        || t.starts_with("| i")
                        || t.starts_with("| u")
                        || t.starts_with("| corr")
                        || t.starts_with("| iommu-"),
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
        assert_eq!((files, loc), (248, 146_488), "kernel/src recount drifted");
    }
}
