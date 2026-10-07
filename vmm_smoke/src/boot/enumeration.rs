//! Deliberate CPUID advertise subset. Native instructions execute on the
//! carrier CPU; this is not a portable host-capability detector. The carrier
//! must provide the named native baseline. XSAVE/AVX, VMX/SVM, PCID/INVPCID,
//! RDTSCP and PMU are intentionally absent. Stateful facilities whose MSRs
//! the dispatcher only zeroes/drops are absent as well (MCE/MCA/MTRR/PAT).
//! APIC and TSC are existing model/carrier contracts, verified by their lanes.
//! These constants feed the real filter; the named table is also consumed
//! by the production-executed enumeration product without adding ELF data.

pub const LEAF1_ECX: u64 = (1 << 0)
    | (1 << 1)
    | (1 << 9)
    | (1 << 19)
    | (1 << 20)
    | (1 << 21)
    | (1 << 22)
    | (1 << 23)
    | (1 << 24);
pub const LEAF1_EDX: u64 = (1 << 0)
    | (1 << 3)
    | (1 << 4)
    | (1 << 5)
    | (1 << 6)
    | (1 << 8)
    | (1 << 9)
    | (1 << 11)
    | (1 << 13)
    | (1 << 15)
    | (1 << 19)
    | (1 << 23)
    | (1 << 24)
    | (1 << 25)
    | (1 << 26);
pub const LEAF7_EBX: u64 = (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8);
// GenuineIntel extended EDX does not duplicate basic FPU/CX8 bits 0/8.
pub const EXT1_EDX: u64 = (1 << 11) | (1 << 20) | (1 << 26) | (1 << 29);

/// Register indexes are EAX=0, EBX=1, ECX=2, EDX=3. Identity, sizes and
/// topology fields are not feature promises. HTT is an SMP-only promise.
pub const CAPABILITIES: &[(u32, usize, u64, &str)] = &[
    (
        1,
        2,
        LEAF1_ECX & !((1 << 21) | (1 << 24)),
        "native SSE3 PCLMUL SSSE3 SSE4.1 SSE4.2 MOVBE POPCNT",
    ),
    (
        1,
        2,
        (1 << 21) | (1 << 24),
        "existing LAPIC x2APIC TSC-deadline contract",
    ),
    (
        1,
        3,
        LEAF1_EDX & !((1 << 4) | (1 << 9) | (1 << 11)),
        "native FPU PSE MSR PAE CX8 PGE CMOV CLFLUSH MMX FXSR SSE SSE2",
    ),
    (1, 3, (1 << 4) | (1 << 9), "existing TSC APIC contract"),
    (1, 3, 1 << 11, "kernel VMCS SYSENTER swap"),
    (7, 1, LEAF7_EBX, "native FSGSBASE BMI1 SMEP BMI2"),
    (
        0x8000_0001,
        3,
        EXT1_EDX,
        "native SYSCALL NX 1GiB-pages LM; EFER and syscall swap",
    ),
    (
        0x8000_0007,
        3,
        1 << 8,
        "existing invariant-TSC carrier assumption",
    ),
];
