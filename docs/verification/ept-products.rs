//! Software EPT evidence only: the processor's walk/cache/A-D are not emulated.
#![allow(dead_code)]
#[path = "boot/mod.rs"]
mod boot;
#[path = "virtq_graph_products.rs"]
mod virtq_graph_products;
mod ept {
    include!("ept_projection.rs");
}
mod vm {
    include!("vm_projection.rs");
}
include!("run_projection.rs");
use std::sync::atomic::AtomicU64;
use virtq_graph_products::{Counts, graph};

// Only allocation/direct-map I/O is substituted. Page identities, all 512
// words of every allocated page, and the production tracker are snapshotted.
mod fixture {
    use std::cell::RefCell;
    pub const PAGE_SIZE: u64 = 4096;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PhysAddr(u64);
    impl PhysAddr {
        pub fn new(value: u64) -> Self {
            Self(value)
        }
        pub fn as_u64(self) -> u64 {
            self.0
        }
        pub fn is_aligned(self) -> bool {
            self.0 & 4095 == 0
        }
    }
    #[derive(Debug, Clone)]
    pub struct Vec<T, const N: usize>(std::vec::Vec<T>);
    impl<T, const N: usize> Vec<T, N> {
        pub fn new() -> Self {
            Self(std::vec::Vec::new())
        }
        pub fn push(&mut self, value: T) -> Result<(), T> {
            if self.0.len() == N {
                Err(value)
            } else {
                self.0.push(value);
                Ok(())
            }
        }
    }
    #[derive(Clone, Default)]
    pub struct Memory(pub std::vec::Vec<Box<[u64; 512]>>);
    thread_local! { static MEMORY: RefCell<Memory> = RefCell::new(Memory::default()); }
    pub fn install(memory: &Memory) {
        MEMORY.with(|m| *m.borrow_mut() = memory.clone());
    }
    pub fn snapshot() -> Memory {
        MEMORY.with(|m| m.borrow().clone())
    }
    impl Memory {
        pub fn key(&self) -> String {
            let pages: std::vec::Vec<_> = self
                .0
                .iter()
                .map(|page| {
                    page.iter()
                        .copied()
                        .enumerate()
                        .filter(|(_, word)| *word != 0)
                        .collect::<std::vec::Vec<_>>()
                })
                .collect();
            format!("{pages:?}")
        }
        pub fn leaf_words(&self) -> std::vec::Vec<u64> {
            self.0
                .iter()
                .flat_map(|page| page.iter().copied())
                .filter(|word| word & 0x000f_ffff_ffff_f000 >= 0x1000_0000)
                .collect()
        }
    }
    pub fn alloc_zeroed_page(_: &'static str) -> Result<PhysAddr, crate::ept::VmxError> {
        MEMORY.with(|m| {
            let mut memory = m.borrow_mut();
            memory.0.push(Box::new([0; 512]));
            Ok(PhysAddr::new(memory.0.len() as u64 * 4096))
        })
    }
    // Boxes keep the pointee stable while another page is allocated.
    pub unsafe fn table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
        MEMORY.with(|m| {
            let mut memory = m.borrow_mut();
            assert!(phys.is_aligned() && phys.as_u64() != 0);
            let index = (phys.as_u64() / 4096 - 1) as usize;
            let pointer = memory.0[index].as_mut() as *mut [u64; 512];
            unsafe { &mut *pointer }
        })
    }
    pub struct Pmm;
    pub static PMM: Pmm = Pmm;
    impl Pmm {
        pub fn lock(&self) -> &Self {
            self
        }
        pub fn free(&self, _: PhysAddr, _: usize) -> Result<(), ()> {
            Ok(())
        }
    }
    // F-EPT-1 model seam: the harness models a single issuing CPU
    // (index 0) and records each issued invalidation; the instruction
    // body stays production -- nothing here reimplements it.
    thread_local! {
        static INVEPT_LOG: RefCell<std::vec::Vec<u64>> = RefCell::new(std::vec::Vec::new());
    }
    pub fn current_cpu_index() -> usize {
        0
    }
    pub unsafe fn invept_single_context(eptp: u64) -> Result<(), crate::ept::VmxError> {
        INVEPT_LOG.with(|log| log.borrow_mut().push(eptp));
        Ok(())
    }
    pub fn invept_take() -> std::vec::Vec<u64> {
        INVEPT_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }
    thread_local! {
        static OUTCOME_LINES: RefCell<std::collections::BTreeSet<String>> =
            RefCell::new(std::collections::BTreeSet::new());
    }
    /// Print each distinct outcome line once -- product lines make the
    /// delivered-vs-retained split observable, not just violations.
    pub fn record_outcome(line: &str) {
        OUTCOME_LINES.with(|set| {
            if set.borrow_mut().insert(line.to_string()) {
                println!("{line}");
            }
        });
    }
}
#[macro_export]
macro_rules! serial_println { ($($arg:tt)*) => {{ let _ = format_args!($($arg)*); }}; }
use ept::{Ept, EptPerms, VmxCapabilities};
use fixture::{Memory, PhysAddr};

fn fresh(ad: bool) -> (Ept, Memory) {
    fixture::install(&Memory::default());
    let ept = Ept::new(VmxCapabilities {
        vmx: true,
        revision_id: 0,
        true_controls: false,
        ept: true,
        unrestricted_guest: true,
        ept_4_level: true,
        ept_write_back: true,
        ept_ad_bits: ad,
        // corr-w25-ept-fixes (F-W25EF-REV-2): the struct gained the
        // bit-20/bit-25 INVEPT capability fields; the fixture models
        // a part that supports both, so the issue gate stays armed.
        invept_supported: true,
        invept_single_context: true,
        int_window: false,
    })
    .unwrap();
    assert_eq!(ept.eptp() & 64 != 0, ad);
    (ept, fixture::snapshot())
}
fn perms(bits: u8, uc: bool) -> EptPerms {
    let p = match bits {
        1 => EptPerms::r(),
        3 => EptPerms::rw(),
        5 => EptPerms::rx(),
        7 => EptPerms::rwx(),
        _ => unreachable!(),
    };
    if uc { p.uc() } else { p }
}
const GPA: [u64; 3] = [0x3000, 0x20_0000, 0x4000_0000];
const HPA: [u64; 3] = [0x1000_3000, 0x2000_0000, 0x8000_0000];
const SIZE: [u8; 3] = [12, 21, 30];

#[derive(Clone)]
struct Lifecycle {
    ept: Ept,
    memory: Memory,
    phase: [u8; 3],
    observers: u8,
}
fn lifecycle(bits: u8, uc: bool, ad: bool) -> Counts {
    let (ept, memory) = fresh(ad);
    let name = format!("software lifecycle perms={bits} uc={uc} ad={ad}");
    graph(
        &name,
        Lifecycle {
            ept,
            memory,
            phase: [0; 3],
            observers: 0,
        },
        |s| {
            format!(
                "{:?}/{}/{:?}/{}",
                s.ept,
                s.memory.key(),
                s.phase,
                s.observers
            )
        },
        |s| {
            let mut edges = Vec::new();
            for i in 0..3 {
                if s.phase[i] >= 2 {
                    continue;
                }
                let mut n = s.clone();
                fixture::install(&n.memory);
                let result = if s.phase[i] == 0 {
                    n.ept
                        .map_leaf(GPA[i], PhysAddr::new(HPA[i]), SIZE[i], perms(bits, uc))
                } else {
                    n.ept.unmap_leaf(GPA[i])
                };
                n.phase[i] += 1;
                n.memory = fixture::snapshot();
                let mut error = result
                    .err()
                    .map(|e| format!("production map/unmap failed: {e:?}"));
                // Independent interval oracle: address plus offset, not a
                // second page-table implementation. Both production walkers run.
                for j in 0..3 {
                    for off in [0, 7, (1u64 << SIZE[j]) - 1] {
                        let expected = (n.phase[j] == 1).then_some(HPA[j] + off);
                        let observed = unsafe { n.ept.translate_gpa(GPA[j] + off) }.ok();
                        let diagnostic = n.ept.translate(GPA[j] + off).map(PhysAddr::as_u64);
                        if observed != expected || diagnostic != expected {
                            error = Some(format!(
                                "interval {j}+{off:#x}: expected {expected:?}, got {observed:?}/{diagnostic:?}"
                            ));
                        }
                    }
                    let leaf = HPA[j]
                        | u64::from(bits)
                        | if uc { 0 } else { 6 << 3 }
                        | if SIZE[j] > 12 { 128 } else { 0 };
                    if n.memory.leaf_words().contains(&leaf) != (n.phase[j] == 1) {
                        error = Some(
                            "leaf memory type/permissions differ from installed contract".into(),
                        );
                    }
                }
                edges.push((
                    format!(
                        "{} size={} GPA={:#x}",
                        if s.phase[i] == 0 { "map" } else { "unmap" },
                        SIZE[i],
                        GPA[i]
                    ),
                    n,
                    error,
                    Counts::default(),
                ));
            }
            for cpu in 0..2 {
                let mut n = s.clone();
                fixture::install(&n.memory);
                let a = unsafe { n.ept.translate_gpa(GPA[0]) }.ok();
                let b = unsafe { n.ept.translate_gpa(GPA[0]) }.ok();
                let error = (a != b || fixture::snapshot().key() != n.memory.key())
                    .then_some("software lookup is nondeterministic or changes A/D bits".into());
                n.observers |= 1 << cpu;
                edges.push((
                    format!("observer-{cpu} software lookup (shared root)"),
                    n,
                    error,
                    Counts::default(),
                ));
            }
            edges
        },
        |s| s.phase == [2; 3] && s.observers == 3,
    )
}

fn aperture(size: u8) -> Counts {
    let (ept, memory) = fresh(false);
    let gpa = if size == 12 { 0x3000 } else { 0 };
    let hpa = 0x8000_0000;
    let name = format!("F-EPT-2 software aperture size={size}");
    graph(
        &name,
        (ept, memory, false),
        |s| format!("{:?}/{}/{}", s.0, s.1.key(), s.2),
        |s| {
            let mut n = s.clone();
            fixture::install(&n.1);
            if !s.2 {
                n.0.map_leaf(gpa, PhysAddr::new(hpa), size, EptPerms::rwx())
                    .unwrap();
                n.1 = fixture::snapshot();
                n.2 = true;
                vec![(
                    format!("map GPA={gpa:#x} HPA={hpa:#x} size={size}"),
                    n,
                    None,
                    Counts::default(),
                )]
            } else {
                let outside = vm::GUEST_PHYS_LIMIT | gpa;
                let raw = unsafe { n.0.translate_gpa(outside) }.ok();
                let guarded = n.0.translate(outside);
                assert!(guarded.is_none());
                fixture::record_outcome(&format!(
                    "translate_gpa GPA={outside:#x} -> {raw:?}; translate -> None"
                ));
                vec![(format!("translate_gpa GPA={outside:#x} -> {raw:?}; translate -> None"), n,
                      raw.map(|h| format!("out-of-aperture GPA aliases HPA={h:#x}; aperture guard regressed")), Counts::default())]
            }
        },
        |s| s.2,
    )
}

fn flush_bound() -> Counts {
    let (ept, memory) = fresh(false);
    graph(
        "F-EPT-1 VMX invalidation prerequisite",
        (ept, memory, 0u8, 0u64),
        |s| format!("{:?}/{}/{}/{}", s.0, s.1.key(), s.2, s.3),
        |s| {
            let mut edges = Vec::new();
            if s.2 < 2 {
                let mut n = s.clone();
                fixture::install(&n.1);
                let action = if s.2 == 0 {
                    n.0.map_4k(GPA[0], PhysAddr::new(HPA[0]), EptPerms::rwx())
                        .unwrap();
                    "map before software translation"
                } else {
                    n.0.unmap_4k(GPA[0]).unwrap();
                    "unmap; fresh software translation is absent"
                };
                assert_eq!(
                    unsafe { n.0.translate_gpa(GPA[0]) }.ok(),
                    (s.2 == 0).then_some(HPA[0])
                );
                n.1 = fixture::snapshot();
                n.2 += 1;
                edges.push((action.into(), n, None, Counts::default()));
            } else {
                let ctx = vm::GuestMemoryObject {
                    backend_state: vm::GmemBackendState::Vmx { ept: s.0.clone() },
                    flush_cpu_mask: AtomicU64::new(s.3),
                };
                let result = ctx.teardown();
                let issued = fixture::invept_take();
                // F-EPT-1 fixed contract: a mask naming only this CPU
                // issues the retired EPTP's single-context invalidation
                // in place (recorded once). Any recorded remote bit has
                // no delivery machinery: teardown stays fail-closed --
                // retained, never an unsafe free.
                assert_eq!(issued.len(), usize::from(result.is_ok() && s.3 != 0));
                assert!(issued.iter().all(|eptp| *eptp == s.0.eptp()));
                assert_eq!(result.is_ok(), s.3 & !1 == 0);
                fixture::record_outcome(&format!(
                    "production teardown mask={:#x} -> {result:?}; issued={}",
                    s.3,
                    issued.len()
                ));
                let violation = result.err().map(|reason| {
                    format!("undelivered flush; root retained fail-closed ({reason})")
                });
                edges.push((format!("production teardown mask={:#x} -> {result:?}", s.3), s.clone(),
                    violation, Counts::default()));
            }
            for cpu in 0..2 {
                if s.3 & (1 << cpu) != 0 {
                    continue;
                }
                let mut n = s.clone();
                let object = vm::VmObject {
                    run_cpu_mask: AtomicU64::new(s.3),
                };
                let ctx = vm::GuestMemoryObject {
                    backend_state: vm::GmemBackendState::Vmx { ept: s.0.clone() },
                    flush_cpu_mask: AtomicU64::new(s.3),
                };
                vm::record_run_cpu(&object, &ctx, cpu);
                n.3 = ctx
                    .flush_cpu_mask
                    .load(std::sync::atomic::Ordering::Acquire);
                assert_eq!(
                    object
                        .run_cpu_mask
                        .load(std::sync::atomic::Ordering::Acquire),
                    n.3
                );
                edges.push((
                    format!("record host CPU {cpu} in flush history"),
                    n,
                    None,
                    Counts::default(),
                ));
            }
            edges
        },
        |s| s.2 == 2,
    )
}

fn exit_decode() -> Counts {
    graph(
        "exit taxonomy and decode determinism",
        None::<vm::VmxExitRecord>,
        |s| format!("{s:?}"),
        |s| {
            if s.is_some() {
                return Vec::new();
            }
            let mut edges = Vec::new();
            for reason in [48, 49, 0x8000_0031] {
                for qualification in 0..512 {
                    for gpa in [GPA[0], boot::consumer::LAPIC_STUB_GPA, vm::GUEST_PHYS_LIMIT] {
                        for gva in [None, Some(0xffff_8000_0000_3000)] {
                            let record = vm::VmxExitRecord {
                                reason,
                                basic_reason: reason & 0xffff,
                                qualification,
                                instruction_len: 0,
                                guest_rip: 0x1000,
                                guest_physical_address: gpa,
                                interruption_info: None,
                                interruption_error_code: None,
                                guest_linear_address: gva,
                                rax: 0,
                                rcx: 0,
                                rdx: 0,
                                vector: 0,
                            };
                            let a = vm::vmx_exit_reason_to_vmexit(&record);
                            let b = vm::vmx_exit_reason_to_vmexit(&record);
                            let expected = if reason == 48 {
                                vm::VmExit::EptViolation {
                                    gpa,
                                    gva: if qualification & 128 != 0 { gva } else { None },
                                    access: if qualification & 4 != 0 {
                                        vm::MemAccess::Exec
                                    } else if qualification & 2 != 0 {
                                        vm::MemAccess::Write
                                    } else {
                                        vm::MemAccess::Read
                                    },
                                }
                            } else {
                                vm::VmExit::Unknown { raw: reason }
                            };
                            let error = (a != expected
                                || a != b
                                || exit_advances_rip(record.basic_reason))
                            .then_some(format!("exit distinction/determinism failed: {a:?}"));
                            edges.push((format!("decode reason={reason:#x} qual={qualification:#x} GPA={gpa:#x} GVA={gva:?}"), Some(record), error, Counts::default()));
                        }
                    }
                }
            }
            edges
        },
        Option::is_some,
    )
}

fn leaf_refusals() {
    let mut cases = 0;
    for large in [21, 30] {
        for uc in [false, true] {
            for ad in [false, true] {
                let (mut ept, memory) = fresh(ad);
                fixture::install(&memory);
                ept.map_leaf(0, PhysAddr::new(0x8000_0000), large, perms(7, uc))
                    .unwrap();
                let before = fixture::snapshot().key();
                assert!(
                    ept.map_4k(0x1000, PhysAddr::new(0x1000_0000), EptPerms::rw())
                        .is_err()
                );
                assert!(ept.unmap_4k(0x1000).is_err());
                assert_eq!(before, fixture::snapshot().key());
                assert_eq!(unsafe { ept.translate_gpa(0x1234) }.unwrap(), 0x8000_1234);
                ept.unmap_leaf(0x1000).unwrap();
                assert!(unsafe { ept.translate_gpa(0x1234) }.is_err());
                ept.map_4k(0x1000, PhysAddr::new(0x1000_0000), EptPerms::rw())
                    .unwrap();
                ept.unmap_4k(0x1000).unwrap();
                assert!(
                    ept.map_leaf(0, PhysAddr::new(0x8000_0000), large, perms(7, uc))
                        .is_err()
                );
                assert!(unsafe { ept.translate_gpa(0x1234) }.is_err());
                cases += 1;
            }
        }
    }
    println!(
        "leaf overlap/split/merge refusal: {cases} production sequences; 0 corrupted translations; merge into retained table refused"
    );
}
fn mmio_plans() {
    let mut cases = 0;
    for mib in [256, 512, 768] {
        let ram = mib * 1024 * 1024;
        let plan = boot::consumer::GpaPlan {
            ram_size: ram,
            kernel_end_gpa: 0xb0_0000,
            initrd_gpa: ram - 0x20_0000,
            initrd_end_gpa: ram,
            kernel_pages: 2560,
            initrd_pages: 512,
            initrd_first_slot: 2561,
        };
        let (runs, count) = boot::consumer::zero_runs(&plan);
        for gpa in [
            boot::consumer::LAPIC_STUB_GPA,
            boot::hpet::HPET_GPA,
            boot::ioapic_guest::IOAPIC_GPA,
        ] {
            assert!(gpa >= ram);
            assert!(
                runs[..count]
                    .iter()
                    .all(|run| gpa < run.gpa || gpa >= run.gpa + run.pages * 4096)
            );
            cases += 1;
        }
    }
    println!(
        "MMIO zero-run exclusion: {cases} production plan/window checks; 0 RAM overlaps; bound to RAM 256/512/768 MiB"
    );
}
fn main() {
    let mut total = Counts::default();
    for bits in [1, 3, 5, 7] {
        for uc in [false, true] {
            for ad in [false, true] {
                let count = lifecycle(bits, uc, ad);
                assert_eq!(count.violations, 0);
                assert_eq!(count.progress_failures, 0);
                count.print(&format!("software lifecycle perms={bits} uc={uc} ad={ad}"));
                total.add(&count);
            }
        }
    }
    total.print("software lifecycle aggregate");
    let mut alias = Counts::default();
    for size in SIZE {
        let c = aperture(size);
        assert_eq!(c.violations, 0);
        c.print(&format!("F-EPT-2 software aperture size={size}"));
        alias.add(&c);
    }
    alias.print("F-EPT-2 software aperture aggregate");
    let flush = flush_bound();
    assert_eq!(flush.violations, 2);
    flush.print("F-EPT-1 VMX invalidation prerequisite");
    let decode = exit_decode();
    assert_eq!(decode.violations, 0);
    decode.print("exit taxonomy and decode determinism");
    leaf_refusals();
    mmio_plans();
    println!("F-EPT-1/F-EPT-2 production fixes landed in kernel/src (w25-ept-fixes); residual bound: remote run-CPU delivery unwired");
    println!("I2/I3/I4 hardware walk/cache/A-D: not-run; no processor transition reimplementation");
    println!(
        "I5: architectural shared GuestMemory/EPT root per VM; per-vCPU private EPT views not implemented; STOP (b) thread bound"
    );
}
