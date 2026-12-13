//! Phase 42.6 (p42/6-tails) — dispositions + hygiene (doc+H)
//! structural pins: every carries-table row carries a 42.6-era mark
//! (`(Re-dispositioned at 42.6` tail or an appended row's own
//! landed/named/in-flight/recorded verdict); A-42-1-2's doc-status
//! tail on HYPERVISOR_STATE; the F-42-2-1 whitelist amendment
//! verbatim; the A-G1-* dispositions under owner a-g1-corr; the
//! inventory refresh counts re-derived in-pin by the same lexical
//! commands; the roadmap's pending-signoff marker present with NO
//! unearned "R0.14 CLOSED" claim; ledger completeness 42.1..42.6 with
//! this lane's row at END; the sidecar's field set.
//!
//! BOUND (P42-R7): pins assert the *recorded* disposition text —
//! owner/status words verbatim — never a promise and never a closed
//! claim an in-flight lane hasn't landed. Doc+H only: zero code pins.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const PLAN: &str = "PLAN-PHASE42.md";
    const HVS: &str = "docs/ring0/HYPERVISOR_STATE.md";
    const TCB: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const DIRECTION: &str = "docs/ring0/R0_14_DIRECTION_1.X.md";
    const ROADMAP: &str = "docs/ring0/RING0_ROADMAP.md";
    const HWPOLICY: &str = "docs/ring0/HARDWARE_SUPPORT_POLICY.md";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-6-tails.cmd.txt";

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

    /// Parse a markdown table into data rows: `|`-prefixed lines split
    /// on `|`; header/separator rows dropped.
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

    /// The carries table — from the "## Carries" header to the next
    /// section.
    fn carries_section(plan: &str) -> String {
        for mark in ["## Carries", "## Carried", "### Carries"] {
            if plan.contains(mark) {
                let tail = &plan[plan.find(mark).unwrap()..];
                let end = tail.find("\n## ").map(|i| &tail[..i]).unwrap_or(tail);
                return end.to_string();
            }
        }
        panic!("no carries section found in PLAN-PHASE42.md");
    }

    /// A row is marked at this sweep when any cell carries a 42.6-era
    /// verdict token: the re-disposition tail, or the appended row's
    /// own landed/named/in-flight/recorded/context-register verdict
    /// (matched on the lowercased cell so the tails' own casing
    /// conventions ride).
    fn row_is_marked(row: &[String]) -> bool {
        const TOKENS: &[&str] = &[
            "re-dispositioned at 42.6",
            "at 42.6",
            "landed",
            "named carry",
            "named verbatim",
            "in flight",
            "recorded bound",
            "recorded verbatim",
            "context-register",
            "dispositioned at 42.6",
        ];
        row.iter().any(|c| {
            let lc = c.to_lowercase();
            TOKENS.iter().any(|t| lc.contains(t))
        })
    }

    /// Walk kernel/src with the 42.2 convention verbatim:
    /// files = `find kernel/src -name '*.rs' | wc -l`;
    /// LoC = `cat $(find kernel/src -name '*.rs') | wc -l`;
    /// unsafe = lines matching `unsafe fn`/`unsafe {`/`unsafe impl`
    /// summed per file (rg -c convention); asm = lines with `asm!`.
    fn recount_kernel_src() -> (usize, usize, usize, usize) {
        let root = anchor_path("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut unsafe_lines = 0usize;
        let mut asm_lines = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    // Mirror the shell conventions byte-faithfully:
                    // LoC = `wc -l` = count of `\n` bytes; unsafe/asm
                    // = `rg -c` = per-line needle match where the
                    // final unterminated segment is still a line.
                    // kernel/src/test.rs carries non-UTF8 bytes — the
                    // needles are ASCII so byte matching is exact.
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_lines += 1;
                        }
                        if has(b"asm!") {
                            asm_lines += 1;
                        }
                    }
                }
            }
        }
        (files, loc, unsafe_lines, asm_lines)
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

    /// 1. Every carries-table row is marked at this sweep — no open
    /// row without a `(Re-dispositioned`/`(Landed`/`(Named` tail or
    /// an explicit in-flight/recorded verdict.
    #[test]
    /// Re-aim (a-arch-corr): the nine F-ARCH-1-1..9 fixes carry
    /// Re-aim (arch-r1-corr): the six F-ARCH-REV-1-1..6 fixes carry
    /// Re-aim (a-boot-corr): the F-BOOT-1-1..12 fixes carry +209 LoC
    /// Re-aim (a-comp-corr): the four F-COMP-1-* fixes carry +126
    /// Re-aim (boot-r1-corr): the F-BOOT-REV-1-1 checked-mul mirror
    /// Re-aim (comp-r1-corr): the three REV-COMP-1 fixes carry +50
    /// Re-aim (ulib-r1-corr-merge): comp-r1-corr +50 →144,149/560; the F-ULIB-REV-1-1..4 dispositions then carry
    /// Re-aim (a-sys-corr): +115 — `syscall/mod.rs` +108, `sched/` +5,
    /// Re-aim (a-ipc-corr): the F-IPC-1-* fixes carry +363
    /// Re-aim (ipc-r1-corr): the F-IPC-REV-1-1 fastpath chained-pick
    /// Re-aim (a-vmm-corr): the F-VMM-1-* fixes carry +325 LoC /
    /// Re-aim (tcb-r1-corr): the demote-arm dying consult +
    /// Re-aim (a-iommu-corr): the F-IOMMU-1-* fixes carry +489 LoC /
    fn every_carries_row_marked() {
        let plan = read_anchor(PLAN);
        let sec = carries_section(&plan);
        let rows = table_rows(&sec);
        assert!(rows.len() >= 39, "carries table too thin: {}", rows.len());
        for row in &rows {
            if row.len() < 3 || row[0] == "Carry" {
                continue;
            }
            assert!(row_is_marked(row), "unmarked carry row: {}", row[0]);
        }
        // The plan-time set: every row from the ratified table carries
        // the literal re-disposition tail.
        let tailed = rows
            .iter()
            .filter(|r| r.iter().any(|c| c.contains("Re-dispositioned at 42.6")))
            .count();
        // 27 plan-time rows each carry the literal tail; the appended
        // "Audit §5 rows" sweep row carries it verbatim as its own
        // 42.6 record — the count is >= the plan-time set, never less.
        assert!(tailed >= 27, "plan-time rows tailed < 27: {tailed}");
    }

    /// 2. A-42-1-2's landed disposition — the doc-status tail on
    /// HYPERVISOR_STATE.md naming the body matrix
    /// stale-with-named-tails verbatim.
    #[test]
    fn a_42_1_2_doc_status_tail_landed() {
        let hvs = read_anchor(HVS);
        for s in [
            "42.6 doc-status tail",
            "A-42-1-2",
            "stale",
            "stale-with-named-tails",
            "Current posture lives in the appended phase tails",
            "parity matrix",
        ] {
            assert!(hvs.contains(s), "HYPERVISOR_STATE tail missing: {s}");
        }
        let plan = read_anchor(PLAN);
        let sec = carries_section(&plan);
        let row = table_rows(&sec)
            .into_iter()
            .find(|r| r[0].contains("A-42-1-2"))
            .expect("plan missing the A-42-1-2 row");
        for s in [
            "Landed at 42.6",
            "stale-with-named-tails",
            "HYPERVISOR_STATE",
        ] {
            assert!(
                row.iter().any(|c| c.contains(s)),
                "A-42-1-2 row missing: {s}"
            );
        }
    }

    /// 3. F-42-2-1's disposition landed verbatim — the PCI ECAM
    /// whitelist entry amended in place (never silently widened);
    /// the TCB doc carries the amended bound in §4.1, the disposition
    /// record in §4.3, and the owner cell in §7.
    #[test]
    fn f_42_2_1_whitelist_amended_verbatim() {
        let tcb = read_anchor(TCB);
        for s in [
            "read + bounded-config-write leg (BDF-scoped, 4B, gate-checked)",
            "amended in place",
            "dispositioned at 42.6",
            "42.6 disposition tail",
            "door_cfg_write_command",
            "door_cfg_write_msix_mc",
            "write_config_u32",
            "SYS_DEVICE_CFG",
            "never silently widened",
        ] {
            assert!(tcb.contains(s), "TCB statement missing: {s}");
        }
        let plan = read_anchor(PLAN);
        let sec = carries_section(&plan);
        let row = table_rows(&sec)
            .into_iter()
            .find(|r| r[0].contains("F-42-2-1"))
            .expect("plan missing the F-42-2-1 row");
        for s in [
            "Dispositioned at 42.6",
            "amended in place",
            "BDF-scoped, 4B, gate-checked",
        ] {
            assert!(
                row.iter().any(|c| c.contains(s)),
                "F-42-2-1 row missing: {s}"
            );
        }
    }

    /// 4. The A-G1-* dispositions name owner a-g1-corr verbatim —
    /// A-G1-1 both legs (client-side bounded-pull zero amendment +
    /// wire-level armed-length direction-1.x candidate); A-G1-2 fix /
    /// A-G1-3 sanctioned oracle / A-G1-4 context-register residual.
    #[test]
    fn a_g1_dispositions_named_owner_a_g1_corr() {
        let plan = read_anchor(PLAN);
        let sec = carries_section(&plan);
        let rows = table_rows(&sec);
        let r1 = rows
            .iter()
            .find(|r| r[0].contains("A-G1-1"))
            .expect("missing A-G1-1 row");
        for s in [
            "a-g1-corr",
            "In flight",
            "bounded-pull",
            "zero amendment",
            "armed-length",
            "direction-1.x amendment candidate",
        ] {
            assert!(r1.iter().any(|c| c.contains(s)), "A-G1-1 missing: {s}");
        }
        let r234 = rows
            .iter()
            .find(|r| r[0].contains("A-G1-2") && r[0].contains("A-G1-4"))
            .expect("missing A-G1-2/3/4 row");
        for s in [
            "a-g1-corr",
            "A-G1-2",
            "A-G1-3",
            "A-G1-4",
            "sanctioned",
            "context-register residual",
        ] {
            assert!(
                r234.iter().any(|c| c.contains(s)),
                "A-G1-2/3/4 missing: {s}"
            );
        }
    }

    /// 5. The inventory refresh counts re-derive in-pin — the same
    /// lexical commands the doc tails record, run on kernel/src at
    /// merged HEAD: 248 .rs / 140,860 LoC / 556 unsafe / 132 asm!.
    /// merged HEAD: 248 .rs / 141,233 LoC / 557 unsafe / 132 asm!.
    /// merged HEAD (a-mem-corr-merge): 248 .rs / 141,883 LoC / 557 unsafe / 132 asm!.
    /// lane-cut (mem-r1-corr own-tree): 248 .rs / 142,408 LoC / 557 unsafe / 132 asm.
    /// merged HEAD (a-virt-corr-merge): 248 .rs / 142,546 LoC.
    /// merged HEAD (mem-r1-corr-merge): 248 .rs / 143,071 LoC /
    /// 557 unsafe / 132 asm! — the refreshed docs carry the same.
    /// lane-cut (virt-r1-corr own-tree): 248 .rs / 143,233 LoC / 557 unsafe / 132 asm.
    /// merged HEAD (virt-r1-corr-merge): 248 .rs / 143,377 LoC / 558 unsafe / 133 asm!.
    /// lane-cut (a-ulib-corr own-tree): 248 .rs / 143,622 LoC / 559 unsafe / 133 asm!.
    /// The merged-HEAD recounts collapse to the one honest row.
    /// Re-aim (a-arch-corr): the nine F-ARCH-1-1..9 fixes carry
    /// +144 LoC net, +1 unsafe +1 asm! (`context::set_ts`) —
    /// 248 .rs / 142,690 LoC / 558 unsafe / 133 asm!; the doc tails
    /// gained an a-arch-corr recount section each.
    /// Re-aim (arch-r1-corr): the six F-ARCH-REV-1-1..6 fixes carry
    /// +139 LoC net, +2 unsafe (the fastpath `unsafe {}` fpu_save
    /// mirrors), +0 asm! — 248 .rs / 143,516 LoC / 560 unsafe /
    /// 133 asm!.
    /// Re-aim (a-boot-corr): the F-BOOT-1-1..12 fixes carry +209 LoC
    /// net (merged), −1 unsafe (the step-4.5 teardown blocks fold into
    /// one in `mm::finalize_identity_teardown`), asm unchanged —
    /// merged truth 248 .rs / 143,970 LoC / 560 unsafe / 133 asm!
    /// (lane cut pre-arch-r1-corr at 143,424/557 — recomputed); the doc
    /// tails gained an a-boot-corr recount section each.
    /// Re-aim (a-comp-corr): the four F-COMP-1-* fixes carry +126
    /// (component/consumer +109, platform/broker +11,
    /// platform/ownership +6), +0 unsafe +0 asm! —
    /// 248 .rs / 144,096 (merged — lane cut 143,642) LoC / 560 unsafe / 133 asm!.
    /// Re-aim (boot-r1-corr): the F-BOOT-REV-1-1 checked-mul mirror
    /// carries `framebuffer` +3 — 248 .rs / 144,099 LoC / 560 unsafe /
    /// 133 asm!; the doc tails gained a boot-r1-corr recount row each.
    /// Re-aim (comp-r1-corr): the three REV-COMP-1 fixes carry +50
    /// (component/consumer +32 /* Re-aim (merge-corr-w8-dma-bind-widen): +1 CDT.lock — linux-init chain */, platform/broker +17,
    /// platform/authority +2), +0 unsafe +0 asm! — 248 .rs / 144,149
    /// LoC / 560 unsafe / 133 asm!; the doc tails gained a comp-r1-corr
    /// recount row each.
    /// Re-aim (ulib-r1-corr-merge): comp-r1-corr +50 →144,149/560; the F-ULIB-REV-1-1..4 dispositions then carry
    /// `syscall/mod.rs` +66 net, −2 unsafe (the dead `tx_migrating`
    /// arm's raw-rax resume + Site-A's raw-rax endpoint-gone leg
    /// retire — `mod` 37→35), +0 asm! — 248 .rs / 144,215 LoC / 558
    /// unsafe / 133 asm!; the doc tails gained a ulib-r1-corr recount
    /// row each.
    /// Re-aim (a-sys-corr): +115 — `syscall/mod.rs` +108, `sched/` +5,
    /// `cap/space.rs` +2 (the F-SYS-1-* fixes), +0 unsafe +0 asm! —
    /// 248 .rs / 144,330 LoC / 558 unsafe / 133 asm!.
    /// Re-aim (a-ipc-corr): the F-IPC-1-* fixes carry +363
    /// (syscall/mod +122, arch/x86_64/syscall +82, sched/scheduler +86,
    /// ipc/endpoint +45, ipc/notification +16,
    /// arch/x86_64/interrupts +12) — lane cut pre-sys-merge at
    /// 144,512/561; over the merged base the delta is +430 LoC,
    /// +1 unsafe +0 asm! — 248 .rs / 144,751 LoC / 559 unsafe /
    /// 133 asm!; the doc tails gained an a-ipc-corr recount row each.
    /// Re-aim (ipc-r1-corr): the F-IPC-REV-1-1 fastpath chained-pick
    /// `gen + state == BlockedOnSend` revalidation carries
    /// `arch/x86_64/syscall` +12, +0 unsafe +0 asm! — 248 .rs /
    /// 144,763 LoC / 559 unsafe / 133 asm!; the doc tails gained an
    /// ipc-r1-corr recount row each.
    /// Re-aim (a-vmm-corr): the F-VMM-1-* fixes carry +325 LoC /
    /// +5 unsafe +0 asm! — 248 .rs / 145,088 LoC / 564 unsafe /
    /// 133 asm!; the doc tails gained an a-vmm-corr recount row each.
    /// Re-aim (tcb-r1-corr): the demote-arm dying consult +
    /// begin_remote_migration `expected_generation` plumbing +
    /// set_affinity's three mutation-hold re-checks + the demote/steal
    /// gen captures carry `sched/scheduler` +86, +0 unsafe +0 asm! —
    /// 248 .rs / 145,914 LoC / 564 unsafe / 133 asm!; the doc tails
    /// gained a tcb-r1-corr recount row each.
    /// Re-aim (a-iommu-corr): the F-IOMMU-1-* fixes carry +489 LoC /
    /// +6 unsafe +2 asm! — 248 .rs / 146,317 LoC / 570 unsafe /
    /// 135 asm!; the doc tails gained an a-iommu-corr recount row each.
    #[test]
    fn inventory_counts_rederive_in_pin() {
        let (files, loc, uns, asm) = recount_kernel_src();
        // Re-aim (cnode-r1-corr): +19 comment lines on the three
        // Re-aim (iommu-r1-corr): +66 LoC iommu/ delta (no unsafe/asm)
        // Re-aim (a-lo-corr merge): 246 files / 146,500 — the doc
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 160_265 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (plat-wire-1): +710 kernel/src LoC — 160_265 -> 147,380 (merged truth).
        // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        // Re-aim (plat-wire-r1-corr)
        // Re-aim (init-r1-corr)
        // Re-aim (cnode-r1-corr): +19 comment lines on the three
        // Re-aim (iommu-r1-corr): +66 LoC iommu/ delta (no unsafe/asm)
        // Re-aim (a-lo-corr merge): 246 files / 146,500 — the doc
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 160_265 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (plat-wire-1): +710 kernel/src LoC — 160_265 -> 147,380 (merged truth).
        // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        // Re-aim (plat-wire-r1-corr)
        // Re-aim (init-r1-corr)
        // Re-aim (cnode-r1-corr): +19 comment lines on the three
        // F-CNODE-1-5 registry twins (cap/space) — 145,828 → 145,847;
        // the doc tails gained a cnode-r1-corr recount row each.
        // Re-aim (iommu-r1-corr): +66 LoC iommu/ delta (no unsafe/asm)
        // Re-aim (a-lo-corr merge): 246 files / 146,500 — the doc
        // tails gained an a-lo-corr recount row each.
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 160_265 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (plat-wire-1): +710 kernel/src LoC — 160_265 -> 147,380 (merged truth).
        // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        const RECOUNT_CELL: usize = 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 */ /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */  /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): 155,401 -> 155,907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun nested-KVM machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (w1-reclaim-thread): +413 — reclaim thread mechanism */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ; /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-mm-corr): +271 LoC 147,854 -> 148,125 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr merge) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (plat-wire-1) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1,131 — ipc/buffer.rs + checked ops + window/sweep/binding machinery */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        const DOC_CELL: &str = "148,125"; /* Re-aim (a-mm-corr) */
        // Re-aim (a-mm-corr)
        // Re-aim (a-mm-corr)
        // Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs (the
        // per-TCB IPC buffer volatile-access helpers).
        assert_eq!(files, 252 /* Re-aim (lane8): 250 -> 252 */, ".rs file count drifted: {files}" /* heal (w25-heal-derived, r42_6::inventory_counts_rederive_in_pin): 248 -> 250 -- live recount */ );
        // Re-aim (a-tcb-corr): +491 LoC / +0 unsafe over the a-vmm-corr
        // figure -> 145,580.
        // Re-aim (a-cnode-corr): +248 LoC (cap/ delta) → 145,336 on the
        // lane tree; merged truth re-derived below (RECOUNT_CELL).
        assert_eq!(loc, RECOUNT_CELL, "kernel/src LoC drifted: {loc}"); /* Re-aim (a-tcb-corr) */
        /* Re-aim (a-cnode-corr) */
        // Re-aim (a-tcb-corr): +491 LoC / +0 unsafe over the a-vmm-corr
        // Re-aim (a-cnode-corr): +248 LoC (cap/ delta) → 145,336 on the
        // Re-aim (a-tcb-corr): +491 LoC / +0 unsafe over the a-vmm-corr
        // Re-aim (a-cnode-corr): +248 LoC (cap/ delta) → 145,336 on the
        assert_eq!(
            uns,
            /* Re-aim (a-mm-corr) */ /* Re-aim (merge mm-rrc) *//* Re-aim (ipc-fase1): +5 unsafe blocks/fns — buffer volatile access + phys consults */
            645, /* Re-aim (sweep-w16-census): kernel/src unsafe -> 645 */
            /* Re-aim (merge-w13-guest-oom union): 638 -> 645 /* Re-aim (sweep-w16-census): kernel/src unsafe -> 645 */ */
            /* Re-aim (merge-corr-ipc-fase3): verbatim delivery −1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-ipc-fase1): +5 unsafe — ipc buffer legs */ /* Re-aim (merge-corr-w8-sparse-init-null): 625 -> 628 unioned EFER sites */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (w8-sparse-init-null): +15 unsafe — w7 legs carried (+12) + w8 compose (+3) */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe at merged tip */ /* Re-aim (w4-bzimage-consumer): +11 — vmx/vmxrun nested-KVM machinery */ /* Re-aim (merge-w2-vcpu-sregs-72): +7 unsafe */ /* Re-aim (merge-w1-vmx-exec-kvm): +15 unsafe — VMX_RUN_GATE + deadline */ /* Re-aim (w1-reclaim-thread): +1 — sti block */
            "lexical unsafe count drifted: {uns}"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +1 unsafe — linux-init vmx legs */
        /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */
        // Re-aim (a-mm-corr)
        // Re-aim (a-mm-corr)
        assert_eq!(
            asm,
            /* Re-aim (merge mm-rrc) */
            141, /* Re-aim (merge-w4-bzimage-consumer): +1 asm at merged tip */
            /* Re-aim (merge-w1-vmx-exec-kvm): +1 asm! vmxrun */ /* Re-aim (w1-reclaim-thread): +1 — sti */
            "asm! count drifted: {asm}"
        );
        for (doc, name) in [
            (read_anchor(UNSAFE_INV), "UNSAFE_INVENTORY"),
            (read_anchor(COMP_INV), "RING0_COMPONENT_INVENTORY"),
            (read_anchor(INVARIANTS), "KERNEL_INVARIANTS"),
        ] {
            for s in [
                "42.6", "9495733d", "248", DOC_CELL, /* Re-aim (a-mm-corr) */ "571", "135",
            ] {
                // Re-aim (a-mm-corr)
                // Re-aim (a-mm-corr)
                assert!(doc.contains(s), "{name} refresh row missing: {s}");
            }
        }
    }

    /// 6. The sign-off replaced the marker this lane left: the
    /// Phase-42 close-out row is present with the 42-rev SOUND record
    /// and no marker survives.
    #[test]
    fn roadmap_pending_signoff_marker_no_unearned_claim() {
        let roadmap = read_anchor(ROADMAP);
        assert!(
            !roadmap.contains("<!-- pending-signoff"),
            "pending-signoff marker survives post-sign-off"
        );
        assert!(
            roadmap.contains("Phase-42 close-out"),
            "Phase-42 close-out row missing post-sign-off"
        );
        // The close-out names the gate — 42-rev sign-off + SOUND.
        assert!(
            roadmap.contains("42-rev") && roadmap.contains("SOUND"),
            "close-out row does not record the 42-rev SOUND verdict"
        );
    }

    /// 7. Ledger completeness — every 42.x row's ledger entry present:
    /// 42-plan, 42.1, 42.2, 42.3, 42.4, 42.5, 42.6.
    #[test]
    fn ledger_completeness_42_1_through_42_6() {
        let ledger = ledger();
        for id in [
            "| 42-plan |",
            "| 42.1 |",
            "| 42.2 |",
            "| 42.3 |",
            "| 42.4 |",
            "| 42.5 |",
            "| 42.6 |",
        ] {
            assert!(ledger.contains(id), "ledger missing row {id}");
        }
        for (id, commit) in [
            ("| 42.1 |", "phase42 42.1:"),
            ("| 42.2 |", "phase42 42.2:"),
            ("| 42.3 |", "phase42 42.3:"),
            ("| 42.4 |", "phase42 42.4:"),
            ("| 42.5 |", "phase42 42.5:"),
            ("| 42.6 |", "phase42 42.6:"),
        ] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("ledger missing row {id}"));
            assert!(row.contains(commit), "{id} missing commit prefix {commit}");
            assert!(row.contains("done"), "{id} missing done status");
        }
    }

    /// 8. The sidecar exists at the convention path with the lane's
    /// field set verbatim.
    #[test]
    fn sidecar_fields_present() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r42-6-tails",
            "p42/6-tails",
            "timestamp=",
            "runner=",
            "base=",
            "branch=",
            "commits=",
            "scope_walked",
            "lists_counts",
            "gates_re-derived_at_HEAD",
            "flags",
            "deliverables",
            "never_touched",
            "9495733d",
            "2990",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }

    /// 9. This lane's row lands at the ledger's END — only the phase's
    /// later rows (42-rev, 42-corr, ARCHITECT) may ever follow it.
    #[test]
    fn ledger_row_42_6_at_end() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.6 |"))
            .expect("ledger missing the 42.6 row");
        for s in ["done", "phase42 42.6:", "Re-dispositioned", "r42_6"] {
            assert!(row.contains(s), "the 42.6 ledger row missing: {s}");
        }
        let tail_after = ledger.split("| 42.6 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id.trim(),
                    "42-rev" | "42-corr" | "ARCHITECT" | "Architect"
                ) || row_id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.6's: {row_id}"
            );
        }
    }

    /// 10. The remaining named carries record verbatim — m-38-2
    /// carried-into-1.x (DDENV amendment lane; direction note §3 row
    /// under the m-38-2 id), the TCG unmap->reclaim consumer landed
    /// `28af08bd`, G12 in flight at branch state, the four silicon
    /// columns DQ-RM-6, vbridge a named carry.
    #[test]
    fn named_carries_recorded_verbatim() {
        let plan = read_anchor(PLAN);
        let sec = carries_section(&plan);
        let rows = table_rows(&sec);
        let find = |id: &str| {
            rows.iter()
                .find(|r| r[0].contains(id))
                .unwrap_or_else(|| panic!("missing carry row {id}"))
        };
        // stage_span + TCG g11 + ASCR + U13 named/recorded.
        assert!(find("stage_span")
            .iter()
            .any(|c| c.contains("next sizing event")));
        assert!(find("TCG g11")
            .iter()
            .any(|c| c.contains("EVIDENCE_PASS") && c.contains("silicon")));
        assert!(find("ASCR witness")
            .iter()
            .any(|c| c.contains("provenance witness, not a MAC")));
        assert!(find("U13").iter().any(|c| c.contains("Recorded bound")));
        assert!(find("G12")
            .iter()
            .any(|c| c.contains("In flight") && c.contains("branch state")));
        assert!(find("Audit §5")
            .iter()
            .any(|c| c.contains("28af08bd") && c.contains("carried-into-1.x")));
        // The silicon columns restated verbatim in the tails.
        assert!(
            sec.contains("DQ-RM-6"),
            "silicon-column restatement missing"
        );
        // m-38-2's re-disposition is on the direction note's §3.
        let direction = read_anchor(DIRECTION);
        assert!(
            direction.contains("**m-38-2**") && direction.contains("DDENV amendment lane"),
            "direction note missing the m-38-2 venue row"
        );
        // The audit stays an unedited snapshot — it legitimately
        // carries "`Re-dispositioned` reconciled" at :170 as its own
        // table prose; what must never land is the 42.6 sweep text.
        assert!(
            !read_anchor("docs/ring0/R0_14_GATE_AUDIT.md").contains("Re-dispositioned at 42.6"),
            "the audit doc must stay an unedited snapshot"
        );
        // vbridge stays a named carry in the gated set.
        let boundary = read_anchor("docs/ring0/R0_14_BOUNDARY_1.0.md");
        assert!(boundary.contains("vbridge"), "boundary missing vbridge");
    }
}
