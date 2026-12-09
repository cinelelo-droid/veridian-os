//! # Debug serial PTE audit: W+X (writable-without-NX) scan.
//!
//! Validation tool for the Wave-4 boot page-table follow-up (EFER.NXE +
//! re-tighten + unmap `pd_extra` alias, QEMU-gated). Walks a 4-level x86_64
//! page table and reports leaf mappings that are PRESENT + WRITABLE without
//! the NO_EXECUTE bit (NX, bit 63) inside caller-given virtual ranges
//! (kernel window, `pd_extra` alias, identity map).
//!
//! The walk is abstracted over [`TableReader`] (trait; blanket-implemented
//! for `Fn(u64, usize) -> Option<u64>` closures) so host tests can feed MOCK
//! tables while the guest later backs it with direct-map/identity reads.
//! Only leaf mappings are ever flagged: intermediate table entries are
//! PRESENT + WRITABLE by construction and are descended, never reported.
//! The walk is hierarchical (one step per table entry covering the range,
//! one report per offending leaf), so auditing the full 4 GiB identity map
//! costs O(tables), not O(pages), and serial output stays short.
//!
//! ## QEMU follow-up integration (NOT wired here — no guest call site)
//!
//! 1. Gate the call behind a QEMU/debug flag; ship it OFF by default.
//! 2. Invoke at the end of `kernel/src/mm/mod.rs::init` — post-mm-init
//!    (after the step-4.5 identity cleanup + CR3 reload and the step-7
//!    self-tests) and pre-userland (before scheduler/userland bring-up) —
//!    with a `TableReader` over the active PML4 (`vmm::active_pml4()`)
//!    resolving table bytes via `DIRECT_MAP_OFFSET` (up by then).
//! 3. Audit, in order: kernel window (`KERNEL_VIRT_BASE`, length from the
//!    boot window/`BootInfo`), `pd_extra` (`PD_EXTRA_BASE..PD_EXTRA_END`),
//!    identity (`0..IDENTITY_MAP_END`); emit each via [`write_report`]
//!    to serial through a small `core::fmt::Write` shim over `SERIAL`.
//! 4. Expected serial output per range on a fixed table:
//!    `[PTE-AUDIT] <label> <start>-<end>: 0 W+X violation(s), 0 unreadable
//!    table(s)` followed by `[PTE-AUDIT] <label>: PASS`. A pre-fix table
//!    instead lists one `[PTE-AUDIT] VIOL virt=.. phys=.. entry=..` line per
//!    offending leaf and ends with `FAIL`.
//! 5. Prerequisite: EFER.NXE = 1 (part of the Wave-4 fix), otherwise the CPU
//!    ignores NX bits; the audit reports bit state regardless. Treat
//!    `unreadable_tables > 0` as INCONCLUSIVE (fail closed): never claim
//!    PASS when part of a range could not be read.

// ─── PTE bits and range constants ─────────────────────────────────────────

const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITABLE: u64 = 1 << 1;
const PTE_HUGE: u64 = 1 << 7;
const PTE_NX: u64 = 1 << 63;

/// Physical-address field of a PTE (bits 12–51).
const PTE_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// First virtual address of the higher-half kernel mapping created by
/// `bootloader/src/paging.rs` (`KERNEL_VIRT_BASE` there).
pub const KERNEL_VIRT_BASE: u64 = 0xFFFF_FFFF_8000_0000;

/// One PDPT span (1 GiB): size of the kernel window slot and the `pd_extra`
/// alias slot.
pub const PDPT_SPAN: u64 = 1 << 30;

/// End-exclusive bound of the bootloader identity map (first 4 GiB).
pub const IDENTITY_MAP_END: u64 = 1 << 32;

/// Virtual range of the `pd_extra` 1 GiB alias: the PDPT slot right after the
/// kernel window's slot (`pdpt_idx + 1` in `bootloader/src/paging.rs`).
pub const PD_EXTRA_BASE: u64 = KERNEL_VIRT_BASE + PDPT_SPAN;
/// End-exclusive bound of the `pd_extra` alias range.
///
/// The alias slot is the last PDPT slot of the higher half, so it runs to the
/// top of canonical address space (exclusive 2^64, unrepresentable in `u64`);
/// the bound saturates at `u64::MAX`, which still visits the top page because
/// the walk is leaf-granular.
pub const PD_EXTRA_END: u64 = u64::MAX;

const _: () = assert!((KERNEL_VIRT_BASE & (PDPT_SPAN - 1)) == 0);

// ─── Table reader abstraction ─────────────────────────────────────────────

/// Reads one raw 64-bit entry (`index < 512`) from the page table at physical
/// address `table_phys`. Returns `None` when the table cannot be read; the
/// audit then skips that subtree and counts it in
/// [`AuditSummary::unreadable_tables`] (fail closed, never silent).
pub trait TableReader {
    /// Read entry `index` of the table at `table_phys`.
    fn read_entry(&self, table_phys: u64, index: usize) -> Option<u64>;
}

/// Closures work directly as readers (used by the host tests with MOCK
/// tables); the guest implements the trait on a direct-map/identity reader.
impl<F> TableReader for F
where
    F: Fn(u64, usize) -> Option<u64>,
{
    fn read_entry(&self, table_phys: u64, index: usize) -> Option<u64> {
        self(table_phys, index)
    }
}

// ─── Results ──────────────────────────────────────────────────────────────

/// One PRESENT + WRITABLE leaf mapping without the NX bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WxnViolation {
    /// Canonical virtual base address of the offending leaf page.
    pub virt: u64,
    /// Raw leaf PTE value (address + flags).
    pub entry: u64,
}

impl WxnViolation {
    /// Physical base address recorded in the leaf PTE.
    #[inline]
    pub fn phys(self) -> u64 {
        self.entry & PTE_ADDR_MASK
    }
}

/// Outcome of [`audit_virt_range`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AuditSummary {
    /// Total W+X leaves found in the range (may exceed the output buffer).
    pub violations: usize,
    /// Entries actually stored in the caller's output buffer.
    pub stored: usize,
    /// True when violations overflowed the output buffer.
    pub truncated: bool,
    /// Subtrees skipped because a table could not be read.
    pub unreadable_tables: usize,
}

impl AuditSummary {
    /// Clean only when nothing was found AND everything was readable.
    #[inline]
    pub fn is_clean(self) -> bool {
        self.violations == 0 && self.unreadable_tables == 0
    }
}

// ─── Audit walk ───────────────────────────────────────────────────────────

#[inline]
fn idx(virt: u64, shift: u32) -> usize {
    ((virt >> shift) & 0x1FF) as usize
}

/// Rebuild the canonical virtual base from table indices (sign-extended
/// from bit 47, so higher-half ranges come out canonical).
fn join(pml4: usize, pdpt: usize, pd: usize, pt: usize) -> u64 {
    let raw =
        ((pml4 as u64) << 39) | ((pdpt as u64) << 30) | ((pd as u64) << 21) | ((pt as u64) << 12);
    ((raw << 16) as i64 >> 16) as u64
}

#[inline]
fn is_wxn(entry: u64) -> bool {
    entry & (PTE_PRESENT | PTE_WRITABLE) == (PTE_PRESENT | PTE_WRITABLE) && entry & PTE_NX == 0
}

fn push(out: &mut [WxnViolation], summary: &mut AuditSummary, v: WxnViolation) {
    summary.violations += 1;
    if summary.stored < out.len() {
        out[summary.stored] = v;
        summary.stored += 1;
    } else {
        summary.truncated = true;
    }
}

/// Scan `[start, end)` for W+X leaves under the table rooted at `pml4_phys`.
///
/// Only leaves fully or partially inside the range are examined; out-of-range
/// subtrees are pruned via per-level index bounds. Reports arrive in
/// ascending virtual-address order. An empty range yields a zero summary.
pub fn audit_virt_range<R: TableReader>(
    reader: &R,
    pml4_phys: u64,
    start: u64,
    end: u64,
    out: &mut [WxnViolation],
) -> AuditSummary {
    let mut summary = AuditSummary {
        violations: 0,
        stored: 0,
        truncated: false,
        unreadable_tables: 0,
    };
    if start >= end {
        return summary;
    }
    let last = end - 1;
    for pml4_idx in idx(start, 39)..=idx(last, 39) {
        let pml4_entry = match reader.read_entry(pml4_phys, pml4_idx) {
            Some(e) => e,
            None => {
                summary.unreadable_tables += 1;
                continue;
            }
        };
        if pml4_entry & PTE_PRESENT == 0 {
            continue;
        }
        if pml4_entry & PTE_HUGE != 0 {
            // Never set at this level; treated as a leaf for robustness.
            if is_wxn(pml4_entry) {
                push(
                    out,
                    &mut summary,
                    WxnViolation {
                        virt: join(pml4_idx, 0, 0, 0),
                        entry: pml4_entry,
                    },
                );
            }
            continue;
        }
        let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
        let (pdpt_lo, pdpt_hi) = level_bounds(start, last, 30, pml4_idx, 39);
        for pdpt_idx in pdpt_lo..=pdpt_hi {
            let pdpt_entry = match reader.read_entry(pdpt_phys, pdpt_idx) {
                Some(e) => e,
                None => {
                    summary.unreadable_tables += 1;
                    continue;
                }
            };
            if pdpt_entry & PTE_PRESENT == 0 {
                continue;
            }
            if pdpt_entry & PTE_HUGE != 0 {
                if is_wxn(pdpt_entry) {
                    push(
                        out,
                        &mut summary,
                        WxnViolation {
                            virt: join(pml4_idx, pdpt_idx, 0, 0),
                            entry: pdpt_entry,
                        },
                    );
                }
                continue;
            }
            let pd_phys = pdpt_entry & PTE_ADDR_MASK;
            let (pd_lo, pd_hi) = level_bounds2(start, last, pml4_idx, pdpt_idx);
            for pd_idx in pd_lo..=pd_hi {
                let pd_entry = match reader.read_entry(pd_phys, pd_idx) {
                    Some(e) => e,
                    None => {
                        summary.unreadable_tables += 1;
                        continue;
                    }
                };
                if pd_entry & PTE_PRESENT == 0 {
                    continue;
                }
                if pd_entry & PTE_HUGE != 0 {
                    if is_wxn(pd_entry) {
                        push(
                            out,
                            &mut summary,
                            WxnViolation {
                                virt: join(pml4_idx, pdpt_idx, pd_idx, 0),
                                entry: pd_entry,
                            },
                        );
                    }
                    continue;
                }
                let pt_phys = pd_entry & PTE_ADDR_MASK;
                let (pt_lo, pt_hi) = level_bounds3(start, last, pml4_idx, pdpt_idx, pd_idx);
                for pt_idx in pt_lo..=pt_hi {
                    let pt_entry = match reader.read_entry(pt_phys, pt_idx) {
                        Some(e) => e,
                        None => {
                            summary.unreadable_tables += 1;
                            continue;
                        }
                    };
                    if pt_entry & PTE_PRESENT == 0 {
                        continue;
                    }
                    if is_wxn(pt_entry) {
                        push(
                            out,
                            &mut summary,
                            WxnViolation {
                                virt: join(pml4_idx, pdpt_idx, pd_idx, pt_idx),
                                entry: pt_entry,
                            },
                        );
                    }
                }
            }
        }
    }
    summary
}

/// Index bounds at one level for `[start, last]` given the parent index.
fn level_bounds(
    start: u64,
    last: u64,
    shift: u32,
    parent_idx: usize,
    parent_shift: u32,
) -> (usize, usize) {
    let lo = if idx(start, parent_shift) == parent_idx {
        idx(start, shift)
    } else {
        0
    };
    let hi = if idx(last, parent_shift) == parent_idx {
        idx(last, shift)
    } else {
        511
    };
    (lo, hi)
}

fn level_bounds2(start: u64, last: u64, pml4_idx: usize, pdpt_idx: usize) -> (usize, usize) {
    let lo = if idx(start, 39) == pml4_idx && idx(start, 30) == pdpt_idx {
        idx(start, 21)
    } else {
        0
    };
    let hi = if idx(last, 39) == pml4_idx && idx(last, 30) == pdpt_idx {
        idx(last, 21)
    } else {
        511
    };
    (lo, hi)
}

#[allow(clippy::too_many_arguments)]
fn level_bounds3(
    start: u64,
    last: u64,
    pml4_idx: usize,
    pdpt_idx: usize,
    pd_idx: usize,
) -> (usize, usize) {
    let lo = if idx(start, 39) == pml4_idx && idx(start, 30) == pdpt_idx && idx(start, 21) == pd_idx
    {
        idx(start, 12)
    } else {
        0
    };
    let hi = if idx(last, 39) == pml4_idx && idx(last, 30) == pdpt_idx && idx(last, 21) == pd_idx {
        idx(last, 12)
    } else {
        511
    };
    (lo, hi)
}

// ─── Serial report ────────────────────────────────────────────────────────

/// Write the deterministic serial report for one audited range: a header
/// line, one `VIOL` line per stored violation, and a `PASS`/`FAIL` verdict.
/// `found` must be the stored prefix (`&out[..summary.stored]`).
pub fn write_report<W: core::fmt::Write>(
    w: &mut W,
    label: &str,
    start: u64,
    end: u64,
    found: &[WxnViolation],
    summary: &AuditSummary,
) -> core::fmt::Result {
    writeln!(
        w,
        "[PTE-AUDIT] {} {:#x}-{:#x}: {} W+X violation(s), {} unreadable table(s)",
        label, start, end, summary.violations, summary.unreadable_tables
    )?;
    for v in found {
        writeln!(
            w,
            "[PTE-AUDIT] VIOL virt={:#x} phys={:#x} entry={:#x}",
            v.virt,
            v.phys(),
            v.entry
        )?;
    }
    writeln!(
        w,
        "[PTE-AUDIT] {}: {}",
        label,
        if summary.is_clean() { "PASS" } else { "FAIL" }
    )
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::boxed::Box;
    use std::collections::HashMap;
    use std::string::String;
    use std::vec::Vec;

    const P: u64 = PTE_PRESENT;
    const W: u64 = PTE_WRITABLE;
    const H: u64 = PTE_HUGE;
    const NX: u64 = PTE_NX;

    struct Mock {
        tables: HashMap<u64, Box<[u64; 512]>>,
        next: u64,
    }

    impl Mock {
        fn new() -> Self {
            Self {
                tables: HashMap::new(),
                next: 0x10_0000,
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

    /// Bootloader-shaped tables where every mapped leaf carries NX:
    /// identity PDs, kernel-window PD and `pd_extra` PD, plus a read-only
    /// executable leaf and unmapped holes.
    fn clean_tables() -> (Mock, u64) {
        let mut m = Mock::new();
        let kernel_phys = 0x200000u64;
        let id_pds: Vec<u64> = (0..4)
            .map(|k| {
                let entries: Vec<(usize, u64)> = (0..512)
                    .map(|i| (i, (k * 512 + i as u64) * (2 * 1024 * 1024) | P | W | H | NX))
                    .collect();
                m.alloc(&entries)
            })
            .collect();
        let id_pdpt = m.alloc(
            &(0..4)
                .map(|k| (k as usize, id_pds[k as usize] | P | W))
                .collect::<Vec<_>>(),
        );
        // Kernel window: 4 huge NX leaves, one read-only executable leaf, rest holes.
        let kw_pd = m.alloc(&[
            (0, kernel_phys | P | W | H | NX),
            (1, (kernel_phys + 0x200000) | P | W | H | NX),
            (2, (kernel_phys + 0x400000) | P | W | H | NX),
            (3, (kernel_phys + 0x600000) | P | W | H | NX),
            (4, (kernel_phys + 0x800000) | P | H),
        ]);
        // pd_extra alias: NX leaves only.
        let extra_pd = m.alloc(&[(0, 0u64 | P | W | H | NX), (1, 0x200000 | P | W | H | NX)]);
        let kw_pdpt = m.alloc(&[(510, kw_pd | P | W), (511, extra_pd | P | W)]);
        let pml4 = m.alloc(&[(0, id_pdpt | P | W), (511, kw_pdpt | P | W)]);
        (m, pml4)
    }

    #[test]
    fn clean_table_reports_zero_violations() {
        let (m, pml4) = clean_tables();
        let reader = m.reader();
        let mut out = [WxnViolation { virt: 0, entry: 0 }; 64];

        for (start, end) in [
            (0u64, IDENTITY_MAP_END),
            (KERNEL_VIRT_BASE, KERNEL_VIRT_BASE + 4 * (2 * 1024 * 1024)),
            (PD_EXTRA_BASE, PD_EXTRA_END),
        ] {
            let summary = audit_virt_range(&reader, pml4, start, end, &mut out);
            assert_eq!(summary.violations, 0, "range {:#x}-{:#x}", start, end);
            assert_eq!(summary.stored, 0);
            assert!(!summary.truncated);
            assert_eq!(summary.unreadable_tables, 0);
            assert!(summary.is_clean());
        }
    }

    /// Crafted W+X table: two identity leaves, one kernel-window leaf and one
    /// `pd_extra` alias leaf lack NX. Intermediates stay PRESENT + WRITABLE
    /// (proving only leaves are flagged) and NX-clean / unmapped leaves must
    /// not appear in the report.
    fn wx_tables() -> (Mock, u64) {
        let mut m = Mock::new();
        let kernel_phys = 0x200000u64;
        // Identity: PD0 leaf 0 and PD1 leaf 5 are W+X; PD0 leaf 1 is NX-clean.
        let id_pd0 = m.alloc(&[(0, 0u64 | P | W | H), (1, 0x200000 | P | W | H | NX)]);
        let id_pd1 = m.alloc(&[(5, 0x40A00000u64 | P | W | H)]);
        let id_pdpt = m.alloc(&[(0, id_pd0 | P | W), (1, id_pd1 | P | W)]);
        // Kernel window: leaf 3 is W+X, leaf 0 is NX-clean.
        let kw_pd = m.alloc(&[
            (0, kernel_phys | P | W | H | NX),
            (3, (kernel_phys + 3 * 0x200000) | P | W | H),
        ]);
        // pd_extra alias of phys 0: W+X.
        let extra_pd = m.alloc(&[(0, 0u64 | P | W | H), (7, 0xE00000 | P | W | H | NX)]);
        let kw_pdpt = m.alloc(&[(510, kw_pd | P | W), (511, extra_pd | P | W)]);
        let pml4 = m.alloc(&[(0, id_pdpt | P | W), (511, kw_pdpt | P | W)]);
        (m, pml4)
    }

    #[test]
    fn crafted_table_reports_exact_violation_list() {
        let (m, pml4) = wx_tables();
        let reader = m.reader();
        let mut out = [WxnViolation { virt: 0, entry: 0 }; 16];

        let id = audit_virt_range(&reader, pml4, 0, IDENTITY_MAP_END, &mut out);
        assert_eq!(
            &out[..id.stored],
            &[
                WxnViolation {
                    virt: 0x0,
                    entry: 0 | P | W | H,
                },
                WxnViolation {
                    virt: 0x40A00000,
                    entry: 0x40A00000 | P | W | H,
                },
            ]
        );
        assert_eq!(id.violations, 2);
        assert!(!id.truncated);
        assert!(!id.is_clean());

        let kw_end = KERNEL_VIRT_BASE + 4 * (2 * 1024 * 1024);
        let kw = audit_virt_range(&reader, pml4, KERNEL_VIRT_BASE, kw_end, &mut out);
        assert_eq!(
            &out[..kw.stored],
            &[WxnViolation {
                virt: 0xFFFF_FFFF_8060_0000,
                entry: 0x800000 | P | W | H,
            }]
        );

        let ex = audit_virt_range(&reader, pml4, PD_EXTRA_BASE, PD_EXTRA_END, &mut out);
        assert_eq!(
            &out[..ex.stored],
            &[WxnViolation {
                virt: 0xFFFF_FFFF_C000_0000,
                entry: 0 | P | W | H,
            }]
        );
    }

    #[test]
    fn unreadable_tables_are_counted_not_silent() {
        let mut m = Mock::new();
        // PML4 points at a table that was never inserted.
        let pml4 = m.alloc(&[(0, 0x99_0000 | P | W)]);
        let reader = m.reader();
        let mut out = [WxnViolation { virt: 0, entry: 0 }; 4];
        let summary = audit_virt_range(&reader, pml4, 0, IDENTITY_MAP_END, &mut out);
        // The 4 GiB range spans PDPT entries 0..=3, each read of the missing
        // table fails, so all four are counted (one failed read each).
        assert_eq!(summary.unreadable_tables, 4);
        assert_eq!(summary.violations, 0);
        assert!(!summary.is_clean());

        // Empty range yields a zero summary without touching the reader.
        let empty = audit_virt_range(&reader, pml4, 0x1000, 0x1000, &mut out);
        assert_eq!(
            empty,
            AuditSummary {
                violations: 0,
                stored: 0,
                truncated: false,
                unreadable_tables: 0,
            }
        );
    }

    #[test]
    fn overflow_sets_truncated_but_keeps_count() {
        let (m, pml4) = wx_tables();
        let reader = m.reader();
        let mut out = [WxnViolation { virt: 0, entry: 0 }; 1];
        let summary = audit_virt_range(&reader, pml4, 0, IDENTITY_MAP_END, &mut out);
        assert_eq!(summary.violations, 2);
        assert_eq!(summary.stored, 1);
        assert!(summary.truncated);
        assert_eq!(
            out[0],
            WxnViolation {
                virt: 0x0,
                entry: 0 | P | W | H,
            }
        );
    }

    #[test]
    fn serial_report_format_is_pinned() {
        let summary = AuditSummary {
            violations: 1,
            stored: 1,
            truncated: false,
            unreadable_tables: 0,
        };
        let found = [WxnViolation {
            virt: 0xFFFF_FFFF_C000_0000,
            entry: 0 | P | W | H,
        }];
        let mut s = String::new();
        write_report(
            &mut s,
            "pd_extra",
            PD_EXTRA_BASE,
            PD_EXTRA_END,
            &found,
            &summary,
        )
        .unwrap();
        assert_eq!(
            s,
            "[PTE-AUDIT] pd_extra 0xffffffffc0000000-0xffffffffffffffff: 1 W+X violation(s), 0 unreadable table(s)\n\
             [PTE-AUDIT] VIOL virt=0xffffffffc0000000 phys=0x0 entry=0x83\n\
             [PTE-AUDIT] pd_extra: FAIL\n"
        );

        let clean = AuditSummary {
            violations: 0,
            stored: 0,
            truncated: false,
            unreadable_tables: 0,
        };
        let mut s2 = String::new();
        write_report(
            &mut s2,
            "kernel-window",
            KERNEL_VIRT_BASE,
            PD_EXTRA_BASE,
            &[],
            &clean,
        )
        .unwrap();
        assert_eq!(
            s2,
            "[PTE-AUDIT] kernel-window 0xffffffff80000000-0xffffffffc0000000: 0 W+X violation(s), 0 unreadable table(s)\n\
             [PTE-AUDIT] kernel-window: PASS\n"
        );
    }
}
