//! Lane `a-lo-corr` (corr/leftover-1): the audit-leftover-1 corrective —
//! the architect's sanctioned dispositions on
//! `docs/audits/AUDIT-REPORT-LEFTOVER-1.md` (0c/1M/3m/6n) made real.
//!
//! F-LO-1-1 (major): `USER_SPACE_LIMIT` was 2^63 — the non-canonical
//! hole [2^47, 2^63) passed the loader check while its PML4 indices
//! 256..511 are the kernel-half slots `VSpace::new` copies verbatim.
//! The bound now derives from the paging layer's ONE constant —
//! `mm::user_range::USER_CANONICAL_TOP` (2^47-1) — as
//! `USER_SPACE_LIMIT = USER_CANONICAL_TOP + 1`; the whole phdr extent
//! (`vaddr + memsz`) is checked under `checked_add`, the abi.rs
//! sibling literal is a mechanical alias, and both VMM map paths
//! carry the belt: a `PageFlags::USER` leaf may never land at a
//! PML4 index ≥ 256. The literal census pins the boundary constant
//! to exactly one authoritative site kernel-wide.
//!
//! F-LO-1-2 (minor): `segment_page_flags` returns `Option` and
//! refuses W+X at the mint (`return None`) — the load path
//! propagates via `?`; the `panic!` arm is unreachable from the
//! loader.
//!
//! F-LO-1-3 (minor): the reserved user-VA windows are hoisted consts
//! (TELEMETRY_USER_VA / INITRAMFS_USER_VA / USER_STACK_TOPS /
//! USER_STACK_PAGES on `loader/mod.rs`, STACK_TOP/STACK_PAGES on the
//! consumer root — the latter consulted under `component-manifest`
//! cfg) plus the shared inventory vaddr and the post-load initramfs
//! window; `vaddr_overlaps_reserved` refuses inside `load_elf`
//! BEFORE any page is mapped.
//!
//! F-LO-1-4 (minor): the cumulative `MAX_LOADED_PAGES` arm fires
//! BEFORE allocate + zero + map.
//!
//! F-LO-1-5..7 (nits): `e_entry` must land inside a loaded PT_LOAD
//! span; `filesz > memsz` refuses (ahead of the `memsz == 0` skip);
//! EI_CLASS/EI_DATA/EI_VERSION/e_type/e_version are gated.
//!
//! F-LO-1-8 (minor): registry rows record the registrar's
//! kernel-delivered `sender_tid`; a sweep probes owner tids through
//! the init-minted scratch TCB (`REGISTRY_PROBE_TCB_SLOT`, WRITE |
//! REVOKE) — a proven-dead holder's row is released (deposit
//! revoked, row swap-removed) rather than served or blocking a
//! respawn. The sweep fires on lookup hit AND before REGISTRY_FULL
//! refuses; an unarmed probe = no sweep (conservative).
//!
//! F-LO-1-9 (nit): `kernel/src/object/` dead shadow module deleted.
//! F-LO-1-10 (nit): vision_agent's lookup is bounded
//! (`LOOKUP_RETRIES`) with a typed-exhaustion refusal (print + park).
//!
//! Notes A-LO-1-1..9 dispositioned in the report — A-4 (dead
//! `extra_caps` copy) and A-9 (`as` add → `checked_add`) fixed; the
//! rest verbatim/kept-documented.
//!
//! What the pins prove without booting:
//!
//!   * every finding's fixed-truth anchors re-derive at HEAD by
//!     content search (per-finding tests below);
//!   * the major's bound is one constant — the user-half boundary
//!     literal occurs at exactly one site kernel-wide and the
//!     loader's bound is a mechanical derivation of it;
//!   * the reserved-window refusal precedes any map inside
//!     `load_elf`, and the USER-kernel-half belt stands on both map
//!     paths ahead of the leaf walk;
//!   * the registry sweep probes through the minted scratch TCB and
//!     releases dead-holder rows — `probe_armed` gates every probe;
//!   * the audit lane's pins were re-aimed to the post-fix truth;
//!   * the lane's `| a-lo-corr |` row is at END of `## U-ledger`
//!     (successor-whitelist shape) and the sidecar carries the
//!     convention fields; kernel/src recount cell updated.
//!
//! No host-testable seam exists for the crafted-ELF behavioral leg:
//! `elf.rs` is NOT `#[path]`-mounted into the host crate (unlike
//! `inventory_fill.rs`, `cap/*`, `acpi/*`), so the refusal is pinned*/
//! as fn-body anchors + the documented bound here; the behavioral
//! twin ran under TCG — ESP-staged crafted `init.elf` phdrs refused
//! with `[ELF] PT_LOAD vaddr in kernel space` /
//! `extends into kernel space` → `Failed to load ELF binary`
//! (recorded in the sidecar).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-lo-corr.cmd.txt";
    const REPORT: &str = "docs/corr/LEFTOVER-1-CORRECTIVE.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_lo_audit1.rs";
    const ELF: &str = "kernel/src/loader/elf.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const INV: &str = "kernel/src/loader/inventory.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const USERRANGE: &str = "kernel/src/mm/user_range.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const LIBV_TYPES: &str = "libveridian/src/types.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const MAINRS: &str = "kernel/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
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

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    // ── F-LO-1-1 (major) ────────────────────────────────────────────

    /// FIXED: the user-half bound is ONE constant — the loader's
    /// `USER_SPACE_LIMIT` derives from `USER_CANONICAL_TOP`; the whole
    /// phdr extent is checked under checked-arith; the sibling
    /// literal census stands at exactly one authoritative site; both
    /// map paths carry the USER-kernel-half belt.
    #[test]
    fn f_lo_1_1_one_bound_extent_checked_belt() {
        let elf = read_anchor(ELF);
        // The 2^63 literal is gone from the loader.
        assert_eq!(
            count_occurrences(&elf, "0x8000_0000_0000_0000"),
            0,
            "2^63 literal still in elf.rs"
        );
        // The bound is a mechanical derivation of the paging layer's
        // single constant — never a second literal.
        assert_eq!(
            count_occurrences(&elf, "const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;"),
            1,
            "USER_SPACE_LIMIT must derive from USER_CANONICAL_TOP exactly once"
        );
        assert!(elf.contains("use crate::mm::user_range::USER_CANONICAL_TOP;"));
        // The authoritative constant itself.
        let ur = read_anchor(USERRANGE);
        assert!(ur.contains("pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF"));
        // The whole phdr extent under checked-arith.
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("start_vaddr >= USER_SPACE_LIMIT"));
        assert!(load.contains("let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?"));
        assert!(load.contains("end_vaddr > USER_SPACE_LIMIT"));
        assert!(load.contains("header.e_entry >= USER_SPACE_LIMIT"));
        // The non-canonical hole [2^47, 2^63) is refused: 2^47 >=
        // USER_CANONICAL_TOP + 1 while landing at PML4 index 256.
        let hole_va: u64 = 0x0000_8000_0000_0000;
        let bound: u64 = 0x0000_7FFF_FFFF_FFFFu64 + 1;
        assert!(hole_va >= bound, "hole start must refuse under the real bound");
        assert_eq!((hole_va >> 39) & 0x1FF, 256, "hole aliases kernel half");
        // abi.rs consults the same constant — a mechanical alias, no
        // second literal.
        let abi = read_anchor(ABI);
        assert!(flat(&abi).contains(
            "pub(crate)constUSER_CANONICAL_TOP:u64=crate::mm::user_range::USER_CANONICAL_TOP;"
        ));
        // Kernel-wide literal census: the user-half boundary literal
        // appears at exactly ONE authoritative site (user_range.rs);
        // 2^63 nowhere.
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        let (mut top_lit, mut hi_lit) = (0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let src = String::from_utf8_lossy(&bytes);
                    top_lit += count_occurrences(&src, "0x0000_7FFF_FFFF_FFFF");
                    hi_lit += count_occurrences(&src, "0x8000_0000_0000_0000");
                }
            }
        }
        assert_eq!(top_lit, 1, "USER_CANONICAL_TOP literal drifted to a second site");
        assert_eq!(hi_lit, 0, "2^63 literal still exists kernel-wide");
        // The belt: a USER leaf may never land at a kernel-half PML4
        // index — on BOTH map paths, ahead of the leaf walk.
        let vmm = read_anchor(VMM);
        for sig in ["pub fn map_page_no_flush(", "pub fn map_huge_page("] {
            let body = fn_body(&vmm, sig);
            assert!(
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
                flat(body).contains(
                    "ifflags.contains(PageFlags::USER)&&virt.pml4_index()>=256{returnErr"
                ),
                "{sig} missing the kernel-half belt"
            );
        }
        assert_eq!(
            count_occurrences(&vmm, "user page may not map into the kernel half"),
            3,  /* Re-aim (merge-w4-bzimage-consumer): +1 belt site at merged tip */
            "belt arm missing on one map path"
        );
    }

    // ── F-LO-1-2 (minor) ────────────────────────────────────────────

    /// FIXED: `segment_page_flags` refuses W+X at the mint via
    /// `Option`; the load path propagates via `?` — `map_page`'s
    /// panic arm is unreachable from the loader.
    #[test]
    fn f_lo_1_2_wx_refused_at_mint() {
        let elf = read_anchor(ELF);
        let mint = fn_body(&elf, "fn segment_page_flags(");
        assert!(mint.contains("-> Option<PageFlags>"));
        assert!(flat(mint)
            .contains("if(p_flags&PF_W)!=0&&(p_flags&PF_X)!=0{returnNone;}"));
        assert!(flat(mint).contains("Some(flags)"));
        let load = fn_body(&elf, "pub fn load_elf(");
        assert!(load.contains("let seg_flags = segment_page_flags(phdr.p_flags)?;"));
        // The panic arm still exists for non-loader callers (honest).
        let vmm = read_anchor(VMM);
        let mp = fn_body(&vmm, "pub fn map_page_no_flush(");
        assert!(mp.contains("panic!") && mp.contains("W^X violation"));
    }

    // ── F-LO-1-3 (minor) ────────────────────────────────────────────

    /// FIXED: the reserved windows are hoisted consts (single truth
    /// per window), consulted by `vaddr_overlaps_reserved` inside
    /// `load_elf` BEFORE the map loop; the consumer band is cfg-gated
    /// to the `component-manifest` build.
    #[test]
    fn f_lo_1_3_reserved_window_refusal() {
        let loader = read_anchor(LOADER);
        // Hoisted single-truth consts — one literal occurrence each.
        for (decl, lit) in [
            ("TELEMETRY_USER_VA", "0x7FFF_FF00_0000"),
            ("INITRAMFS_USER_VA", "0x6000_0000_0000"),
        ] {
            assert!(
                loader.contains(&format!("pub(crate) const {decl}: u64 = {lit};")),
                "{decl} missing"
            );
            assert_eq!(
                count_occurrences(&loader, lit),
                1,
                "{decl} literal drifted to a second site in loader/mod.rs"
            );
        }
        assert!(loader.contains("pub(crate) const USER_STACK_TOPS"));
        assert!(loader.contains("pub(crate) const USER_STACK_PAGES: u64 = 4;"));
        // The consumer band lives at module scope for the cfg consult.
        let consumer = read_anchor(CONSUMER);
        assert!(consumer.contains("pub(crate) const STACK_TOP: u64 = 0x7FFF_FFFF_F000;"));
        assert!(consumer.contains("pub(crate) const STACK_PAGES: u64 = 4;"));
        // The refusal inside load_elf BEFORE any map.
        let elf = read_anchor(ELF);
        assert!(elf.contains("fn vaddr_overlaps_reserved("));
        assert!(elf.contains("fn component_stack_overlaps("));
        assert!(elf.contains("#[cfg(feature = \"component-manifest\")]"));
        let load = fn_body(&elf, "pub fn load_elf(");
        let reserved_at = load
            .find("vaddr_overlaps_reserved(start_page, end_page, initramfs_size)")
            .expect("reserved-window check missing");
        let map_at = load
            .find("for page in 0..num_pages")
            .expect("map loop missing");
        assert!(reserved_at < map_at, "window check must precede maps");
        // The signature carries the initramfs size; the caller passes
        // it (and the consumer passes 0 — its band is cfg-consulted).
        assert!(load.contains("initramfs_size: u64"));
        let caller = read_anchor(LOADER);
        assert!(caller.contains("initramfs_info.map(|(_, size)| size).unwrap_or(0)"));
        assert!(read_anchor(CONSUMER).contains("load_elf(elf, vspace, None, 0)"));
        // vmm's telemetry site derives from the same const — the
        // literal does not live twice in mm/.
        let vmm = read_anchor(VMM);
        assert!(vmm.contains("const TELEMETRY_USER_VA: u64 = crate::loader::TELEMETRY_USER_VA;"));
        assert_eq!(
            count_occurrences(&vmm, "0x7FFF_FF00_0000"),
            1,
            "telemetry literal drifted in vmm (comment only)"
        );
    }

    // ── F-LO-1-4 (minor) ────────────────────────────────────────────

    /// FIXED: the cumulative capacity arm fires BEFORE any side
    /// effect (allocate + zero + map).
    #[test]
    fn f_lo_1_4_capacity_before_side_effects() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        let cap_at = load
            .find("loaded_pages_count >= MAX_LOADED_PAGES")
            .expect("capacity arm missing");
        let alloc_at = load.find("allocate_with_color").expect("PMM alloc missing");
        let map_at = load
            .find("expect(\"Failed to map ELF segment page\")")
            .expect("map arm missing");
        assert!(
            cap_at < alloc_at && alloc_at < map_at,
            "capacity arm must consult before side effects"
        );
        assert!(load.contains("num_pages > MAX_LOADED_PAGES"));
    }

    // ── F-LO-1-5..7 (nits) ──────────────────────────────────────────

    /// FIXED: e_entry must land inside a loaded PT_LOAD span;
    /// filesz > memsz refuses before the memsz==0 skip; all header
    /// class fields gated.
    #[test]
    fn f_lo_1_5_to_7_strictness_gates() {
        let elf = read_anchor(ELF);
        let load = fn_body(&elf, "pub fn load_elf(");
        // F-5: span-set consult over the loaded pages.
        assert!(load.contains("loaded_pages[..loaded_pages_count]"));
        assert!(load.contains("let entry_mapped"));
        assert!(load.contains("p.vaddr_page"));
        assert!(load.contains("if !entry_mapped"));
        let entry_at = load.find("let entry_mapped").unwrap();
        let ret_at = load.rfind("Some(header.e_entry)").expect("entry return missing");
        assert!(entry_at < ret_at, "span check must precede the Some return");
        // F-6: filesz > memsz refuses before the memsz==0 skip.
        let filesz_at = load.find("phdr.p_filesz > phdr.p_memsz").expect("filesz refusal missing");
        let memsz0_at = load.find("phdr.p_memsz == 0").expect("memsz skip missing");
        assert!(filesz_at < memsz0_at);
        // F-7: every class field consulted.
        for needle in [
            "e_ident[4] != 2",
            "e_ident[5] != 1",
            "e_ident[6] != 1",
            "e_version != 1",
            "e_type != 2 && header.e_type != 3",
        ] {
            assert!(elf.contains(needle), "header check {needle} missing");
        }
    }

    // ── F-LO-1-8 (minor) ────────────────────────────────────────────

    /// FIXED: rows record the registrar's kernel-delivered
    /// `sender_tid`; the sweep probes owner tids through the minted
    /// scratch TCB and releases proven-dead rows; the probe is armed
    /// by a self-bind and unarmed means no sweep; the admission sweep
    /// fires before REGISTRY_FULL.
    #[test]
    fn f_lo_1_8_owner_tid_sweep() {
        let reg = read_anchor(REGISTRY);
        // 3-tuple rows: (name, cap, owner_tid).
        let register = fn_body(&reg, "fn register(");
        assert!(flat(register).contains("self.services[self.count]=(name,cap,owner_tid,boot_class_only,member,member_tid);")); // Re-aim (door2-r1-corr): +scope // Re-aim (registry-tidpin): +member // Re-aim (corr-registry-2-r1): +member_tid
        // Liveness key: the kernel-written sender tid, unforgeable.
        let body = fn_body(&reg, "fn _start(");
        assert!(body.contains("out.sender_tid"));
        assert!(flat(body).contains("register(req.name,cap_cptr,out.sender_tid,boot_class_only,member,member_tid,)")); // Re-aim (door2-r1-corr): +scope arg // Re-aim (registry-tidpin): +member arg // Re-aim (corr-registry-2-r1): +member_tid arg (multiline call)
        // The sweep + release machinery.
        let sweep = fn_body(&reg, "fn sweep_dead(");
        assert!(sweep.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT"));
        let release = fn_body(&reg, "fn release(");
        assert!(release.contains("cnode_revoke(self.services[i].1)"));
        assert!(release.contains("self.services[i] = self.services[self.count - 1];"));
        let lookup = fn_body(&reg, "fn lookup(");
        assert!(lookup.contains("probe_armed"));
        assert!(lookup.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT"));
        // Probe-arm discipline: self-bind gates every probe;
        // unarmed → no sweep (conservative).
        assert!(body.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, thread_id())"));
        assert!(body.contains("let probe_armed"));
        // Admission sweep before REGISTRY_FULL refuses.
        assert!(body.contains("registry.count >= MAX_SERVICES"));
        assert!(body.contains("registry.sweep_dead()"));
        // The init-side mint: staging slot + WRITE|REVOKE grant.
        let init = read_anchor(INIT_LOADER);
        assert!(init.contains("let probe_tcb_slot = 202 + agent_idx * 10;"));
        assert!(init.contains("agent_kind == AgentKind::Registry"));
        assert!(init.contains("REGISTRY_PROBE_TCB_SLOT"));
        assert!(flat(&init)
            .contains("CapRights::WRITE.0|libveridian::types::CapRights::REVOKE.0"));
        // The slot const is declared in libveridian (shared/ frozen).
        let types = read_anchor(LIBV_TYPES);
        assert!(types.contains("pub const REGISTRY_PROBE_TCB_SLOT: u64 = 11;"));
    }

    // ── F-LO-1-9 (nit) ──────────────────────────────────────────────

    /// FIXED: the dead shadow module is deleted; zero references
    /// kernel-wide; `mod object;` absent.
    #[test]
    fn f_lo_1_9_shadow_module_deleted() {
        assert!(
            !repo_root().join("kernel/src/object").exists(),
            "kernel/src/object resurrected"
        );
        let main = read_anchor(MAINRS);
        assert_eq!(count_occurrences(&main, "mod object"), 0);
        // Kernel-wide census: zero `kernel_object` references.
        let root = repo_root().join("kernel/src");
        let mut stack = vec![root];
        let mut refs = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let src = String::from_utf8_lossy(&bytes);
                    refs += count_occurrences(&src, "kernel_object");
                }
            }
        }
        assert_eq!(refs, 0, "kernel_object gained consumers");
    }

    // ── F-LO-1-10 (nit) ─────────────────────────────────────────────

    /// FIXED: the lookup is bounded and exhaustion is a typed
    /// refusal — print + park, never a forever-spin.
    #[test]
    fn f_lo_1_10_bounded_lookup_refusal() {
        let vis = read_anchor(VISION);
        assert!(vis.contains("const LOOKUP_RETRIES: u32 = 4096;"));
        assert!(vis.contains("for _ in 0..LOOKUP_RETRIES"));
        assert!(vis.contains("llm_endpoint == u64::MAX"));
        assert!(vis.contains("retries exhausted"));
        // The park loop follows the refusal.
        let exhaust_at = vis.find("retries exhausted").expect("exhaustion arm missing");
        assert!(vis[exhaust_at..].contains("loop {"));
    }

    // ── Notes A-LO-1-1..9 ───────────────────────────────────────────

    /// Note dispositions at HEAD: the two fixed notes' new truth +
    /// the verbatim-kept notes' anchors still standing.
    #[test]
    fn notes_dispositioned() {
        let reg = read_anchor(REGISTRY);
        // A-4 FIXED: the dead extra_caps copy is removed; decoders
        // consult msg.info.length + out.extra_caps_count only.
        assert!(!reg.contains("msg.info.extra_caps = out.extra_caps_count as usize;"));
        assert!(reg.contains("no extra_caps copy"));
        // A-9 FIXED: inventory's direct-map add is checked_add.
        let inv = read_anchor(INV);
        assert!(!inv.contains("as_u64() + crate::mm::address::DIRECT_MAP_OFFSET"));
        assert!(!inv.contains("+ DIRECT_MAP_OFFSET"));
        assert!(inv.contains("checked_add(DIRECT_MAP_OFFSET)"));
        // A-1 verbatim (kept-documented): the loader's resource legs
        // still panic on alloc/map OOM — the documented shape.
        let elf = read_anchor(ELF);
        assert!(elf.contains(".expect(\"Failed to map ELF segment page\")"));
        // A-2 verbatim: tmpfs arena bytes stay allocated on DELETE —
        // unreachable per the audit; tmpfs untouched this lane.
        let tf = read_anchor("tmpfs/src/main.rs");
        assert!(tf.contains("TMPFS_ARENA_BYTES"));
        // A-3 verbatim: fd_alloc's write-before-add ordering stands
        // (unreachable under the mirrored bound).
        assert!(tf.contains("fn fd_alloc("));
        // A-5 verbatim: REGISTER still takes any deposited cap type —
        // the badged denial stands documented.
        assert!(reg.contains("OP_REGISTER"));
        // A-6 verbatim: the vision payload is the fixed 23-byte
        // string into a bounded 32-byte read — no dims surface.
        let vis = read_anchor(VISION);
        assert!(vis.contains("b\"Matriz de Visao Pronta\\0\""));
        assert!(vis.contains("v.push(99);"));
        assert!(vis.contains("SHARED_VADDR: u64 = 0x6000_0000_0000"));
        // A-7 verbatim: a filesz==0 segment whose p_offset lies past
        // the file end still refuses — the seg_end_file bound runs
        // ahead of the memsz distinction for memsz>0 segments.
        assert!(elf.contains("phdr.p_offset.checked_add(phdr.p_filesz)?"));
        assert!(elf.contains("seg_end_file as usize > elf_data.len()"));
        // A-8 verbatim: init .expects where the consumer unwinds.
        let loader = read_anchor(LOADER);
        assert!(loader.contains(".expect(\"Failed to load ELF binary\")"));
        assert!(read_anchor(CONSUMER).contains("unwind_spawn"));
    }

    // ── Audit-lane pins re-aimed ────────────────────────────────────

    /// The audit lane's buggy-truth needles are gone; the re-aimed
    /// FIXED-truth needles stand (each site marked `Re-aim (a-lo-corr)`).
    #[test]
    fn audit_pins_re_aimed() {
        let pins = read_anchor(AUDIT_PINS);
        for stale in [
            "0x8000_0000_0000_0000\"),\n            2",
            "(ELF, 306usize)",
            "let seg_flags = segment_page_flags(phdr.p_flags);\"",
            "self.services[self.count]=(name,cap);",
            "assert!(main.contains(\"mod object;\"));",
            "248, 146_422",
        ] {
            assert!(!pins.contains(stale), "stale needle survived: {stale}");
        }
        for aimed in [
            "Re-aim (a-lo-corr)",
            "USER_CANONICAL_TOP + 1",
            "246, 146_500",
            "vaddr_overlaps_reserved(start_page, end_page, initramfs_size)",
            "owner_tid",
            "LOOKUP_RETRIES",
        ] {
            assert!(pins.contains(aimed), "re-aimed needle missing: {aimed}");
        }
    }

    // ── Lane bookkeeping ────────────────────────────────────────────

    /// The corrective report exists, names every finding + note, and
    /// carries the lane fields.
    #[test]
    fn report_present_and_dispositions_landed() {
        let report = read_anchor(REPORT);
        assert!(report.contains("LEFTOVER-1 Corrective"));
        assert!(report.contains("AUDIT-REPORT-LEFTOVER-1"));
        for n in 1..=10 {
            assert!(
                report.contains(&format!("F-LO-1-{n}")),
                "missing finding {n}"
            );
        }
        for n in 1..=9 {
            assert!(
                report.contains(&format!("A-LO-1-{n}")),
                "missing note {n}"
            );
        }
        for needle in [
            "a-lo-corr",
            "corr/leftover-1",
            "FIXED",
            "check-abi-freeze",
        ] {
            assert!(report.contains(needle), "report missing {needle}");
        }
    }

    /// The `| a-lo-corr |` row is the LAST row of `## U-ledger` under
    /// the successor-whitelist shape: only whitelisted lane families
    /// may follow it.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .rfind("| a-lo-corr |")
            .expect("a-lo-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/leftover-1",
            "LEFTOVER-1-CORRECTIVE.md",
            "F-LO-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist (the lane's commissioned set): a later
        // lane may append only these families below the row.
        const FAMILIES: [&str; 61] = [  // Re-aim (u36): +1 member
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
            "| g",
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
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            "| U36 |", "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)  // Re-aim (u36)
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
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",  /* Re-aim (g25) */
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
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after a-lo-corr not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "a-lo-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// kernel/src recount cell after the corrective edits: the dead
    /// module's two files are gone (248 → 246); the loader/vmm/
    /// consumer/abi edits net +12 LoC (146,422 → 146,500).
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
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (u35)
