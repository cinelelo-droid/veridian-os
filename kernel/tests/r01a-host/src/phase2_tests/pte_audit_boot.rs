//! Lane 6 (Boot/QEMU reliability, orch2) — PTE W+X audit follow-through.
//!
//! Exercises the production `veridian_shared::pte_audit` walk (included by
//! path in the host harness) against mock tables that mirror the CURRENT
//! bootloader page tables in `bootloader/src/paging.rs` as adopted by the
//! kernel (`vmm::init_from_current`, `kernel/src/mm/mod.rs` step 1):
//!
//! - identity map 0..4 GiB of 2 MiB huge leaves, PRESENT|WRITABLE, no NX
//!   (`paging.rs:59-69`);
//! - higher-half kernel window, same flags (`paging.rs:82-85`);
//! - `pd_extra` 1 GiB alias of phys 0, same flags (`paging.rs:93-102`).
//!
//! Characterization pins (today's adopted tables ARE W+X, F-BH2-3 /
//! A-BOOT-1-3): the step-4.5 cleanup in `mm::init` clears only identity
//! PDPT entries 1..=3 (1..4 GiB), leaving 0..1 GiB, the kernel window and
//! the `pd_extra` alias W+X. The NX-fixed shape must audit clean on all
//! three ranges — that is the executable target for the QEMU-gated fix
//! (EFER.NXE + re-tighten + unmap `pd_extra`; see `pte_audit.rs` module
//! doc). Also covers levels the shared-crate tests do not: 1 GiB PDPT
//! huge leaves, 4 KiB PT leaves, and ranges clipped inside a huge leaf.
//! No boot is claimed: QEMU is absent on this host.

use crate::pte_audit::{
    audit_virt_range, AuditSummary, TableReader, WxnViolation, IDENTITY_MAP_END,
    KERNEL_VIRT_BASE, PD_EXTRA_BASE, PD_EXTRA_END,
};
use std::boxed::Box;
use std::collections::HashMap;
use std::vec::Vec;

const P: u64 = 1 << 0;
const W: u64 = 1 << 1;
const H: u64 = 1 << 7;
const NX: u64 = 1 << 63;
const HUGE2M: u64 = 2 * 1024 * 1024;

struct Mock {
    tables: HashMap<u64, Box<[u64; 512]>>,
    next: u64,
}

impl Mock {
    fn new() -> Self {
        Self {
            tables: HashMap::new(),
            next: 0x20_0000,
        }
    }

    fn alloc(&mut self, entries: &[(usize, u64)]) -> u64 {
        let phys = self.next;
        self.next += 0x1000;
        let mut table = Box::new([0u64; 512]);
        for &(i, e) in entries {
            table[i] = e;
        }
        self.tables.insert(phys, table);
        phys
    }

    fn reader(&self) -> impl TableReader + '_ {
        |phys: u64, index: usize| self.tables.get(&phys).map(|t| t[index])
    }
}

fn audit(
    m: &Mock,
    pml4: u64,
    start: u64,
    end: u64,
) -> (AuditSummary, Vec<WxnViolation>) {
    let reader = m.reader();
    let mut out = vec![WxnViolation { virt: 0, entry: 0 }; 4096];
    let summary = audit_virt_range(&reader, pml4, start, end, &mut out);
    out.truncate(summary.stored);
    (summary, out)
}

/// Bootloader-shaped tables (`bootloader/src/paging.rs` today).
/// `nx` adds the NX bit to every leaf (the fixed shape); `step45`
/// applies the `mm::init` step-4.5 cleanup (identity PDPT[1..=3] = 0).
fn boot_tables(nx: bool, step45: bool) -> (Mock, u64) {
    let leaf = |phys: u64| phys | P | W | H | if nx { NX } else { 0 };
    let mut m = Mock::new();
    let kernel_phys = 0x200000u64;

    let id_pds: Vec<u64> = (0..4)
        .map(|k| {
            let entries: Vec<(usize, u64)> =
                (0..512).map(|i| (i, leaf((k * 512 + i as u64) * HUGE2M))).collect();
            m.alloc(&entries)
        })
        .collect();
    let mut id_entries: Vec<(usize, u64)> =
        (0..4).map(|k| (k as usize, id_pds[k as usize] | P | W)).collect();
    if step45 {
        // mm/mod.rs step 4.5: pdpt.entries[1..=3] = 0 (1 GiB..4 GiB gone).
        id_entries.retain(|&(i, _)| i == 0);
    }
    let id_pdpt = m.alloc(&id_entries);

    // Kernel window: 4 huge leaves (8 MiB window), then holes.
    let kw_entries: Vec<(usize, u64)> =
        (0..4).map(|i| (i, leaf(kernel_phys + i as u64 * HUGE2M))).collect();
    let kw_pd = m.alloc(&kw_entries);
    // pd_extra alias: phys 0..1 GiB again at the next PDPT slot.
    let extra_entries: Vec<(usize, u64)> =
        (0..512).map(|i| (i, leaf(i as u64 * HUGE2M))).collect();
    let extra_pd = m.alloc(&extra_entries);

    let kw_pdpt = m.alloc(&[(510, kw_pd | P | W), (511, extra_pd | P | W)]);
    let pml4 = m.alloc(&[(0, id_pdpt | P | W), (511, kw_pdpt | P | W)]);
    (m, pml4)
}

#[test]
fn adopted_boot_tables_are_wx_without_nx() {
    // Pinned exposure: as built by paging.rs today (no NX anywhere), the
    // kernel-adopted PML4 is W+X on every mapped leaf in all three ranges.
    let (m, pml4) = boot_tables(false, false);

    let (id, id_out) = audit(&m, pml4, 0, IDENTITY_MAP_END);
    assert_eq!(id.violations, 2048, "4 GiB / 2 MiB leaves");
    assert!(!id.is_clean());
    assert_eq!(id_out[0].virt, 0x0);
    assert_eq!(id_out[0].entry, P | W | H);
    assert_eq!(id_out[2047].virt, 0xFFE0_0000);

    let kw_end = KERNEL_VIRT_BASE + 4 * HUGE2M;
    let (kw, kw_out) = audit(&m, pml4, KERNEL_VIRT_BASE, kw_end);
    assert_eq!(kw.violations, 4);
    assert_eq!(kw_out[0].virt, KERNEL_VIRT_BASE);
    assert_eq!(kw_out[0].phys(), 0x200000);

    let (ex, ex_out) = audit(&m, pml4, PD_EXTRA_BASE, PD_EXTRA_END);
    assert_eq!(ex.violations, 512, "1 GiB / 2 MiB alias leaves");
    assert_eq!(ex_out[0].virt, PD_EXTRA_BASE);
    assert_eq!(ex_out[0].phys(), 0x0, "alias maps phys 0");
}

#[test]
fn step45_cleanup_leaves_first_gib_wx() {
    // mm::init step 4.5 removes identity 1..4 GiB only. The remaining
    // 0..1 GiB identity leaves (512) stay W+X; cleanup must not be
    // mistaken for a clean identity map.
    let (m, pml4) = boot_tables(false, true);
    let (id, id_out) = audit(&m, pml4, 0, IDENTITY_MAP_END);
    assert_eq!(id.violations, 512);
    assert!(!id.is_clean());
    assert_eq!(id_out[511].virt, 0x3FE0_0000, "last leaf below 1 GiB");
    assert!(id_out.iter().all(|v| v.virt < (1u64 << 30)));
}

#[test]
fn nx_fixed_boot_tables_audit_clean() {
    // Target shape for the QEMU-gated fix: NX on every leaf (plus the
    // step-4.5 cleanup). All three ranges must report PASS-clean.
    let (m, pml4) = boot_tables(true, true);
    for (start, end) in [
        (0u64, IDENTITY_MAP_END),
        (KERNEL_VIRT_BASE, PD_EXTRA_BASE),
        (PD_EXTRA_BASE, PD_EXTRA_END),
    ] {
        let (summary, found) = audit(&m, pml4, start, end);
        assert_eq!(summary.violations, 0, "range {start:#x}-{end:#x}");
        assert_eq!(summary.unreadable_tables, 0);
        assert!(summary.is_clean());
        assert!(found.is_empty());
    }
}

#[test]
fn gib_huge_and_4k_pt_leaves_are_audited() {
    // Levels the shared tests do not reach: a 1 GiB PDPT huge leaf and
    // 4 KiB PT leaves under a PD. Intermediates stay P|W (never flagged).
    let mut m = Mock::new();
    let pt = m.alloc(&[
        (5, 0x5000 | P | W),       // W+X 4 KiB leaf
        (6, 0x6000 | P | W | NX),  // clean
        (7, 0x7000 | P),           // read-only executable: clean
    ]);
    let pd = m.alloc(&[(3, pt | P | W)]);
    let pdpt = m.alloc(&[
        (0, 0x4000_0000 | P | W | H), // 1 GiB huge W+X leaf at virt 0
        (1, pd | P | W),
    ]);
    let pml4 = m.alloc(&[(0, pdpt | P | W)]);

    let (summary, out) = audit(&m, pml4, 0, 2 * (1u64 << 30));
    assert_eq!(summary.violations, 2);
    assert_eq!(summary.unreadable_tables, 0);
    assert_eq!(out[0].virt, 0x0);
    assert_eq!(out[0].phys(), 0x4000_0000);
    // PD index 3 (6 MiB into the second GiB) + PT index 5 (5 * 4 KiB).
    assert_eq!(out[1].virt, 0x4000_0000 + 3 * HUGE2M + 5 * 4096);
    assert_eq!(out[1].phys(), 0x5000);
}

#[test]
fn ranges_clipped_inside_a_huge_leaf_report_the_leaf_once() {
    let mut m = Mock::new();
    let pd = m.alloc(&[
        (0, 0u64 | P | W | H),            // W+X leaf covering 0..2 MiB
        (1, HUGE2M | P | W | H | NX),     // clean leaf covering 2..4 MiB
    ]);
    let pdpt = m.alloc(&[(0, pd | P | W)]);
    let pml4 = m.alloc(&[(0, pdpt | P | W)]);

    // Wholly inside leaf 0: one violation, reported at the leaf base.
    let (s, out) = audit(&m, pml4, 0x10_0000, 0x18_0000);
    assert_eq!(s.violations, 1);
    assert_eq!(out[0].virt, 0x0);

    // Straddling the leaf0/leaf1 boundary: only leaf 0 is W+X.
    let (s, _) = audit(&m, pml4, 0x1F_F000, 0x20_1000);
    assert_eq!(s.violations, 1);

    // Wholly inside the NX-clean leaf 1: nothing.
    let (s, _) = audit(&m, pml4, 0x20_0000, 0x40_0000);
    assert_eq!(s.violations, 0);
    assert!(s.is_clean());
}
