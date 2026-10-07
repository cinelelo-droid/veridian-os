//! Production CPUID/MSR bounded products on the ext exact-prefix BFS.
//! Hardware state, guest writes and other-domain activity are explicit inputs.
//! No timer debit, interrupt delivery, injection or PCI action is in this graph.
use crate::{
    bfs::Counts,
    boot::consumer as con,
    enum_dispatch as dispatch, enum_native as native, enum_policy as policy,
    products::{Trace, prefixes},
};

type Answer = [u64; 4];
const SUBS: [u32; 7] = [0, 1, 2, 3, 31, 256, u32::MAX];
const EXTRA: [u32; 8] = [
    0x17,
    0x4000_0000,
    0x7fff_ffff,
    0x8000_0009,
    0x8000_000a,
    0xbfff_ffff,
    0xc000_0000,
    u32::MAX,
];
const MSRS: [u32; 37] = [
    0,
    0x10,
    0x1b,
    0x3a,
    0x3b,
    0xc1,
    0x174,
    0x175,
    0x176,
    0x179,
    0x17a,
    0x1a0,
    0x1d9,
    0x200,
    0x277,
    0x2ff,
    0x309,
    0x38f,
    0x400,
    0x480,
    0x6df,
    0x6e0,
    0x6e1,
    0x7ff,
    0x800,
    0x8ff,
    0x900,
    0x1fff,
    0x2000,
    0xc000_0080,
    0xc000_0081,
    0xc000_0082,
    0xc000_0083,
    0xc000_0084,
    0xc000_0100,
    0xc000_0101,
    0xc000_0102,
];

fn query(cpu: &mut dispatch::Cpu, slot: usize, ap: bool, leaf: u32, sub: u32) -> Answer {
    let input = (u64::from(sub) << 32) | u64::from(leaf);
    #[cfg(feature = "ext-smp-ipi")]
    if ap {
        return cpu.ap(slot, true, input, 0);
    }
    let _ = ap;
    cpu.bsp(slot, true, input, 0)
}
fn msr(cpu: &mut dispatch::Cpu, slot: usize, ap: bool, index: u32, write: bool, value: u64) -> u64 {
    let p0 = u64::from(index) | (u64::from(write) << 32);
    #[cfg(feature = "ext-smp-ipi")]
    if ap {
        let r = cpu.ap(slot, false, p0, value);
        return (r[3] << 32) | (r[0] & 0xffff_ffff);
    }
    let _ = ap;
    let r = cpu.bsp(slot, false, p0, value);
    (r[3] << 32) | (r[0] & 0xffff_ffff)
}
fn leaf_case(seed: usize) -> (u32, u32) {
    let i = seed / SUBS.len();
    let leaf = if i <= 0x16 {
        i as u32
    } else if i < 0x17 + 9 {
        0x8000_0000 + (i - 0x17) as u32
    } else {
        EXTRA[i - 0x17 - 9]
    };
    (leaf, SUBS[seed % SUBS.len()])
}
fn equivalent(mut a: Answer, mut b: Answer, leaf: u32) -> bool {
    // Intel SDM: initial APIC ID and x2APIC topology ID identify this CPU.
    if leaf == 1 {
        a[1] &= 0x00ff_ffff;
        b[1] &= 0x00ff_ffff;
    }
    if leaf == 0xb {
        a[3] = 0;
        b[3] = 0;
    }
    a == b
}
fn leaf_check(leaf: u32, sub: u32, r: Answer) -> Option<String> {
    if r.iter().any(|v| *v > u32::MAX as u64) {
        return Some(format!("I1 upper CPUID register bits: {r:x?}"));
    }
    let indexed_zero =
        (leaf == 4 && sub > 0) || (leaf == 7 && sub > 0) || leaf == 0xa || leaf == 0xd;
    let unsupported = (leaf > 0x16 && leaf < 0x8000_0000) || (leaf > 0x8000_0008);
    if (indexed_zero || unsupported) && r != [0; 4] {
        return Some(format!(
            "I1 unsupported/indexed leaf={leaf:#x} sub={sub:#x} expected=[0,0,0,0] actual={r:x?}"
        ));
    }
    if leaf == 0xb && sub > 1 && (r[0] != 0 || r[1] != 0 || r[2] & !0xff != 0) {
        return Some(format!(
            "I1 topology must terminate: leaf=0xb sub={sub:#x} actual={r:x?}"
        ));
    }
    None
}
fn features(leaf: u32, sub: u32, r: Answer) -> Option<String> {
    if sub != 0 {
        return None;
    }
    let regs: &[usize] = match leaf {
        1 => &[2, 3],
        7 => &[1, 2, 3],
        0x8000_0001 => &[2, 3],
        0x8000_0007 => &[3],
        _ => &[],
    };
    for &reg in regs {
        let mut mask = policy::CAPABILITIES
            .iter()
            .filter(|c| c.0 == leaf && c.1 == reg)
            .fold(0, |m, c| m | c.2);
        if leaf == 1 && reg == 3 && cfg!(feature = "ext-smp-ipi") {
            mask |= 1 << 28;
        }
        if r[reg] != mask {
            return Some(format!(
                "I2 advertise subset leaf={leaf:#x} reg={reg} expected={mask:#x} actual={:#x}",
                r[reg]
            ));
        }
    }
    None
}
fn cpuid_trace(s: &Trace) -> (String, Option<String>, Counts) {
    dispatch::reset();
    let mut a = dispatch::Cpu::new();
    let mut b = dispatch::Cpu::new();
    let (leaf, sub) = leaf_case(s.seed);
    let mut replies = vec![];
    let mut why = None;
    for &act in &s.steps {
        let r = query(
            if act == 0 { &mut a } else { &mut b },
            act as usize,
            act != 0,
            leaf,
            sub,
        );
        let direct = if act == 0 || !cfg!(feature = "ext-smp-ipi") {
            let v = con::cpuid_result(leaf, sub);
            [v.0, v.1, v.2, v.3]
        } else {
            #[cfg(feature = "ext-smp-ipi")]
            {
                let v = crate::boot::smp::cpuid(1, leaf, sub);
                [v.0, v.1, v.2, v.3]
            }
            #[cfg(not(feature = "ext-smp-ipi"))]
            {
                unreachable!()
            }
        };
        // BSP uses the SMP wrapper when armed, with initial APIC ID zero.
        #[cfg(feature = "ext-smp-ipi")]
        let direct = if act == 0 {
            let v = crate::boot::smp::cpuid(0, leaf, sub);
            [v.0, v.1, v.2, v.3]
        } else {
            direct
        };
        if r != direct {
            why = Some(format!(
                "I1 carrier registers differ from filter: {r:x?} vs {direct:x?}"
            ));
        }
        why = why
            .or_else(|| leaf_check(leaf, sub, r))
            .or_else(|| features(leaf, sub, r));
        replies.push((act, r));
    }
    if replies.len() == 2 && !equivalent(replies[0].1, replies[1].1, leaf) {
        why = Some(format!(
            "I4 unarchitected CPUID asymmetry leaf={leaf:#x} sub={sub:#x} replies={replies:x?}"
        ));
    }
    (
        format!("{leaf:x}/{sub:x}/{replies:x?}"),
        why,
        Counts::default(),
    )
}

fn shadow_trace(s: &Trace) -> (String, Option<String>, Counts) {
    dispatch::reset();
    let mut cpus: [dispatch::Cpu; 4] = std::array::from_fn(|_| dispatch::Cpu::new());
    let mut expected = [[0u64; 3]; 4];
    let mut reads = vec![];
    let mut why = None;
    let reg = s.seed % 3;
    let ap = s.seed >= 3;
    let slot = usize::from(ap);
    let index = [0xc000_0080, 0xc000_0100, 0xc000_0101][reg];
    if reg == 0 {
        cpus[slot].shadow[0] = 0x901;
        dispatch::native(slot, 0, 0x901);
        expected[slot][0] = 0x901;
    }
    for &act in &s.steps {
        match act {
            0 => {
                let v = if reg == 0 {
                    0x901
                } else {
                    0xffff_8000_1234_5000
                };
                msr(&mut cpus[slot], slot, ap, index, true, v);
                expected[slot][reg] = if reg == 0 && cfg!(feature = "ext-smp-concurrency") {
                    v | (expected[slot][reg] & 0x400)
                } else {
                    v
                };
            }
            // Hardware FSGSBASE/CR0/EFER activity is a supplied door input.
            1 => {
                let v = if reg == 0 {
                    expected[slot][0] | 0x400
                } else {
                    0x1234_5678_9abc
                };
                dispatch::native(slot, reg, v);
                expected[slot][reg] = v;
            }
            2 => {
                let got = msr(&mut cpus[slot], slot, ap, index, false, 0);
                reads.push(got);
                if got != expected[slot][reg] {
                    why = Some(format!(
                        "I3 read live sreg MSR={index:#x} expected={:#x} actual={got:#x}",
                        expected[slot][reg]
                    ));
                }
            }
            3 => {
                let other = slot ^ 1;
                let v = if reg == 0 { 0x800 } else { 0xabcd_5678 };
                msr(&mut cpus[other], other, other == 1, index, true, v);
                expected[other][reg] = if reg == 0 && cfg!(feature = "ext-smp-concurrency") {
                    v | (expected[other][reg] & 0x400)
                } else {
                    v
                };
            }
            4 => {
                let v = if reg == 0 { 0x100 } else { 0xfeed_beef };
                msr(&mut cpus[2], 2, false, index, true, v);
                expected[2][reg] = if reg == 0 && cfg!(feature = "ext-smp-concurrency") {
                    v | (expected[2][reg] & 0x400)
                } else {
                    v
                };
            }
            5 => {
                let got = msr(&mut cpus[2], 2, false, index, false, 0);
                if got != expected[2][reg] {
                    why = Some("I5 another domain leaked into read".into());
                }
            }
            _ => unreachable!(),
        }
        for c in 0..4 {
            if dispatch::door(c) != expected[c] {
                why = Some(format!("I5 adjacent sreg/cpu/domain mutation c={c}"));
            }
        }
        if why.is_some() {
            break;
        }
    }
    (
        format!(
            "{expected:x?}/{reads:x?}/{:?}",
            cpus.iter().map(|c| c.shadow).collect::<Vec<_>>()
        ),
        why,
        Counts::default(),
    )
}
fn fallback_trace(s: &Trace) -> (String, Option<String>, Counts) {
    dispatch::reset();
    let mut a = dispatch::Cpu::new();
    let mut b = dispatch::Cpu::new();
    let index = MSRS[s.seed];
    let mut replies = vec![];
    let mut why = None;
    let kind = con::msr_write_kind(index);
    if !matches!(kind, con::MsrWrite::Swallow | con::MsrWrite::Unsupported) {
        return (format!("delegated-{index:x}"), None, Counts::default());
    }
    for &act in &s.steps {
        let write = act & 1 != 0;
        let ap = act >= 2;
        let slot = usize::from(ap);
        let c = if ap { &mut b } else { &mut a };
        let value = msr(c, slot, ap, index, write, u64::MAX);
        if c.stopped || (!write && value != 0) || dispatch::door(slot) != [0; 3] {
            why = Some(format!(
                "I3/I4 fallback MSR={index:#x} write={write} cpu={slot} expected=zero/drop live actual={value:#x} stopped={}",
                c.stopped
            ));
        }
        replies.push((slot, write, if write { 0 } else { value }));
    }
    (
        format!(
            "{index:x}/{replies:x?}/{:?}/{:?}",
            dispatch::door(0),
            dispatch::door(1)
        ),
        why,
        Counts::default(),
    )
}
fn bitmap_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let bitmap = native::bitmap();
    let swaps = native::swaps();
    let mut why = None;
    for &act in &s.steps {
        let band = if act & 1 != 0 { 0xc000_0000 } else { 0 };
        let write = act >= 2;
        for lo in (s.seed * 1024) as u32..((s.seed + 1) * 1024) as u32 {
            let i = band + lo;
            let actual = native::intercept(&bitmap, i, write);
            let expected = !swaps.contains(&i);
            if actual != expected {
                why = Some(format!(
                    "I3 native bitmap adjacent index MSR={i:#x} write={write} expected-intercept={expected} actual={actual}"
                ));
            }
        }
    }
    (format!("{bitmap:?}/{:?}", s.steps), why, Counts::default())
}
fn class_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let mut why = None;
    let mut summary = vec![];
    for &act in &s.steps {
        let band = if act & 1 != 0 { 0xc000_0000 } else { 0 };
        for lo in (s.seed * 1024) as u32..((s.seed + 1) * 1024) as u32 {
            let i = band + lo;
            let expected = if i == 0x1b || i == 0x6e0 || (0x800..=0x8ff).contains(&i) {
                con::MsrWrite::Apic
            } else {
                match i {
                    0xc000_0080 => con::MsrWrite::Efer,
                    0xc000_0100 => con::MsrWrite::FsBase,
                    0xc000_0101 => con::MsrWrite::GsBase,
                    0xc000_0081 | 0xc000_0082 | 0xc000_0083 | 0xc000_0102 => {
                        con::MsrWrite::Unsupported
                    }
                    _ => con::MsrWrite::Swallow,
                }
            };
            let read = con::msr_read_kind(i);
            let write = con::msr_write_kind(i);
            if read != expected || write != expected {
                why = Some(format!(
                    "I3 MSR class mismatch index={i:#x} expected={expected:?} read={read:?} write={write:?}"
                ));
            }
            summary.push(format!("{i:x}:{read:?}/{write:?}"));
        }
    }
    (summary.join(";"), why, Counts::default())
}
fn svm_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let b = crate::enum_svm::bitmap();
    let mut why = None;
    let mut values = vec![];
    for &act in &s.steps {
        let band = [0, 0xc000_0000, 0xc001_0000][s.seed / 8];
        for lo in ((s.seed % 8) * 1024) as u32..(((s.seed % 8) + 1) * 1024) as u32 {
            let i = band + lo;
            let expected = i == 0x1b
                || i == 0x6e0
                || (0x800..=0x8ff).contains(&i)
                || [0xc000_0080, 0xc000_0100, 0xc000_0101].contains(&i);
            let got = crate::enum_svm::intercept(&b, i, act != 0);
            values.push(got);
            if got != expected {
                why = Some(format!(
                    "I3 SVM default MSRPM index={i:#x} write={} expected={expected} actual={got}",
                    act != 0
                ));
            }
        }
    }
    // Invalid programming must leave every neighbor bit untouched.
    for i in [0x2000, 0xbfff_ffff, 0xc000_2000, 0xc001_2000, u32::MAX] {
        let mut probe = b;
        if crate::enum_svm::program(&mut probe, i, true, true, true) || probe != b {
            why = Some(format!("I3 invalid SVM MSRPM index mutates bitmap {i:#x}"));
        }
    }
    (format!("{values:?}"), why, Counts::default())
}
fn base_trace(s: &Trace) -> (String, Option<String>, Counts) {
    dispatch::reset();
    let mut cpu = dispatch::Cpu::new();
    let ap = s.seed == 1;
    #[cfg(feature = "ext-smp-ipi")]
    if ap {
        cpu.lapic = con::Lapic::ap();
    }
    let slot = usize::from(ap);
    let initial = msr(&mut cpu, slot, ap, 0x1b, false, 0);
    let version = msr(&mut cpu, slot, ap, 0x803, false, 0);
    let mut expected = initial;
    let mut replies = vec![];
    let mut why = None;
    for &act in &s.steps {
        if act < 4 {
            let v = [0, u64::MAX, 1 << 10, 1 << 11][act as usize];
            msr(&mut cpu, slot, ap, 0x1b, true, v);
            expected = (expected & !0xc00) | (v & 0xc00);
        } else {
            let got = msr(&mut cpu, slot, ap, 0x1b, false, 0);
            replies.push(got);
            if got != expected {
                why = Some(format!(
                    "I3 APIC_BASE documented masked class expected={expected:#x} actual={got:#x}"
                ));
            }
        }
        if dispatch::door(slot) != [0; 3] || msr(&mut cpu, slot, ap, 0x803, false, 0) != version {
            why = Some("I5 APIC_BASE write mutates adjacent register".into());
        }
    }
    (
        format!("{initial:x}/{expected:x}/{replies:x?}"),
        why,
        Counts::default(),
    )
}
fn legality_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let old = if s.seed & 1 != 0 { 0x100 } else { 0 };
    let pg = if s.seed & 2 != 0 { 1u64 << 31 } else { 0 };
    let vals = [0, 1, 0x100, 0x400, 0x800, 0xd01, 2, u64::MAX];
    let mut replies = vec![];
    let mut why = None;
    for &act in &s.steps {
        let value = vals[act as usize];
        let expected = value & !0xd01 != 0 || (pg != 0 && (value ^ old) & 0x100 != 0);
        let got = native::illegal(value, pg, old);
        replies.push(got);
        if got != expected {
            why = Some(format!(
                "I3 EFER #GP class value={value:#x} pg={pg:#x} old={old:#x}"
            ));
        }
    }
    (format!("{replies:?}"), why, Counts::default())
}
fn witness(name: &str, depth: usize, run: impl Fn(&Trace) -> (String, Option<String>, Counts)) {
    prefixes(name, 1, 1, depth, run).print(name);
}
pub fn run() {
    prefixes(
        "ENUM CPUID contract I1 I2 I4 I6",
        40 * SUBS.len(),
        2,
        2,
        cpuid_trace,
    )
    .print("ENUM CPUID contract I1 I2 I4 I6");
    prefixes("ENUM MSR live state I3 I5 I6", 6, 6, 3, shadow_trace)
        .print("ENUM MSR live state I3 I5 I6");
    prefixes(
        "ENUM fallback policy I3 I4 I5 I6",
        MSRS.len(),
        4,
        2,
        fallback_trace,
    )
    .print("ENUM fallback policy I3 I4 I5 I6");
    prefixes("ENUM bitmap all 16384 indexes", 8, 4, 2, bitmap_trace)
        .print("ENUM bitmap all 16384 indexes");
    prefixes("ENUM classes all 16384 indexes", 8, 2, 2, class_trace)
        .print("ENUM classes all 16384 indexes");
    prefixes("ENUM SVM MSRPM all 24576 indexes", 24, 2, 2, svm_trace)
        .print("ENUM SVM MSRPM all 24576 indexes");
    prefixes("ENUM APIC_BASE masked policy", 2, 5, 3, base_trace)
        .print("ENUM APIC_BASE masked policy");
    prefixes("ENUM EFER legality classes", 4, 8, 2, legality_trace)
        .print("ENUM EFER legality classes");
    witness("F-ENUM-1 indexed leaf7", 1, |s| {
        let v = con::cpuid_result(7, 1);
        (
            format!("{v:x?}"),
            (!s.steps.is_empty() && v != (0, 0, 0, 0))
                .then(|| format!("CPUID(7,1) expected=zero actual={v:x?}")),
            Counts::default(),
        )
    });
    for (id, reg) in [
        ("F-ENUM-2 FS GS live read", 1),
        ("F-ENUM-3 EFER LMA live read", 0),
    ] {
        witness(id, 2, |s| {
            let mut t = s.clone();
            t.seed = reg;
            t.steps = vec![1, 2][..s.steps.len()].to_vec();
            shadow_trace(&t)
        });
    }
    witness("F-ENUM-4 AP fallback symmetry", 1, |s| {
        let mut t = s.clone();
        t.seed = MSRS.iter().position(|i| *i == 0xc000_0081).unwrap();
        t.steps = vec![2][..s.steps.len()].to_vec();
        fallback_trace(&t)
    });
    witness("F-ENUM-5 absent MSR facilities", 1, |s| {
        let v = con::cpuid_result(1, 0).3;
        let absent = (1 << 7) | (1 << 12) | (1 << 14) | (1 << 16);
        (
            format!("{v:x}"),
            (!s.steps.is_empty() && v & absent != 0).then(|| {
                format!(
                    "CPUID.1.EDX advertises zero/drop MCE MTRR MCA PAT: {:#x}",
                    v & absent
                )
            }),
            Counts::default(),
        )
    });
    // No timer/IRQ state is authored by this lane. This model overlap is
    // deliberately retained with a corrected-state pin, never fixed here.
    witness("F-ENUM-6 APIC read-only overlap", 2, |s| {
        let mut l = con::Lapic::new();
        let old = l.read(0x803);
        if !s.steps.is_empty() {
            l.write(0x803, 0xdead_beef);
        }
        let got = l.read(0x803);
        (format!("{old:x}/{got:x}"),(s.steps.len()==2&&got!=old).then(||format!("WRMSR x2APIC VERSION=0xdeadbeef; RDMSR expected={old:#x} actual={got:#x}; overlap IRQ/APIC owner")),Counts::default())
    });
    witness("F-ENUM-8 Intel reserved extended bits", 1, |s| {
        let v = con::cpuid_result(0x8000_0001, 0).3;
        (
            format!("{v:x}"),
            (!s.steps.is_empty() && v & 0x101 != 0).then(|| {
                format!(
                    "GenuineIntel CPUID.80000001.EDX reserved bits0/8 expected=0 actual={:#x}",
                    v & 0x101
                )
            }),
            Counts::default(),
        )
    });
    #[cfg(feature = "ext-smp-ipi")]
    witness("F-ENUM-7 topology terminator", 1, |s| {
        let v = crate::boot::smp::cpuid(1, 0xb, 256);
        (
            format!("{v:x?}"),
            (!s.steps.is_empty() && v.2 & !0xff != 0)
                .then(|| format!("CPUID(0xb,256) expected-type=0 actual={v:x?}")),
            Counts::default(),
        )
    });
    #[cfg(feature = "ext-smp-ipi")]
    witness("SPEC-ENUM-1 raw symmetry", 2, |s| {
        let a = crate::boot::smp::cpuid(0, 1, 0);
        let b = crate::boot::smp::cpuid(1, 1, 0);
        (
            format!("{a:x?}/{b:x?}"),
            (s.steps.len() == 2 && a != b)
                .then(|| format!("architected initial APIC ID differs: cpu0={a:x?} cpu1={b:x?}")),
            Counts::default(),
        )
    });
    // Values are observations, including unavailable classes; they are not
    // a fabricated guest execution or a claim of a real hardware MSR read.
    for index in MSRS {
        let r = native::intercept(&native::bitmap(), index, false);
        let class = if !r {
            "native-swap (hardware read not-run)"
        } else {
            match con::msr_read_kind(index) {
                con::MsrWrite::Efer => "live-sreg; illegal EFER WRMSR #GP in VMX fold",
                con::MsrWrite::FsBase | con::MsrWrite::GsBase => "live-sreg shadow-accept",
                con::MsrWrite::Apic => {
                    "delegated LAPIC (APIC_BASE masked; readonly overlap retained)"
                }
                _ => "emulated-constant zero; silently-ignored write",
            }
        };
        println!(
            "VERDICT MSR {index:#010x} read={:?} write={:?} bitmap-r={r} bitmap-w={} svm-intercept={} vmx-class={class}",
            con::msr_read_kind(index),
            con::msr_write_kind(index),
            native::intercept(&native::bitmap(), index, true),
            crate::enum_svm::intercept(&crate::enum_svm::bitmap(), index, false)
        );
    }
    let bits = con::cpuid_result(0x8000_0008, 0).0;
    println!(
        "SPEC-ENUM-2 address widths: phys={} virt={} (EAX low byte / next byte)",
        bits & 255,
        (bits >> 8) & 255
    );
    println!(
        "carrier=not-run /dev/kvm unavailable; real native MSR reads and instruction support=not-run; explicit hardware-input substitute"
    );
}
