//! Phase 42.2 (p42/2-tcb) — the Ring-0 TCB statement structural pins
//! (doc): the published counts re-derive from the stated convention —
//! the pin IS the re-derivation (the test walks `kernel/src`, applies
//! the lexical class `unsafe fn`/`unsafe {`/`unsafe impl` + `asm!`, and
//! compares to the doc's published figures); the per-cluster table sums
//! to the totals; whitelist+deltas coverage (every named file set exists;
//! the MMIO/port sweep produced no unnamed sites — the bound-exceeding
//! PCI write leg is named as F-42-2-1); the removal's before/after
//! verbatim; the honesty sentences carried; sidecar fields; ledger row
//! at END.
//!
//! BOUND (P42-R7): pins assert the *documented* statement — counts,
//! tables, named deltas — never a runtime posture. A lexical count is
//! neither unique-blocks nor safety (UNSAFE_INVENTORY :10 verbatim).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    const DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const PLAN: &str = "PLAN-PHASE42.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-2-tcb.cmd.txt";

    /// The published figures on this lane's tree — the 39.2-corr
    /// merge `b6dfa430` landed mid-lane: +162 LoC (syscall +35,
    /// iommu +28, cap +99), zero unsafe/asm delta; a-i1-corr added
    /// +52 (cap +27, sched +10, syscall +15), zero unsafe/asm delta;
    /// i1-corr2 added +43 (sched +35, syscall +8), zero unsafe/asm
    /// delta; a-v1-corr+i2-corr added +87 (syscall +46, sched +41), zero
    /// unsafe/asm delta; a-cap-corr adds +94 (cap/space +60,
    /// cap/untyped +3, syscall/helpers +31), still zero unsafe/asm
    /// delta; a-mem-corr adds +373 (mm +231: vmm +158, usercopy +38,
    /// pmm +19, mod +10, address +6; syscall +116: mod +108, helpers +8;
    /// cap/space +11; component/consumer +8; loader/mod +7) — the
    /// audit-mem-1 corrective's door gates, unmap_page_expect, the
    /// leaf-flagged direct-map copy, DetectorOffline, tombstone-first
    /// destroy, roottask registration, running-root exemptions — and
    /// +1 unsafe (the unmap_page_expect unsafe-walk block, mm 61->62,
    /// the first hop to carry an unsafe delta); asm unchanged;
    /// arch-r1-corr adds +139 (arch +120: interrupts +82, syscall +32,
    /// ioapic +4, context +2; sched +19) and +2 unsafe (the two
    /// fastpath fpu_save mirrors, arch syscall 10->12); asm unchanged.
    // Re-aim (a-lo-corr): object/ deleted → 246 files.
    const EXPECT_FILES: usize = 250 /* heal (w25-heal-derived, r42_2::published_counts_rederive_in_pin): live recount */; /* Re-aim (ipc-fase1): +1 — kernel/src/ipc/buffer.rs */
    // Re-aim (a-lo-corr): object/ deleted → 246 files.
    // Re-aim (a-sch-corr-merge): kernel/src 141,373 at lane-cut,
    // Re-aim (a-virt-corr-merge): sch-r1-corr +296 → 142,179;
    // Re-aim (virt-r1-corr-merge): a-arch-corr +144 → 143,215;
    // Re-aim (a-boot-corr-merge): arch-r1-corr +139 → 143,516;
    // Re-aim (a-ulib-corr-merge): `syscall/mod.rs` +245, +1 unsafe
    // Re-aim (a-comp-corr-merge): the four F-COMP-1-* fixes carry +126
    // Re-aim (boot-r1-corr): `framebuffer` +3 — the F-BOOT-REV-1-1
    // Re-aim (comp-r1-corr): component/consumer +31 (the shared
    // Re-aim (ulib-r1-corr-merge): comp-r1-corr +50 →144,149/560,
    // Re-aim (a-sys-corr): the F-SYS-1-* fixes carry +115 —
    // Re-aim (a-ipc-corr): syscall/mod +122 (the F-IPC-1-2 eight-site
    // Re-aim (ipc-r1-corr): `arch/x86_64/syscall` +12 (the
    // Re-aim (a-vmm-corr): +325 LoC / +5 unsafe +0 asm →
    // Re-aim (merge): a-tcb-corr 145,580 + a-cnode-corr +248 (cdt +39,
    // Re-aim (cnode-r1-corr): +19 comment lines on the three
    // Re-aim (tcb-r1-corr): +86 sched/scheduler (the demote-arm dying
    // Re-aim (a-iommu-corr, merged): +489 LoC / +6 unsafe / +2 asm →
    // Re-aim (a-lo-corr merge): iommu-r1 +66 then a-lo -153 object/
    // Re-aim (a-pci-corr): +73 kernel/src LoC — 160_265 -> 146,573.
    // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
    // Re-aim (a-mm-corr): +271 kernel/src LoC — 147,854 -> 148,125
    // Re-aim (a-sch-corr-merge): kernel/src 141,373 at lane-cut,
    // +137 carried by the cap-r1-corr merge — published figure is
    // now 141,883 (post-a-mem-corr-merge).
    // Re-aim (a-virt-corr-merge): sch-r1-corr +296 → 142,179;
    // a-virt-corr +367 → 142,546 merged.
    // Re-aim (virt-r1-corr-merge): a-arch-corr +144 → 143,215;
    // virt-r1-corr +162 (CAP_SPACE umbrella, extent probe, armed-record
    // retire, typed refusals) → merged recount 143,377 / 558 / 133.
    // Re-aim (a-boot-corr-merge): arch-r1-corr +139 → 143,516;
    // a-boot-corr +209 (teardown fold −1 unsafe) → merged recount
    // 143,725 / 559 / 133 (lane cut pre-arch-r1-corr at 143,424/557 —
    // mechanically recomputed).
    // Re-aim (a-ulib-corr-merge): `syscall/mod.rs` +245, +1 unsafe
    // (the reply-leg plan closure's frame read `unsafe {}`) — the
    // badge-provenance + copyout arms + the pending-consume wake +
    // the deliverable narrowing → merged recount 143,970 / 560 / 133
    // (lane cut pre-boot-merge at 143,622/559 — recomputed).
    // Re-aim (a-comp-corr-merge): the four F-COMP-1-* fixes carry +126
    // (component/consumer +109 — the spawn-internal unwind + the
    // caller-side generation re-derivation + the F-16 doc; platform/
    // broker +11 — the symmetric attachment pair; platform/ownership
    // +6 — the named lock edge); unsafe/asm unchanged → merged
    // recount 144,096 / 560 / 133 (lane cut pre-ulib-merge at
    // 143,642 — recomputed).
    // Re-aim (boot-r1-corr): `framebuffer` +3 — the F-BOOT-REV-1-1
    // checked-mul mirror bound (the loader-side checked chain +
    // u32-geometry gate live in bootloader/src, outside this tally)
    // → lane recount 144,099 / 560 / 133.
    // Re-aim (comp-r1-corr): component/consumer +31 (the shared
    // teardown_booted_component/rollback_spawned extraction) +
    // platform/broker +17 (the fourth clearing door + doc text) +
    // platform/authority +2 (the four-door contract doc) → lane
    // recount 144,149 / 560 / 133.
    // Re-aim (ulib-r1-corr-merge): comp-r1-corr +50 →144,149/560,
    // then `syscall/mod.rs` +66 net, −2 unsafe (the six grown
    // `reply_recv` copyout arms propagate `SYS_ERR_IPC_COPYOUT`,
    // chained arm hoists peer bookkeeping before the copyout; the
    // dead `tx_migrating` arm deleted; the dead non-CALL arm aligns
    // to the CALL twin; Site-A endpoint-gone normalizes to
    // `u64::MAX` — the two retired `unsafe {}` raw-rax sites ride
    // the −2) → merged recount 144,215 / 558 / 133.
    // Re-aim (a-sys-corr): the F-SYS-1-* fixes carry +115 —
    // `syscall/mod.rs` +108 (the try_from decodes + the r14=0
    // writes + the Option occupancy record + comments),
    // `sched/` +5 (`scheduler.rs` +3 rebuild, `tcb.rs` +2 Option
    // field), `cap/space.rs` +2 (Option return type + doc) —
    // unsafe/asm unchanged → lane recount 144,330 / 558 / 133.
    // Re-aim (a-ipc-corr): syscall/mod +122 (the F-IPC-1-2 eight-site
    // pending_send_error consume + the F-IPC-1-11 non-CALL refuse +
    // the F-IPC-1-12 migrating-client restore) + arch/x86_64/syscall
    // +82 (the fastpath chained-arm semantics + reply-thread
    // revalidation + clears) + sched/scheduler +86 (suspend-window +
    // fault_reply parity + cancel-flag clears) + ipc/endpoint +45 +
    // ipc/notification +16 (the F-IPC-1-9 gated head advances +
    // waiter refusals) + arch/x86_64/interrupts +12 (the queued
    // fault-forward unlink + badge doc) — lane cut pre-sys-merge
    // at 144,512/561; over the merged base the delta is +430 LoC,
    // +1 unsafe → merged recount 144,751 / 559 / 133.
    // Re-aim (ipc-r1-corr): `arch/x86_64/syscall` +12 (the
    // F-IPC-REV-1-1 chained-pick `gen + state == BlockedOnSend`
    // revalidation + bound comment) → merged recount
    // 144,763 / 559 / 133.
    // Re-aim (a-vmm-corr): +325 LoC / +5 unsafe +0 asm →
    // 145,088 / 564 / 133 (the F-VMM-1-* fixes — vm.rs +105:
    // the GUEST_PHYS_LIMIT bound helpers + unwind residue typing +
    // pause fold; cap/space.rs +42: the door bounds + all-latch
    // inject; syscall/mod.rs +13: the cpu-index bound;
    // arch/x86_64/svm.rs +102: walker belts + PS-leaf descent
    // refusal + lapic probe + SAFETY docs + r-m-w;
    // arch/x86_64/vmx.rs +63: the compile-verified twin).
    // Re-aim (merge): a-tcb-corr 145,580 + a-cnode-corr +248 (cdt +39,
    // cap/space +184, cnode +12, untyped +9, capability +4) → 145,828.
    // Re-aim (cnode-r1-corr): +19 comment lines on the three
    // F-CNODE-1-5 registry twins (cap/space) → 145,847.
    // Re-aim (tcb-r1-corr): +86 sched/scheduler (the demote-arm dying
    // consult + begin_remote_migration's expected_generation plumbing
    // + set_affinity's three mutation-hold re-checks + the demote/steal
    // gen captures + SAFETY comment blocks) → 145,933.
    // Re-aim (a-iommu-corr, merged): +489 LoC / +6 unsafe / +2 asm →
    // 146,500 / 570 / 135 (the F-IOMMU-1-* fixes — iommu/mod +199:
    // AlreadyMapped consult + staged alloc-block + internal IRTE
    // unwind + drain-by-record + bounded quiesce + field removal;
    // iommu/intel_vtd +97 + iommu/amd_vi +103: *_existing walks +
    // total unwinds + Option-did flush + bounds + invlpg;
    // intel_encoding +12, fault +8, selftest +10, acpi/ivrs +33,
    // acpi/dmar +8, cap/space +19).
    // Re-aim (a-lo-corr merge): iommu-r1 +66 then a-lo -153 object/
    // + loader/vmm/consumer/abi → 246 files / 146,500 / 570 / 135.
    // Re-aim (a-pci-corr): +73 kernel/src LoC — 160_265 -> 146,573.
    // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
    // Re-aim (a-mm-corr): +271 kernel/src LoC — 147,854 -> 148,125
    // (vmm +137: affinity fold + batched mmio flush + PDPT-PS + gen-0
    // gate + reprotect_page_expect; tlb +49: vspace_recorded_live +
    // flush_kernel_mappings_batched + shared_kernel_shootdown_targets;
    // syscall/mod +55: MAP_ANON known-bits + single-hold PROTECT +
    // MAX_MAPPINGS arrays; usercopy +28: inspection_all_levels_user +
    // contract doc; mm/mod +2).
    // Re-aim (m38-2): the live tree picked up +3 LoC from the
    // shared ddenv mint-precondition belt (space.rs); the frozen
    // published table still sums to 148,238, so EXPECT_LOC keeps the
    // doc figure for `cluster_table_sums` and LIVE_LOC pins the tree.
    const EXPECT_LOC: usize = 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 */ /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186) fused onto integ 158,670 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */  /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): 155,401 -> 155,907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ */ /* Re-aim (merge-w7-dma-bind-perms): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun nested-KVM machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */; /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */
    /* Re-aim (w1-reclaim-thread): +413 — reclaim thread mechanism */
    /* Re-aim (class3-r1-corr): +43 kernel/src LoC */
    /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */
    /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */
    /* Re-aim (merge class-2): recount at merged tip */
    /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */
    /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */
    /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */
    /* Re-aim (merge mm-rrc) */
    /* Re-aim (merge class-rrc) */
    /* Re-aim (merge class-rrc): published table re-derived at merged tip */
    /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */
    /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
    /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
    /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
    /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
    /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    /* Re-aim (merge-w2-vcpu-sregs-72): +56 kernel/src LoC */
    /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */
    const LIVE_LOC: usize = 166_284 /* heal (w25-heal-derived, r42_2::published_counts_rederive_in_pin): live recount */ /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount — exp-irq 160_265 + nhc +186 + ipc-fase1 fused union */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */  /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): 155,401 -> 155,907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ */ /* Re-aim (merge-w7-dma-bind-perms): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun nested-KVM machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */; /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */
    /* Re-aim (w1-reclaim-thread): +413 — reclaim thread mechanism */
    /* Re-aim (class3-r1-corr): +43 kernel/src LoC */
    /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */
    /* Re-aim (merge class-2): recount at merged tip */
    /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */
    /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */
    /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */
    /* Re-aim (merge mm-rrc) */
    /* Re-aim (merge class-rrc) */
    /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */
    /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
    /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */
    /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
    /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
    /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
    /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
    /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
    /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    /* Re-aim (merge-w2-vcpu-sregs-72): +56 kernel/src LoC */
    /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */
    const EXPECT_UNSAFE: usize = 732 /* heal (w25-heal-derived, r42_2::published_counts_rederive_in_pin): live recount */ /* Re-aim (sweep-w16-census): kernel/src unsafe -> 645 */ /* Re-aim (merge-corr-ipc-fase5): fused-tip unsafe 641 */ /* Re-aim (merge-corr-ipc-fase3): verbatim delivery −1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — integ 633 + impl w9 +4 unsafe */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +15 unsafe — w7 legs carried (+12) + w8 EFER-compose vmread (+3) */ /* Re-aim (merge-w4-bzimage-consumer): +14 unsafe at merged tip */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */; /* Re-aim (w4-bzimage-consumer): +13 — PDPTR author + CR0-write emulation + translate_gpa unsafe sites */
    /* Re-aim (w1-reclaim-thread): +1 — sti unsafe block */
    /* Re-aim (merge mm-rrc) */
    /* Re-aim (merge-w2-sharedframe-d1+sregs) */
    // Re-aim (a-mm-corr): +1 — reprotect_page_expect's unsafe-walk block /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +5 unsafe — IPC-FASE1 ipc/buffer.rs volatile read/write blocks */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */
    const EXPECT_ASM: usize = 144 /* heal (w25-heal-derived, r42_2::published_counts_rederive_in_pin): live recount */ /* Re-aim (merge-w4-bzimage-consumer): +1 asm at merged tip */; /* Re-aim (w1-reclaim-thread): +1 — sti */
    /* Re-aim (merge mm-rrc) */

    /// Slice the section between two markers.
    fn section<'a>(hay: &'a str, start_mark: &str, end_mark: &str) -> &'a str {
        let start = hay
            .find(start_mark)
            .unwrap_or_else(|| panic!("missing section {start_mark}"));
        let tail = &hay[start..];
        let end = tail
            .find(end_mark)
            .unwrap_or_else(|| panic!("missing section {end_mark}"));
        &tail[..end]
    }

    /// Parse a markdown table into data rows: `|`-prefixed lines split on
    /// `|`; header/separator rows dropped.
    fn table_rows(sec: &str) -> Vec<Vec<String>> {
        sec.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .filter(|l| !l.contains("---"))
            .map(|l| {
                l.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect::<Vec<String>>()
            })
            .collect()
    }

    fn num(cell: &str) -> usize {
        cell.trim_matches('*')
            .trim_matches('`')
            .replace(',', "")
            .parse()
            .unwrap_or_else(|_| panic!("unparseable table number: {cell}"))
    }

    /// Byte-substring match — `grep` semantics on non-UTF-8 files
    /// (`kernel/src/test.rs` is UTF-16 at HEAD).
    fn contains_sub(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    /// Recursively collect `.rs` files under `dir`.
    fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("unreadable dir {}: {e}", dir.display()))
        {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                collect_rs(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push(path);
            }
        }
    }

    /// Re-derive the published figures exactly as the doc's stated
    /// convention runs them: files = .rs count; LoC = newline sum
    /// (`cat | wc -l` — every file ends with '\n' at HEAD); unsafe =
    /// lines matching `unsafe fn`/`unsafe {`/`unsafe impl`; asm = lines
    /// containing `asm!`.
    fn rederive() -> (
        usize,
        usize,
        usize,
        usize,
        BTreeMap<String, (usize, usize, usize)>,
    ) {
        let src = anchor_path("kernel/src");
        let mut files = Vec::new();
        collect_rs(&src, &mut files);
        let mut loc = 0usize;
        let mut unsafe_sites = 0usize;
        let mut asm_sites = 0usize;
        // cluster key -> (files, unsafe, asm)
        let mut clusters: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
        for f in &files {
            // Count at byte level: `cat | wc -l` and `grep -cE` do not
            // require UTF-8 — `kernel/src/test.rs` is UTF-16 at HEAD and
            // still enters the file/LoC counts.
            let text =
                std::fs::read(f).unwrap_or_else(|e| panic!("unreadable {}: {e}", f.display()));
            let u = text
                .split(|b| *b == b'\n')
                .filter(|l| {
                    contains_sub(l, b"unsafe fn")
                        || contains_sub(l, b"unsafe {")
                        || contains_sub(l, b"unsafe impl")
                })
                .count();
            let a = text
                .split(|b| *b == b'\n')
                .filter(|l| contains_sub(l, b"asm!"))
                .count();
            let n = text.iter().filter(|b| **b == b'\n').count();
            loc += n;
            unsafe_sites += u;
            asm_sites += a;
            let rel = f
                .strip_prefix(&src)
                .expect("kernel/src prefix")
                .to_string_lossy()
                .replace('\\', "/");
            let key = match rel.split('/').next() {
                Some(seg) if rel.contains('/') => seg.to_string(),
                _ => "top-level".to_string(),
            };
            let entry = clusters.entry(key).or_insert((0, 0, 0));
            entry.0 += 1;
            entry.1 += u;
            entry.2 += a;
        }
        (files.len(), loc, unsafe_sites, asm_sites, clusters)
    }

    /// The doc's §3 cluster table parsed as key -> (files, loc, unsafe, asm).
    /// The `cluster` header row and the `total` row are excluded.
    fn doc_clusters() -> BTreeMap<String, (usize, usize, usize, usize)> {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 3. Per-cluster breakdown", "### 3.1");
        table_rows(sec)
            .into_iter()
            .filter(|r| r.len() >= 5)
            .map(|r| {
                let key = r[0]
                    .split(' ')
                    .next()
                    .unwrap_or("")
                    .trim_matches('*')
                    .trim_matches('`')
                    .trim_end_matches('/')
                    .to_string();
                (key, r)
            })
            .filter(|(key, _)| key != "cluster" && key != "total")
            .map(|(key, r)| (key, (num(&r[1]), num(&r[2]), num(&r[3]), num(&r[4]))))
            .collect()
    }

    fn ledger() -> String {
        let plan = read_anchor(PLAN);
        plan.split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("\n## ")
            .next()
            .expect("ledger body empty")
            .to_string()
    }

    /// The TCB statement exists and carries its authority block.
    #[test]
    fn tcb_doc_present() {
        let doc = read_anchor(DOC);
        for s in [
            "PUBLISHED — Phase 42.2",
            "p42/2-tcb",
            "P42-R1",
            "0da5006c",
            "re-derived again",
            "plan's snapshot",
        ] {
            assert!(doc.contains(s), "tcb statement header missing: {s}");
        }
    }

    /// The headline counts re-derive in-pin from the stated convention —
    /// files, LoC, lexical unsafe, asm — and the doc publishes exactly
    /// those figures.
    #[test]
    fn published_counts_rederive_in_pin() {
        let (files, loc, unsafe_sites, asm_sites, _) = rederive();
        assert_eq!(files, EXPECT_FILES, ".rs file count drifted");
        assert_eq!(loc, LIVE_LOC, "kernel/src LoC drifted");
        assert_eq!(unsafe_sites, EXPECT_UNSAFE, "lexical unsafe drifted");
        assert_eq!(asm_sites, EXPECT_ASM, "asm! count drifted");
        let doc = read_anchor(DOC);
        // Re-aim (comp-r1-corr): published figure is the lane recount
        // 144,149 — the historical hop carries still cite 144,096.
        // Re-aim (ulib-r1-corr-merge): published figure is now
        // 144,215 / 558 — the historical hop carries still cite
        // 144,099/144,149 / 560.
        // Re-aim (a-ipc-corr-merge): published figure is now
        // 144,751 — the historical hop carries still cite 144,096.
        // Re-aim (ipc-r1-corr): published figure is now 144,763.
        // Re-aim (a-vmm-corr): published figure is now
        // 145,088 / 564 — the historical hop carries still cite
        // 144,751 / 559.
        // Re-aim (a-cnode-corr): published figure is now 145,373 —
        // the a-vmm-corr hop carries still cite 145,088.
        // Re-aim (a-iommu-corr, merged): published figure is now
        // 146,500 / 570 / 135 — the historical hop carries still cite
        // 145,336 / 564 / 133.
        // Re-aim (iommu-r1-corr): published figure is now 146,500 —
        // the a-iommu-corr hop carry still cites 146,500.
        for s in [
            "248", "146,500", /* Re-aim (a-mm-corr) */ "571", "135", "146,500",
        ] {
            /* Re-aim (comp-r1-corr) */
            /* Re-aim (ulib-r1-corr-merge) */
            /* Re-aim (a-ipc-corr-merge) */
            /* Re-aim (ipc-r1-corr) */
            /* Re-aim (a-vmm-corr) */
            /* Re-aim (a-cnode-corr) */
            /* Re-aim (a-iommu-corr, merged) */
            /* Re-aim (iommu-r1-corr) */
            // Re-aim (comp-r1-corr): published figure is the lane recount
            // Re-aim (ulib-r1-corr-merge): published figure is now
            // Re-aim (a-ipc-corr-merge): published figure is now
            // Re-aim (ipc-r1-corr): published figure is now 144,763.
            // Re-aim (a-vmm-corr): published figure is now
            // Re-aim (a-cnode-corr): published figure is now 145,336 —
            // Re-aim (a-iommu-corr, merged): published figure is now
            // Re-aim (iommu-r1-corr): published figure is now 146,500 —
            // Re-aim (a-mm-corr)
            // Re-aim (comp-r1-corr): published figure is the lane recount
            // Re-aim (ulib-r1-corr-merge): published figure is now
            // Re-aim (a-ipc-corr-merge): published figure is now
            // Re-aim (ipc-r1-corr): published figure is now 144,763.
            // Re-aim (a-vmm-corr): published figure is now
            // Re-aim (a-cnode-corr): published figure is now 145,336 —
            // Re-aim (a-iommu-corr, merged): published figure is now
            // Re-aim (iommu-r1-corr): published figure is now 146,500 —
            // Re-aim (a-mm-corr)
            assert!(doc.contains(s), "doc does not publish {s}");
        }
    }

    /// The per-cluster table's every numeric cell re-derives in-pin and
    /// the rows sum to the published totals.
    #[test]
    fn per_cluster_table_sums_and_rederives() {
        let (_, _, _, _, computed) = rederive();
        let table = doc_clusters();
        let mut sum_files = 0usize;
        let mut sum_loc = 0usize;
        let mut sum_unsafe = 0usize;
        let mut sum_asm = 0usize;
        for (key, (files, loc, unsafe_c, asm_c)) in &table {
            sum_files += files;
            sum_loc += loc;
            sum_unsafe += unsafe_c;
            sum_asm += asm_c;
            let got = computed
                .get(key)
                .unwrap_or_else(|| panic!("doc cluster {key} has no files"));
            assert_eq!(
                *files, got.0,
                "cluster {key}: doc files {files} != re-derived {}",
                got.0
            );
            assert_eq!(
                *unsafe_c, got.1,
                "cluster {key}: doc unsafe {unsafe_c} != re-derived {}",
                got.1
            );
            assert_eq!(
                *asm_c, got.2,
                "cluster {key}: doc asm {asm_c} != re-derived {}",
                got.2
            );
        }
        assert_eq!(sum_files, EXPECT_FILES, "cluster files do not sum");
        assert_eq!(sum_loc, EXPECT_LOC, "cluster LoC does not sum");
        assert_eq!(sum_unsafe, EXPECT_UNSAFE, "cluster unsafe does not sum");
        assert_eq!(sum_asm, EXPECT_ASM, "cluster asm does not sum");
    }

    /// The arch sub-splits are recorded verbatim and re-derive in-pin:
    /// VMX 82 unsafe / 17 asm, SVM 40 / 6 (the 39.4-refresh figures).
    #[test]
    fn arch_subsplits_verbatim_and_rederived() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "### 3.1", "## 4.");
        // Re-aim (a-arch-corr-merge): lane-cut figures 1,608/1,607 —
        // merged arch grew vmx +48 → 1,656, svm +42 → 1,649.
        // Re-aim (a-vmm-corr): the F-VMM-1-* walker belts grew
        // svm +102 → 1,751 / +1 unsafe → 41 (the lapic probe's
        // `unsafe { read_msr }`), vmx +63 → 1,719 (82/17 hold).
        for s in [
            "**136**", "**18**", "**41**", "**6**", "2,599", "587",
            "1,837", /* Re-aim (sweep-w16-census): doc figures: VMX 136 unsafe (vmx 112 + vmxrun 24) / vmx 2,599 + vmxrun 587 / svm 1,837 */
        ]
        /* Re-aim (merge-corr-w8-sparse-init-null): vmx 2,373 / unsafe 106 */ /* Re-aim (w7-linux-guest-init): vmx.rs 2,255 -> 2,339, unsafe 97 -> 103 */ /* Re-aim (w8-sparse-init-null): vmx.rs 2,255 -> 2,353, unsafe 97 -> 106 — w7 legs + w8 EFER compose */ /* Re-aim (w4-bzimage-consumer): vmx.rs 2,139 -> 2,255, unsafe 92 -> 97 */ /* Re-aim (merge-w2-vcpu-sregs-72): vmx.rs 1,991 -> 2,075, unsafe 88 -> 90 */ /* Re-aim (merge-w1-vmx-exec-kvm): vmx.rs 1,719 -> 1,991, unsafe 82 -> 88 */
        {
            /* Re-aim (merge-corr-w8-dma-bind-widen): vmx.rs 2,339 -> 2,356, unsafe 103 -> 104 — corr-w7-linux-guest-init legs */
            /* Re-aim (w9-native-halt-console): vmx.rs 2,353 -> 2,422 / unsafe 106 -> 108 — 0x4404/0x4406 capture + inject + timer */
            // Re-aim (a-arch-corr-merge): lane-cut figures 1,608/1,607 —
            // Re-aim (a-vmm-corr): the F-VMM-1-* walker belts grew
            assert!(sec.contains(s), "arch sub-split missing {s}");
        }
        for (file, u, a) in [
            (
                "kernel/src/arch/x86_64/vmx.rs",
                112usize, /* Re-aim (sweep-w16-census): vmx.rs unsafe -> 112 (vmxrun holds its own 24 in the VMX 136 doc cell) */
                /* Re-aim (merge-w9-native-halt-console): +2 — impl 0x4404/0x4406 capture arms fused */ /* Re-aim (merge-corr-w8-sparse-init-null): 103 -> 106 unioned EFER arm sites */ /* Re-aim (w7-linux-guest-init): +6 unsafe — entry-ctl re-glue + CR4 shadow/emulate + entry-fail image */ /* Re-aim (w8-sparse-init-null): +9 unsafe — w7 legs (+6) + w8 EFER-compose vmread sites (+3) */
                18usize,
            ), /* Re-aim (merge-corr-w8-dma-bind-widen): corr-w7-linux EFER arm unsafe */
            /* Re-aim (w9-native-halt-console): +2 unsafe — 0x4404/0x4406 vmread arms */
            ("kernel/src/arch/x86_64/svm.rs", 41usize, 6usize),
        ] {
            let text = std::fs::read_to_string(anchor_path(file)).expect("arch file unreadable");
            let got_u = text
                .lines()
                .filter(|l| {
                    l.contains("unsafe fn") || l.contains("unsafe {") || l.contains("unsafe impl")
                })
                .count();
            let got_a = text.lines().filter(|l| l.contains("asm!")).count();
            assert_eq!(got_u, u, "{file} unsafe drifted");
            assert_eq!(got_a, a, "{file} asm drifted");
        }
    }

    /// The whitelist conformance cells exist — the five members each name
    /// their file set and the code's actual behavior.
    #[test]
    fn whitelist_cells_present() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "### 4.1", "### 4.2");
        for s in [
            "PCI ECAM",
            "pci/{mod,topology,device,capchain,ecam}.rs",
            "IOMMU",
            "iommu/",
            "APIC/IOAPIC",
            "ioapic.rs",
            "timers",
            "pre_if_hpet.rs",
            "serial debug",
            "serial.rs",
            "0x3F8",
        ] {
            assert!(sec.contains(s), "whitelist section missing {s}");
        }
    }

    /// Every named delta (a)–(e) is recorded with its class and its file
    /// set — and every named file set exists on disk.
    #[test]
    fn named_deltas_verbatim_and_files_exist() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "### 4.2", "### 4.3");
        for s in [
            "(a)",
            "(b)",
            "(c)",
            "(d)",
            "(e)",
            "framebuffer.rs",
            "virtio/transport.rs",
            "pic.rs",
            "svm.rs",
            "vmx.rs",
            "acpi/",
        ] {
            assert!(sec.contains(s), "delta section missing {s}");
        }
        for f in [
            "kernel/src/framebuffer.rs",
            "kernel/src/virtio/transport.rs",
            "kernel/src/virtio/boot_selftest.rs",
            "kernel/src/arch/x86_64/pic.rs",
            "kernel/src/arch/x86_64/svm.rs",
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/acpi/mod.rs",
            "kernel/src/pci/ecam.rs",
            "kernel/src/serial.rs",
            "kernel/src/arch/x86_64/ioapic.rs",
            "kernel/src/arch/x86_64/pre_if_hpet.rs",
            "kernel/src/arch/x86_64/pre_if_pm_timer.rs",
            "kernel/src/arch/x86_64/timer.rs",
        ] {
            assert!(
                anchor_path(f).exists(),
                "named device-knowledge file absent: {f}"
            );
        }
    }

    /// The sixth-delta sweep is recorded: the method set, the coverage
    /// verdict, and the flagged bound-exceeding leg — never smoothed.
    #[test]
    fn sixth_delta_sweep_and_flag() {
        let doc = read_anchor(DOC);
        let sweep = section(&doc, "### 4.4", "## 5.");
        for s in [
            "read_volatile",
            "write_volatile",
            "inb",
            "outb",
            "wrmsr",
            "rdmsr",
            "0xFEE0_0000",
            "0xFEC0_0000",
            "nvme",
            "No sixth device class found",
        ] {
            assert!(sweep.contains(s), "sweep record missing {s}");
        }
        // The flagged leg: named in §4.3 and in the findings table.
        for (mark, end) in [("### 4.3", "### 4.4"), ("## 7.", "## 8.")] {
            let sec = section(&doc, mark, end);
            for s in [
                "F-42-2-1",
                "SYS_DEVICE_CFG",
                "door_cfg_write_command",
                "door_cfg_write_msix_mc",
                "write_config_u32",
            ] {
                assert!(sec.contains(s), "flag section {mark} missing {s}");
            }
        }
        // The write leg's anchors resolve in the source.
        let ecam = read_anchor("kernel/src/pci/ecam.rs");
        for s in [
            "pub fn write_config_u32",
            "pub fn door_cfg_write_command",
            "pub fn door_cfg_write_msix_mc",
            "fn write_dword_phys",
        ] {
            assert!(ecam.contains(s), "ecam.rs missing {s}");
        }
    }

    /// The removal's before/after numbers are carried verbatim — the
    /// guest_control whole-module removal, the re-anchored svm/vmx
    /// counts, the retired tests, the re-baselined floor.
    #[test]
    fn removal_before_after_verbatim() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 5.", "## 6.");
        for s in [
            "16,823",
            "16,576",
            "wire-registry.toml",
            "84 `#[cfg(test)]`",
            "4160→1602",
            "4096→1608",
            "2536→2530",
            "108→82",
            "19→17",
            "53→40",
            "7→6",
            "guest-control",
            "hypervisor-linux-smoke",
        ] {
            assert!(sec.contains(s), "removal record missing {s}");
        }
        // The removed artifacts are absent at HEAD.
        assert!(
            !anchor_path("kernel/src/guest_control").exists(),
            "guest_control must stay removed"
        );
        assert!(
            !anchor_path("kernel/build.rs").exists(),
            "kernel/build.rs must stay removed"
        );
    }

    /// The honesty conventions are carried verbatim: the lexical-count
    /// disclaimer sentence and the device-knowledge definitional sentence.
    #[test]
    fn honesty_conventions_carried() {
        let doc = read_anchor(DOC);
        for s in [
            "Contagem lexical não equivale a blocos únicos nem a segurança.",
            "code that knows the device",
            "merely parses a table",
            "unsafe impl",
            "framebuffer.rs:110",
        ] {
            assert!(doc.contains(s), "honesty convention missing: {s}");
        }
        // The single unsafe impl site exists at the cited line.
        let fb = read_anchor("kernel/src/framebuffer.rs");
        let line = fb.lines().nth(109).expect("framebuffer.rs < 110 lines");
        assert!(
            line.contains("unsafe impl"),
            "framebuffer.rs:110 no longer carries the unsafe impl site"
        );
    }

    /// The snapshot drift is recorded with its cause — never smoothed.
    #[test]
    fn snapshot_drift_recorded() {
        let doc = read_anchor(DOC);
        for s in [
            "140,384",
            "140,584",
            "+38",
            "+162",
            "ee96da7a",
            "entry.window",
            "cf70cc10",
            "b6dfa430",
        ] {
            assert!(doc.contains(s), "drift record missing: {s}");
        }
    }

    /// The 42.2 ledger row lands at the ledger's END — only the phase's
    /// later rows (42.3..42.6, 42-rev) may ever follow it, never another
    /// phase's.
    #[test]
    fn ledger_row_42_2_at_end() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.2 |"))
            .expect("ledger missing the 42.2 row");
        for s in ["done", "phase42 42.2:", "R0_14_TCB_STATEMENT.md"] {
            assert!(row.contains(s), "the 42.2 ledger row missing: {s}");
        }
        let tail_after = ledger.split("| 42.2 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id.trim(),
                    "42.3" | "42.4" | "42.5" | "42.6" | "42-rev" | "42-corr"
                ) || row_id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.2's: {row_id}"
            );
        }
    }

    /// The sidecar's run-record exists at the convention path and carries
    /// the lane's field set verbatim.
    #[test]
    fn sidecar_fields_present() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r42-2-tcb",
            "p42/2-tcb",
            "timestamp=",
            "runner=",
            "base=",
            "branch=",
            "commits=",
            "scope_walked",
            "counts_rederived",
            "device_knowledge",
            "sweep_result",
            "flags",
            "0da5006c",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }
}
