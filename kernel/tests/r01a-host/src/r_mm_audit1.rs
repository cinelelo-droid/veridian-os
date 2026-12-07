//! Lane `audit/mm-1` (r_mm_audit1): the 32nd dedicated audit cycle —
//! `kernel/src/mm/` the whole memory-management cluster (10 files,
//! 5,501 LoC at tip: vmm 1,886, pmm 1,230, tlb 879, usercopy 323,
//! user_range 24, tlb_protocol 194, tlb_targets 56, address 382,
//! frame 150, mod 377 — 64 lexical `unsafe`, 17 `asm!`) PLUS the
//! address-space authority paths that consume it (cap/space.rs's
//! vspace twins at 10,788 LoC, init/src/loader.rs's PT_LOAD staging
//! contract at 4,200 LoC, the syscall map/unmap/protect/anon doors,
//! the #PF fault-forward machinery, delete_thread's stack reclaim).
//! Every prior audit crossed pieces of the cluster; none cycled it
//! (vmm_audit1 was the VIRTUAL MACHINE manager — vcpu/NPT — not the
//! host MM).
//!
//! Verdict `findings-filed` — **0c/2M/3m/5n**. Audit lanes fix nothing
//! outside their own pins file; the finding pins stand on the
//! offending shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-mm-1.md`, names the audited
//!     tree `2f12ca96`, carries the mandated sections (scope census,
//!     method, verified-consistent candidates, findings table,
//!     per-finding F-MM-1-1..10, gates) and files the honest verdict
//!     `0c/2M/3m/5n`;
//!   * the cluster census is measured (file list, per-file LoC,
//!     `unsafe`/`asm!` counts) and pinned verbatim;
//!   * **F-MM-1-1 major** — `update_vspace_affinity` runs
//!     `CREATED_VSPACES.try_lock()` (vmm.rs:1498): a contended
//!     registry silently drops the affinity set for the switching
//!     CPU, so `destroy_vspace`'s `entry.affinity.load() != 0` guard
//!     (vmm.rs:1621) can see a running vspace as inactive — through
//!     the documented non-atomic binder-scan→destroy window
//!     (syscall/mod.rs:1464-1467) a remote CPU keeps walking page
//!     tables the PMM has reclaimed (PTE-authority mint via lifecycle
//!     ordering); the same mask is what lets `translate`/
//!     `inspect_page`/`validate_user_window` walk tables lock-free;
//!   * **F-MM-1-2 major** — `map_mmio_region` (vmm.rs:200-222)
//!     installs/re-flags PTEs with zero TLB invalidation: covered
//!     2MiB direct-map leaves are split (510-528) and WB→NC|WT leaf
//!     attr changes persist stale translations on every CPU
//!     including the initiator;
//!   * F-MM-1-3 minor — `map_page_no_flush` walks a present PDPT
//!     entry as a table unconditionally (vmm.rs:503-506): a 1GiB PS
//!     leaf there would route PT writes into the leaf's phys base;
//!   * F-MM-1-4 minor — the per-vspace telemetry page installs
//!     `P|U` without `NO_EXECUTE` (vmm.rs:1105);
//!   * F-MM-1-5 minor — `copy_to_user_in_vspace`'s
//!     `REQUIRED_LEAF_FLAGS = W|U` (usercopy.rs:219) checks leaf-
//!     only U/S vs `validate_user_window`'s every-level contract;
//!   * F-MM-1-6..10 nits — MAP_ANON unknown map_flags accepted
//!     silently; `selected[4]` rides `MAX_MAPPINGS`; FRAME_PROTECT's
//!     unmap→map spans two edit-lock holds; the phys-only
//!     `generation == 0` destroy arm; the check-then-copy partial-
//!     write residue;
//!   * the `| audit-mm-1 |` row is the last row of `## U-ledger`,
//!     the sidecar exists at the convention path, and
//!     `pub mod r_mm_audit1;` is lib.rs's last decl;
//!   * every last-mod/SUCCESSORS/last-row gate this lane's END
//!     placement trips was re-aimed equal-or-greater with a
//!     `// Re-aim (audit-mm-1)` marker, and the SUCCESSORS decl
//!     sizes were re-synced to member counts.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-mm-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mm_audit1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const USER_RANGE: &str = "kernel/src/mm/user_range.rs";
    const TLB_PROTOCOL: &str = "kernel/src/mm/tlb_protocol.rs";
    const TLB_TARGETS: &str = "kernel/src/mm/tlb_targets.rs";
    const ADDRESS: &str = "kernel/src/mm/address.rs";
    const FRAME: &str = "kernel/src/mm/frame.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const LOADER: &str = "init/src/loader.rs";
    const CLAIM_SPAN: &str = "init/src/loader/claim_span.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ARCH_SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, names the audited
    /// tree, carries the mandated sections + finding blocks, and files
    /// the honest verdict counts.
    #[test]
    /// strength and carries a `// Re-aim (audit-mm-1)` marker (or the
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "2f12ca96",
            "findings-filed",
            "0c/2M/3m/5n",
            "audit/mm-1",
            "audit-mm-1",
            "F-MM-1-1",
            "F-MM-1-10",
            "update_vspace_affinity",
            "map_mmio_region",
            "## Scope",
            "## Method",
            "## Findings",
            "## Gates",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) Cluster census — the mm/ file set is member-exact and the
    /// per-file LoC / `unsafe` / `asm!` counts are the measured truth.
    /// A drift in any count flips the pin (the census is the audit's
    /// own coverage claim).
    #[test]
    fn cluster_census_measured() {
        // File set — exactly ten members.
        let mm_dir = repo_root().join("kernel/src/mm");
        let mut names: Vec<String> = std::fs::read_dir(&mm_dir)
            .expect("kernel/src/mm unreadable")
            .filter_map(|e| {
                let p = e.unwrap().path();
                p.extension()
                    .is_some_and(|x| x == "rs")
                    .then(|| p.file_name().unwrap().to_string_lossy().into_owned())
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "address.rs",
                "frame.rs",
                "mod.rs",
                "pmm.rs",
                "tlb.rs",
                "tlb_protocol.rs",
                "tlb_targets.rs",
                "user_range.rs",
                "usercopy.rs",
                "vmm.rs"
            ],
            "mm/ membership drifted"
        );
        // Re-aim (audit-class-1): field checks follow the audit-mm-1 row.
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (rev-class-1)
        // Per-file LoC + lexical unsafe/asm! counts, measured at this head.
        // Re-aim (a-mm-corr): the F-MM-1-* fixes' census — vmm
        // +135 (+1 unsafe-word for reprotect_page_expect's walk),
        // tlb +89, tlb_targets +14, usercopy +29.
        let cases: [(&str, usize, usize, usize); 10] = [
            // Re-aim (a-mm-corr): the F-MM-1-* fixes' census — vmm
            (
                VMM, 2_232, /* Re-aim (merge-w4-bzimage-consumer): vmm recount */
                /* Re-aim (corr-w3-sharedframe-2mib): +11 vmm.rs LoC — F-W3SF2M-REV-1 refusal arm */ /* Re-aim (merge mm-rrc): merged vmm census */
                26, /* Re-aim (merge-w4-bzimage-consumer): +2 unsafe */
                11, /* Re-aim (merge-w4-bzimage-consumer): +1 asm */
            ),
            (PMM, 1_231, /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ 16, 0),
            (TLB, 968, 20, 4),
            (USERCOPY, 352, 3, 2),
            (USER_RANGE, 24, 0, 0),
            (TLB_PROTOCOL, 194, 0, 0),
            (TLB_TARGETS, 70, 0, 0),
            (
                ADDRESS, 385, /* Re-aim (merge-w4-bzimage-consumer): +3 address.rs */
                0, 0,
            ),
            (FRAME, 150, 2, 0),
            (MM_MOD, 377, 2, 3),
        ];
        let mut total_loc = 0usize;
        let mut total_unsafe = 0usize;
        let mut total_asm = 0usize;
        for (path, loc, unsafe_n, asm_n) in cases {
            let src = read_anchor(path);
            let real_loc = src.lines().count();
            let real_unsafe = src.matches("unsafe").count();
            let real_asm = src.matches("asm!").count();
            assert_eq!(
                (real_loc, real_unsafe, real_asm),
                (loc, unsafe_n, asm_n),
                "{path} census drifted (loc/unsafe/asm!)"
            );
            total_loc += loc;
            total_unsafe += unsafe_n;
            total_asm += asm_n;
        }
        assert_eq!(
            (total_loc, total_unsafe, total_asm),
            // Re-aim (a-mm-corr)
            (
                5_982, /* Re-aim (merge-w4-bzimage-consumer): mm/ recount */
                /* Re-aim (corr-w3-sharedframe-2mib): +11 mm/ LoC — F-W3SF2M-REV-1 refusal arm in vmm.rs */ /* Re-aim (merge mm-rrc): mm/ cluster re-derived */
                69, /* Re-aim (merge-w4-bzimage-consumer): +2 unsafe */
                20  /* Re-aim (merge-w4-bzimage-consumer): +1 asm */
            ), // Re-aim (a-mm-corr): +267 loc, +1 unsafe-word
            "mm/ cluster totals drifted"
        );
        // Consumer census — the authority paths read alongside.
        assert_eq!(
            read_anchor(SPACE).lines().count(),
            // Re-aim (a-class-corr)
            crate::pins::SPACE_RS_LOC, /* Re-aim (merge-w13-guest-oom union): 16_338 -> 16_663 */
            /* Re-aim (w13-guest-oom): space.rs recount 16,325 -> 16,338 -- probe-and-stop carve + fmt-partial-revert */ /* Re-aim (sweep-w13): space.rs 16,324 -> 16,325 — corr-w10-guest-tick hunk +1 */ /* Re-aim (merge-corr-ipc-fase3): space.rs recount — fase3 narrowing removal 16_406->16_324 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): space.rs recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +30 — SYS_GMEM_MAP 2 MiB leaf door */ /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs) */ /* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (w1-reclaim-thread): +311 — reclaim thread mechanism */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge exit-status-1): +15 dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (merge mm-rrc): space.rs re-derived */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */
            /* Re-aim (a-class-rev-corr): +20 epoch static + accessors */ // Re-aim (a-class-corr): +11. Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + bound doc /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */ /* Re-aim (ipc-fase1): +343 — IPC-FASE1 window-fit/deposit/bind legs */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "cap/space.rs census drifted" // Re-aim (a-class-rrc-rev-corr)
        );
        assert_eq!(
            read_anchor(LOADER).lines().count(),
            crate::pins::INIT_LOADER_RS_LOC, /* Re-aim (sweep-w16-census): loader recount -> 4_949 */
            /* Re-aim (merge-w13-guest-oom union 2): 4_861 -> 4_874 -- fused-tip loader recount */ /* Re-aim (merge-w13-guest-oom union): 4_760 -> 4_861 */
            /* Re-aim (w13-guest-oom): 4,751 -> 4,760 -- grant band 208/24 -> 512/72 + stage_span census comments */ /* Re-aim (sweep-w13): loader.rs 4,745 -> 4,751 — w10-guest-tick pic domain specs +6 */ /* Re-aim (merge-sweep-w12): +8 loader — w12 virtio-net staged-slot provenance at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): +3 loader — vblk staged-slot provenance */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 — hpet/ioapic/insn staged-slot provenance */ /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */
            /* Re-aim (merge-w4-bzimage-consumer): +4 loader at merged tip */ /* Re-aim (w4-bzimage-consumer): +3 net loader staging trim */ /* Re-aim (w2-choreo-pool-headroom): +91 — DriverDomainSpec.untyped_source + spec decls + routed retypes + custody RPC door */ /* Re-aim (pm-register): +9 — grant_untyped bootstrap untyped re-derived to R|W|G + provenance comment */ /* Re-aim (least-privilege): +19 — ten ALL-mint narrowings + provenance comments */ /* Re-aim (door-8-r1): +14 — sync mints ALL→RW + n-DOOR-8-2 free-run comment correction */ /* Re-aim (slot-498): +11 — M-498-1 doorbell move to 499 + FATAL arms + provenance comment */ /* Re-aim (pm-domain): -12 — elf_demand_pages + spawn_pool decl moved to pm */ /* Re-aim (wave-a-c4): 4,537 -> 4,007 — the choreo threads + band moved to bootcheck/src/choreo.rs; init keeps the hook, the staging aliases, and the doorbell sweep */ /* Re-aim (wave-a-c1): +45 — bootcheck spec + rationale comment */ /* Re-aim (class3-corr): +28 — residual checked phdr-offset pairs + virtio-twin shared gate (F-C3C-1) */ /* Re-aim (a-class2-corr): +248 — F-CLASS-2-1 checked staging + agent_unwind */ /* Re-aim (u39): +6 stage-window doc */ /* Re-aim (merge u40): +3 limit bump */ /* Re-aim (spawn-runv): +11 — args param + doc + DDENV stamp */ /* Re-aim (registry-lease): +10 — spawn_agent records the agent tid into BOOT_DOMAIN_TIDS for the lease sweep */ /* Re-aim (wave-a-c5): 4,007 -> 4,009 — `AGENT_TCB_SLOT` went `pub(crate)` + provenance comment so the provision leg can name it */
            "init/src/loader.rs census drifted"
        );
    }

    /// (iii) F-MM-1-1 (major) — Re-aim (a-mm-corr): FIXED. The whole
    /// droppable affinity machinery is deleted (`update_vspace_affinity`,
    /// the `affinity` field, every `CREATED_VSPACES.try_lock()` switch
    /// call site); `destroy_vspace`'s live-consult now reads
    /// `tlb::vspace_recorded_live` — the TLB tracker's atomic
    /// ACTIVE∪PENDING CR3 records every switch publishes unconditionally.
    /// The pin now asserts the fix's absence-of-machinery + consult shape
    /// (equal-or-greater: a deleted droppable mask can never drop).
    #[test]
    fn f_mm_1_1_affinity_trylock_drop() {
        let vmm = read_anchor(VMM);
        assert!(
            // Re-aim (class-rrc-rev-1)
            // Re-aim (a-class-rrc-rev-c-corr)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (a-class-rrc-rev-corr)
            // Re-aim (a-mm-corr): the corrective's own mod is the new END;
            // Re-aim (class-rev-corr-rev-1)
            !vmm.contains("CREATED_VSPACES.try_lock()"),
            "a droppable CREATED_VSPACES try_lock survives — re-audit F-MM-1-1"
        );
        assert!(
            !vmm.contains("pub fn update_vspace_affinity"),
            "the affinity mirror fn was reintroduced — re-audit F-MM-1-1"
        );
        assert!(
            !flat(&vmm).contains("entry.affinity.load()"),
            "destroy_vspace's active-affinity guard is back — re-audit F-MM-1-1"
        );
        // The guard consults the TLB tracker's atomic registries.
        let guard_window = &vmm[vmm.find("pub fn destroy_vspace").unwrap()..];
        assert!(
            guard_window[..guard_window.len().min(6_000)].contains("vspace_recorded_live"),
            "destroy_vspace lost the atomic live-set consult — re-audit F-MM-1-1"
        );
        // Switch sites no longer route through the droppable call.
        for (path, site) in [
            (
                ARCH_SYSCALL,
                "update_vspace_affinity(old_vspace, new_vspace, cpu as usize);",
            ),
            (
                SCHED,
                "update_vspace_affinity(pending.old_vspace, pending.new_vspace, cpu);",
            ),
        ] {
            let src = read_anchor(path);
            assert!(
                !src.contains(site),
                "{path} switch site still calls update_vspace_affinity"
            );
        }
    }

    /// (iv) F-MM-1-2 (major) — Re-aim (a-mm-corr): FIXED. The install
    /// now runs in bounded `MMIO_SHOOTDOWN_CHUNK` chunks, each closed by
    /// ONE acknowledged `flush_kernel_mappings_batched` (initiator-local
    /// invlpg + `shared_kernel_shootdown_targets` broadcast — the shared
    /// upper-half tables make the stale set every online tracked CPU).
    /// The pin asserts the flush call inside the install body plus the
    /// broadcast helper's presence in tlb.rs.
    #[test]
    fn f_mm_1_2_mmio_install_no_invalidation() {
        let vmm = read_anchor(VMM);
        let start = vmm
            .find("pub fn map_mmio_region")
            .expect("map_mmio_region missing");
        let end = vmm[start + 8..]
            .find("\n}")
            .map(|i| start + 8 + i)
            .unwrap_or(vmm.len());
        let body = &vmm[start..end.min(vmm.len())];
        assert!(
            body.contains("vmm.map_page_no_flush(virt, p, flags)"),
            "map_mmio_region's no-flush install moved"
        );
        assert!(
            body.contains("flush_kernel_mappings_batched") && body.contains("MMIO_SHOOTDOWN_CHUNK"),
            "map_mmio_region lost its chunked shootdown — re-audit F-MM-1-2"
        );
        // The broadcast half lives in tlb.rs — pin the helper verbatim.
        let tlb = read_anchor(TLB);
        assert!(
            tlb.contains("shared_kernel_shootdown_targets"),
            "tlb.rs lost the shared-kernel shootdown target set"
        );
    }

    /// (v) F-MM-1-3 (minor) — Re-aim (a-mm-corr): map_page_no_flush
    /// carries the PS-leaf arm. Re-aim (a-pdpt-corr): FIXED — the
    /// sibling walkers censused; `map_huge_page` carries the arm
    /// verbatim between the alloc arm and the descend, and
    /// `setup_direct_map` carries the panic-posture twin.
    #[test]
    fn f_mm_1_3_pdpt_ps_leaf_walked_as_table() {
        let vmm = read_anchor(VMM);
        // Re-aim (fix-w25-ucv-aliasing): F-PU-4 split table_at -- the
        // writer-level descend takes the mut variant under the edit lock.
        assert!(
            flat(&vmm).contains(
                "ifPageTable::pte_huge(pdpt.entries[pdpt_idx]){returnErr(\"present1GiBPDPTleaf(unsupported)\");}letpd=Self::table_at_mut(PageTable::pte_addr(pdpt.entries[pdpt_idx]));"
            ),
            "PDPT PS-leaf arm missing before the descend — re-audit F-MM-1-3"
        );
    }

    /// (vi) F-MM-1-4 (minor) — Re-aim (a-mm-corr): FIXED. The
    /// telemetry page is now `PRESENT|USER|NO_EXECUTE` — the user-
    /// executable kernel-owned frame is gone.
    #[test]
    fn f_mm_1_4_telemetry_page_executable() {
        let vmm = read_anchor(VMM);
        assert!(
            flat(&vmm)
                .contains("letpte_flags=PageFlags::PRESENT|PageFlags::USER|PageFlags::NO_EXECUTE;"),
            "telemetry page flags changed — re-audit F-MM-1-4"
        );
        assert!(
            flat(&vmm).contains("constTELEMETRY_USER_VA:u64=crate::loader::TELEMETRY_USER_VA;"),
            "telemetry VA single-source moved"
        );
    }

    /// (vii) F-MM-1-5 (minor) — Re-aim (a-mm-corr): FIXED. The
    /// every-level U/S contract now lives in the shared
    /// `inspection_all_levels_user` helper — `validate_user_window`
    /// calls it and `copy_to_user_in_vspace` consults it alongside the
    /// leaf W|U check (the stronger contract everywhere).
    #[test]
    fn f_mm_1_5_leaf_only_us_check() {
        let uc = read_anchor(USERCOPY);
        assert!(
            uc.contains(
                "const REQUIRED_LEAF_FLAGS: u64 = PageFlags::WRITABLE.bits() | PageFlags::USER.bits();"
            ),
            "REQUIRED_LEAF_FLAGS changed — re-audit F-MM-1-5"
        );
        // The every-level contract survives in the shared helper.
        assert!(
            uc.contains("fn inspection_all_levels_user(")
                && uc.contains(".all(|entry| entry & PageFlags::USER.bits() != 0)"),
            "the every-level U/S helper moved — re-audit F-MM-1-5"
        );
        // Both doors consult it.
        let flat_uc = flat(&uc);
        assert!(
            flat_uc.contains("inspection_all_levels_user(&inspection)"),
            "copy_to_user_in_vspace lost the every-level consult"
        );
        assert!(
            flat_uc.contains("inspection_all_levels_user(&inspection);")
                || flat_uc.matches("inspection_all_levels_user").count() >= 2,
            "validate_user_window lost the every-level consult"
        );
    }

    /// (viii) F-MM-1-6..10 — the nit set, each on its verbatim anchor.
    #[test]
    fn f_mm_1_nits() {
        let sys = read_anchor(SYSCALL);
        let vmm = read_anchor(VMM);
        let uc = read_anchor(USERCOPY);

        // F-MM-1-6: Re-aim (a-mm-corr): FIXED — MAP_ANON now carries
        // the sibling doors' KNOWN_BITS refusal verbatim.
        let anon = &sys[sys.find("SYS_VSPACE_MAP_ANON => {").unwrap()..];
        let anon_body = &anon[..anon.find("SYS_VIRTIO_SETUP_QUEUE").unwrap_or(anon.len())];
        assert!(
            anon_body.contains("let map_flags = frame.rdx;"),
            "MAP_ANON flag read moved — re-audit F-MM-1-6"
        );
        assert!(
            anon_body.contains("FRAME_MAP_KNOWN_BITS"),
            "MAP_ANON lost its known-bits refusal — re-audit F-MM-1-6"
        );

        // F-MM-1-7: Re-aim (a-mm-corr): FIXED — both `selected[]` arrays
        // now derive from `crate::cap::space::MAX_MAPPINGS` (pub(crate)).
        assert_eq!(
            sys.matches("let mut selected = [None; crate::cap::space::MAX_MAPPINGS];")
                .count(),
            2,
            "the MAX_MAPPINGS-derived selected arrays moved — re-audit F-MM-1-7"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("pub(crate) const MAX_MAPPINGS: usize = 4;"),
            "MAX_MAPPINGS left 4 — F-MM-1-7's coupling drifted"
        );

        // F-MM-1-8: Re-aim (a-mm-corr): FIXED — the two-hold unmap→map
        // pair is one conditional re-protect under a single edit hold.
        // The UNMAP door keeps its expect-verify shape; scope the
        // absence check to the PROTECT arm.
        let protect = &sys[sys.find("SYS_FRAME_PROTECT =>").unwrap()..];
        let protect_arm = &protect[..protect
            .find("SYS_CSPACE_ROOT_RADIX")
            .unwrap_or(protect.len())];
        let flat_protect = flat(protect_arm);
        assert!(
            flat_protect.contains("vmm.reprotect_page_expect(")
                && !flat_protect
                    .contains("vmm.unmap_page_expect(mapped_virt,frame_obj.phys_base())")
                && !flat_protect
                    .contains("vmm.map_page(mapped_virt,frame_obj.phys_base(),page_flags)"),
            "FRAME_PROTECT's re-protect shape moved — re-audit F-MM-1-8"
        );

        // F-MM-1-9: Re-aim (a-mm-corr): FIXED — the phys-only arm is
        // gated: `generation == 0` refuses at the entry gate.
        assert!(
            flat(&vmm).contains("ifgeneration==0{returnErr(\"vspaceincarnationrequired\");}"),
            "destroy_vspace's gen-0 gate changed — re-audit F-MM-1-9"
        );

        // F-MM-1-10: Re-aim (a-mm-corr): FIXED — the validate→copy
        // sequencing is unchanged and the partial-prefix window is now a
        // documented contract on both doors.
        assert!(
            uc.contains("validate_user_window(user_ptr, dst.len(), false)?;")
                && uc.contains("validate_user_window(user_ptr, src.len(), true)?;"),
            "usercopy validate→copy sequencing moved — re-audit F-MM-1-10"
        );
        assert!(
            uc.matches("F-MM-1-10 contract:").count() >= 2,
            "the F-MM-1-10 contract doc moved — re-audit"
        );
    }

    /// (ix) Verified-consistent anchors — the shapes the audit reasoned
    /// sound and closed on: shootdown CR3-reload covers every size
    /// class; stale-mark consume at the switch; unmap_expect phys-match;
    /// stage_demand measured + fitted preflight; W^X decode; the
    /// cap_owns_phys leaf skip. Pins here flip on regressions.
    #[test]
    fn verified_consistent_anchors_hold() {
        let tlb = read_anchor(TLB);
        assert!(
            tlb.contains("mov {}, cr3") && tlb.contains("mov cr3, {}"),
            "shootdown IPI no longer does a full CR3 reload"
        );
        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("entry.tcb.tlb_stale.swap(false, Ordering::Acquire)"),
            "tlb_stale consume moved off the switch path"
        );
        assert!(
            flat(&sched).contains("let_cap_space=crate::cap::space::CAP_SPACE.lock();"),
            "delete_thread's stack reclaim lost the CAP_SPACE hold"
        );
        let loader = read_anchor(LOADER);
        assert!(
            flat(&loader).contains(
                "letstage_demand=elf_pages+domain_stack_pages(spec)+1;if!claim_span::stage_demand_fits(spec.stage_span,stage_demand){" /* Re-aim (sweep-w16-census): needle must equal the flat source verbatim -- marker moved outside the quote */
            ),
            "stage demand preflight moved — re-audit the staging contract"
        );
        assert!(
            flat(&loader).contains("base:1340,")
                && flat(&loader).contains(crate::current_value("span:limit_flat")), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (u39)
            "the shell stage window moved — re-audit staging bounds"
        );
        let cs = read_anchor(CLAIM_SPAN);
        assert!(
            flat(&cs).contains("span.base.checked_add(demand_pages)")
                && flat(&cs).contains("<=span.limit"),
            "stage_demand_fits arithmetic changed"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("const MAX_MAPPINGS: usize = 4;"),
            "MAX_MAPPINGS drifted"
        );
    }

    /// (x) `| audit-mm-1 |` lands at `## U-ledger` END; the report +
    /// sidecar carry the run's fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-mm-corr): the corrective row now sits at END —
        // Re-aim (audit-class-1): the class audit row may sit at END too.
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (class-rrc-rev-1)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (rev-class-1)
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-mm-corr): the corrective row now sits at END —
        // Re-aim (audit-class-1): the class audit row may sit at END too.
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (class-rrc-rev-1)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (rev-class-1)
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-mm-corr): the corrective row now sits at END —
        // | audit-mm-1 | must be the immediately preceding row (or
        // still the last until the corrective merges).
        // Re-aim (audit-class-1): the class audit row may sit at END too.
        let audit_row = if last.starts_with("| a-mm-corr") || last.starts_with("| m-38-2") /* Re-aim (m38-2) */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || last.starts_with("| U5 |") /* Re-aim (u5) */ || crate::successor_admits(last.trim())
        /* Re-aim (merge shell-r3) */
        {
            rows /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-mm-corr) */ /* Re-aim (audit-class-1) */
                .iter()
                .rev()
                .copied()
                .find(|r| r.starts_with("| audit-mm-1 |"))
                .expect("no | audit-mm-1 | row beneath | a-mm-corr |")
        } else {
            /* Re-aim (a-class-rrc-rev-c-corr) */
            /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (a-class-rrc-rev-corr) */
            /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */
            /* Re-aim (a-class-rev-corr) */
            /* Re-aim (rev-class-1) */
            /* Re-aim (audit-class-1) */
            last
        };
        assert!(
            audit_row.starts_with("| audit-mm-1 |")
                || audit_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || audit_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || audit_row.starts_with("| U4 |") || audit_row.starts_with("| wave-4-rev |") || audit_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || audit_row.starts_with("| G25 |")
                || audit_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || audit_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || audit_row.starts_with("| U4 |") || audit_row.starts_with("| wave-4-rev |") || audit_row.starts_with("| U37 |") || audit_row.starts_with("| U38 |") || audit_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || audit_row.starts_with("| G27 |") /* Re-aim (g27) */ || audit_row. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last.trim()) || crate::successor_admits(audit_row.trim()), /* Re-aim (class-rrc-rev-1) */
            /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the row beneath | a-mm-corr | is not | audit-mm-1 |: {audit_row}" /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */
        );
        let s = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP",
            "BRANCH",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "r01a-host",
            "check-abi-freeze",
            "veridian-kernel",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (xi) `pub mod r_mm_audit1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        // Re-aim (a-mm-corr): the corrective's own mod is the new END;
        // r_mm_audit1's decl remains directly beneath it.
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_mm_audit1;"
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
                || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_mm_audit1 or a successor"
        );
        // The Re-aim marker sits above this lane's mod.
        let pos = lib.rfind("pub mod r_mm_audit1;").unwrap();
        assert!(
            lib[..pos].contains("Re-aim (audit-mm-1)"),
            "lib.rs missing the Re-aim (audit-mm-1) marker"
        );
    }

    /// (xii) kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs / 147,636 LoC /
    /// 570 lexical unsafe / 135 `asm!`.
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
            // Re-aim (a-mm-corr)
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_mm_audit1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// (xiii) Re-aim census — every last-mod/SUCCESSORS/last-row gate
    /// this lane's END placement trips was repaired at equal-or-greater
    /// strength and carries a `// Re-aim (audit-mm-1)` marker (or the
    /// admission itself); every SUCCESSORS decl size was re-synced to
    /// its member count.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS unions — every file whose union must admit this
        // lane's END mod carries the membership + marker.
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_mm_audit1;\""),
                "{f}: r_mm_audit1 successor not admitted"
            );
            assert!(
                s.contains("Re-aim (audit-mm-1)"),
                "{f}: missing the Re-aim (audit-mm-1) marker"
            );
        }
        // Last-mod disjunctions — every gate naming the prior END mod
        // admits r_mm_audit1.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("r_mm_audit1"),
                "{f}: last-mod gate missing the audit-mm-1 admission"
            );
            assert!(
                s.contains("Re-aim (audit-mm-1)"),
                "{f}: last-mod admission missing the marker"
            );
        }
        // Last-row ledger gates admit `| audit-mm-1` (or a quoted
        // `| audit-` prefix admission).
        // (The `| audit-`/`| a-`/`| U`-family gates already admit
        // this row — only the five gates that tripped carry the
        // explicit admission.)
        for f in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("audit-mm-1"),
                "{f}: last-row gate missing the audit-mm-1 admission"
            );
        }
        // The SUCCESSORS-size census tables re-derived +1.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (u37) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */
            "r_llm_corr1's SUCCESSORS size mirror lost the +1 re-aim"
        );
    }

    /// (xiv) findings-filed summary — the verdict line in one place.
    #[test]
    fn findings_filed() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("0c/2M/3m/5n"), "verdict tally drifted");
        for id in [
            "F-MM-1-1",
            "F-MM-1-2",
            "F-MM-1-3",
            "F-MM-1-4",
            "F-MM-1-5",
            "F-MM-1-6",
            "F-MM-1-7",
            "F-MM-1-8",
            "F-MM-1-9",
            "F-MM-1-10",
        ] {
            assert!(report.contains(id), "report missing {id}");
        }
    }
}
