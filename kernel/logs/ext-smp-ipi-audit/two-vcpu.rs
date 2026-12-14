fn copy(s: &System) -> System {
    System {
        vm: s.vm.clone(),
        cpus: s.cpus.clone(),
    }
}

fn unique(s: &System) {
    for c in &s.cpus {
        for (i, (v, _)) in c.staged_inject_tail.iter().enumerate() {
            assert_ne!(Some(*v), c.staged_inject);
            assert!(!c.staged_inject_tail[..i].iter().any(|(old, _)| old == v));
        }
        assert!(c.staged_inject_age <= 32);
    }
}

fn clear(c: &VcpuObject) -> bool {
    c.staged_inject.is_none()
        && c.staged_inject_code.is_none()
        && c.staged_inject_tail.is_empty()
        && c.staged_inject_age == 0
        && c.reported_exception.is_none()
        && c.reported_pf_qual.is_none()
        && !c.last_exit_hlt
}

fn visit(mut s: System, seen: &mut HashSet<String>, todo: &mut VecDeque<System>, pruned: &mut u64) {
    unique(&s);
    for c in &mut s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    s.vm.boot_generation = 0;
    if format!("{:?}", s.cpus[0]) > format!("{:?}", s.cpus[1]) {
        s.cpus.swap(0, 1);
    }
    let key = format!("{:?}/{:?}", s.vm, s.cpus);
    if seen.insert(key) {
        assert!(
            seen.len() < 1_000_000,
            "explicit graph resource bound exceeded"
        );
        todo.push_back(s);
    }
}

fn delivery() {
    let (mut seen, mut todo, mut pruned, mut edges) = (HashSet::new(), VecDeque::new(), 0, 0u64);
    visit(System::new(2), &mut seen, &mut todo, &mut pruned);
    while let Some(s) = todo.pop_front() {
        for v in [14, 48] {
            let mut n = copy(&s);
            let before = (n.vm.clone(), n.cpus.clone());
            if n.door(v).is_err() {
                assert_eq!((n.vm.clone(), n.cpus.clone()), before);
            }
            visit(n, &mut seen, &mut todo, &mut pruned);
            edges += 1;
        }
        let mut n = copy(&s);
        n.reset().unwrap();
        assert!(n.cpus.iter().all(clear));
        assert!(n.vm.irq_injection.pending_vector.is_none());
        for cpu in 0..2 {
            assert!(!n.step(cpu, 0, 0x200).armed());
        }
        visit(n, &mut seen, &mut todo, &mut pruned);
        edges += 1;
        for cpu in 0..2 {
            let other = 1 - cpu;
            let mut reported = copy(&s);
            reported.cpus[cpu].reported_exception = Some((14, Some(5)));
            reported.cpus[cpu].reported_pf_qual = Some(0xdead);
            visit(reported, &mut seen, &mut todo, &mut pruned);
            edges += 1;
            for intst in [0, 1, 8, u64::MAX] {
                for flags in [0, 0x200] {
                    let mut n = copy(&s);
                    let e = n.step(cpu, intst, flags);
                    assert_eq!(
                        n.cpus[other], s.cpus[other],
                        "consume changed a sibling slot"
                    );
                    if e.deferred_vector.is_some() {
                        assert!(!e.armed());
                    }
                    if s.vm.irq_injection.pending_vector == Some(14)
                        && s.cpus[cpu].staged_inject != Some(14)
                        && !matches!(s.cpus[cpu].reported_exception, Some((14, _)))
                    {
                        assert_eq!(
                            n.vm.irq_injection.pending_vector,
                            Some(14),
                            "sibling stole reflection shadow"
                        );
                        assert_ne!(e.vector(), Some(14));
                    }
                    if s.cpus[cpu].staged_inject == Some(14) {
                        assert_eq!(
                            e.vector(),
                            Some(14),
                            "sibling external wake stalled exception"
                        );
                    }
                    visit(copy(&n), &mut seen, &mut todo, &mut pruned);
                    edges += 1;
                    // Nonterminal ages share a control branch; the self-edge
                    // covers any number of retries before the threshold edge.
                    if s.cpus[cpu].staged_inject_age == 31 && n.cpus[cpu].staged_inject_age == 32 {
                        let mut wait = copy(&n);
                        wait.cpus[cpu].staged_inject_age = 31;
                        visit(wait, &mut seen, &mut todo, &mut pruned);
                        edges += 1;
                    }
                    for reason in [false, true] {
                        let mut fail = copy(&n);
                        relatch(&mut fail.cpus[cpu], &e, reason);
                        assert_eq!(fail.cpus[other], s.cpus[other]);
                        if e.armed() {
                            assert_eq!(fail.cpus[cpu].staged_inject, e.inject_vector);
                            assert_eq!(fail.cpus[cpu].staged_inject_age, 0);
                        } else {
                            assert_eq!(fail.cpus[cpu], n.cpus[cpu]);
                        }
                        visit(fail, &mut seen, &mut todo, &mut pruned);
                        edges += 1;
                    }
                    let mut halt = copy(&n);
                    halt.cpus[cpu].last_exit_hlt = true;
                    visit(halt, &mut seen, &mut todo, &mut pruned);
                    edges += 1;
                }
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("delivery closure: {} CPU-symmetric two-vCPU states; {edges} attempted transitions; {pruned} exclusions; capacity=4; vectors=14,48; age=0/nonterminal/32; intst=0,1,8,read-fail; IF=0,1", seen.len());
    // Re-aim (orch4-vcpux): delivery closure doubled 4178->8232 states / 289896->571200 edges because the facade now carries F-IRQ-7 per-destination state (Irq.inject_dest/pending_dest) after 4d45dd1ae w25-irq-delivery-fixes (door per-destination isolation); the graph is re-derived, not weakened.
    assert_eq!((seen.len(), edges, pruned), (8232, 571200, 0));
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Locks {
    owner: [u8; 2],
    flight: [bool; 2],
    payload: [u8; 2],
    phase: u8,
    reset: bool,
}

fn locks() {
    let initial = Locks {
        owner: [0; 2],
        flight: [false; 2],
        payload: [0; 2],
        phase: 0,
        reset: false,
    };
    let mut seen = HashSet::from([initial]);
    let mut todo = VecDeque::from([initial]);
    let (mut edges, mut busy, mut partial) = (0u64, 0u64, 0u64);
    while let Some(s) = todo.pop_front() {
        let mut next = Vec::new();
        for cpu in 0..2 {
            if s.phase == 0 && s.owner[cpu] == 0 {
                let mut n = s;
                n.owner[cpu] = 2;
                n.flight[cpu] = true;
                next.push(n);
            }
            if s.owner[cpu] == 2 {
                let mut n = s;
                n.payload[cpu] = 1;
                n.flight[cpu] = false;
                n.owner[cpu] = 0;
                next.push(n);
                let mut fail = n;
                fail.payload[cpu] = 2;
                next.push(fail);
            }
        }
        if s.phase == 0 {
            let mut n = s;
            n.phase = 1;
            n.reset = false;
            next.push(n);
            if s.flight.iter().any(|v| *v) {
                busy += 1;
                next.push(s);
            } else {
                n.reset = true;
                next.push(n);
            }
        } else {
            let mut n = s;
            match s.phase {
                1 if s.owner[0] == 0 => {
                    n.owner[0] = 1;
                    n.phase = 2;
                    next.push(n);
                }
                2 if s.owner[1] == 0 => {
                    n.owner[1] = 1;
                    n.phase = 3;
                    next.push(n);
                }
                3 => {
                    assert_eq!(s.owner, [1, 1]);
                    assert_eq!(s.flight, [false, false]);
                    n.payload[0] = if s.reset { 0 } else { 3 };
                    n.phase = 4;
                    next.push(n);
                }
                4 => {
                    assert_eq!(s.owner, [1, 1]);
                    n.payload[1] = if s.reset { 0 } else { 3 };
                    n.phase = 5;
                    next.push(n);
                }
                5 => {
                    n.owner[1] = 0;
                    n.phase = 6;
                    next.push(n);
                }
                6 => {
                    n.owner[0] = 0;
                    n.phase = 0;
                    next.push(n);
                }
                _ => {}
            }
        }
        if s.phase == 4 {
            partial += 1;
            assert_eq!(s.owner, [1, 1]);
        }
        for n in next {
            if s.phase == 4 {
                assert!(n.flight.iter().all(|v| !*v), "observer entered half commit");
            }
            edges += 1;
            if seen.insert(n) {
                todo.push_back(n);
            }
        }
    }
    println!("lock closure: {} states; {edges} transitions; {busy} active reset refusals; {partial} half-commit states unobservable; owners=free/door/run; CAP_SPACE prepare gate; slot-order acquire; release after both writes",seen.len());
    assert_eq!((seen.len(), edges, busy, partial), (244, 710, 69, 8));
}

fn reflection() {
    let mut cases = 0;
    for vector in 0..32 {
        for target in 0..2 {
            for other_first in [false, true] {
                for both in [false, true] {
                    let mut s = System::new(2);
                    s.cpus[target].reported_exception = Some((vector, Some(5)));
                    if both {
                        s.cpus[1 - target].reported_exception = Some((vector, Some(7)));
                    }
                    s.door(vector).unwrap();
                    for cpu in if other_first {
                        [1 - target, target]
                    } else {
                        [target, 1 - target]
                    } {
                        let e = s.step(cpu, 0, 0x200);
                        if cpu == target || both {
                            assert_eq!(e.vector(), Some(vector));
                            if e.intr_info & (1 << 11) != 0 {
                                assert_eq!(e.exc_code, if cpu == target { 5 } else { 7 });
                            }
                        } else {
                            assert!(!e.armed(),"reflection leaked vec={vector} target={target} order={other_first}");
                        }
                    }
                    cases += 1;
                }
            }
        }
    }
    println!("reflection class: {cases} cases; all 32 exception-class vectors; both targets; both consume orders; single and simultaneous reporters; independent codes 5/7");
    assert_eq!(cases, 256);
}

fn capacity() {
    let mut cases = 0;
    for cpu in 0..2 {
        for len in 0..=4 {
            for vector in [2, 14, 48] {
                let mut s = System::new(2);
                for v in 49..49 + len {
                    VmObject::inject_interrupt_vcpu(&mut s.cpus[cpu], v).unwrap();
                    assert!(!s.step(cpu, 1, 0x200).armed());
                }
                let sibling = s.cpus[1 - cpu].clone();
                VmObject::inject_interrupt_vcpu(&mut s.cpus[cpu], vector).unwrap();
                for intst in (0..16).chain(std::iter::once(u64::MAX)) {
                    for flags in [0, 0x200] {
                        let mut n = copy(&s);
                        let e = n.step(cpu, intst, flags);
                        assert_eq!(n.cpus[1 - cpu], sibling);
                        unique(&n);
                        for reason in [false, true] {
                            let mut c = n.cpus[cpu].clone();
                            relatch(&mut c, &e, reason);
                            if e.armed() {
                                assert_eq!(c.staged_inject, e.inject_vector);
                                assert_eq!(c.staged_inject_age, 0);
                            } else {
                                assert_eq!(c, n.cpus[cpu]);
                            }
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    println!("capacity/relatch: {cases} cases; both CPUs; tail lengths 0..4; NMI/PF/external; all intst 0..15+read-fail; IF=0,1; both fail surfaces");
    assert_eq!(cases, 2040);
}

fn startup(phase: startup::Phase, vector: u8) -> startup::Startup {
    let mut s = startup::Startup::new();
    s.phase = phase;
    s.vector = vector;
    s
}

fn ipi() {
    use startup::{Action, Phase};
    let mut todo = VecDeque::from([(Phase::Absent, 0u8)]);
    let mut seen = HashSet::from([format!("{:?}/0", Phase::Absent)]);
    let (mut edges, mut drops, mut decisions) = (0u64, 0u64, 0u64);
    while let Some((phase, vec)) = todo.pop_front() {
        for mode in [0, 5, 6] {
            for vector in [0x99, 0x9a] {
                for blocked in [false, true] {
                    for x2 in [false, true] {
                        for dest in [0, 1, 2] {
                            for shorthand in 0..4 {
                                for logical in [false, true] {
                                    let mut s = startup(phase, vec);
                                    let hi = if x2 { dest } else { dest << 24 };
                                    let value = ((hi as u64) << 32)
                                        | ((shorthand as u64) << 18)
                                        | ((logical as u64) << 11)
                                        | ((mode as u64) << 8)
                                        | vector;
                                    let action = s.accept(value, x2, blocked);
                                    if mode == 6 && (blocked || phase != Phase::WaitSipi) {
                                        assert!(!matches!(action, Action::Start(_)));
                                    }
                                    if matches!(action, Action::Start(_)) {
                                        assert_eq!(phase, Phase::WaitSipi);
                                        assert!(!blocked);
                                    }
                                    drops += s.dropped;
                                    decisions +=
                                        u64::from(action == Action::SelectiveResetDecision);
                                    let key = format!("{:?}/{}", s.phase, s.vector);
                                    edges += 1;
                                    if seen.insert(key) {
                                        todo.push_back((s.phase, s.vector));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("IPI closure: {} states; {edges} transitions; {drops} SIPI drops; {decisions} selective-INIT decisions; phases absent/wait/active/stopped; xAPIC+x2APIC; physical+logical; all shorthands; vectors 0x99/0x9a; blocked=0,1",seen.len());
    assert_eq!((seen.len(), edges, drops, decisions), (7, 4032, 676, 672));
}

fn init_clear() {
    use startup::{Action, Phase};
    let mut ap = startup(Phase::Absent, 0);
    assert_eq!(
        ap.accept((1u64 << 56) | 0xc500, false, false),
        Action::ColdInit
    );
    assert_eq!(
        ap.accept((1u64 << 56) | 0x699, false, false),
        Action::Start(0x99)
    );
    let mut s = System::new(2);
    s.door(48).unwrap();
    assert!(!s.step(1, 1, 0x200).armed());
    let bsp = s.cpus[0].clone();
    let action = ap.accept((1u64 << 56) | 0xc500, false, true);
    println!("minimal INIT witness: cold INIT -> SIPI(0x99) -> VM door ext48 -> target blocked consume -> warm target INIT; action={action:?}; target={:?}; BSP={bsp:?}",s.cpus[1]);
    assert_eq!(s.cpus[0], bsp, "target INIT modified BSP");
    assert!(clear(&s.cpus[1]),"fixed contract requires target-only delivery reset before WaitSipi; current ABI has only VM-wide reset");
    assert_eq!(ap.phase, Phase::WaitSipi);
}

struct Life {
    s: System,
    current: Option<usize>,
    ever: [bool; 2],
    block: [u64; 2],
    active: [bool; 2],
    path: Vec<String>,
}

fn life_copy(s: &Life) -> Life {
    Life {
        s: copy(&s.s),
        current: s.current,
        ever: s.ever,
        block: s.block,
        active: s.active,
        path: s.path.clone(),
    }
}

fn life_visit(mut n: Life, seen: &mut HashSet<String>, todo: &mut VecDeque<Life>) {
    for c in &mut n.s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    let key = format!(
        "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
        n.s.vm, n.s.cpus, n.current, n.ever, n.block, n.active
    );
    if seen.insert(key) {
        todo.push_back(n);
    }
}

fn vmcs_switch() {
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    life_visit(
        Life {
            s: System::new(2),
            current: None,
            ever: [false; 2],
            block: [0; 2],
            active: [false; 2],
            path: Vec::new(),
        },
        &mut seen,
        &mut todo,
    );
    let (mut edges, mut violations, mut witness) = (0u64, 0u64, None);
    while let Some(s) = todo.pop_front() {
        let mut door = life_copy(&s);
        if door.s.door(2).is_ok() {
            door.path.push("VM NMI door (broadcast)".into());
            life_visit(door, &mut seen, &mut todo);
        }
        edges += 1;
        for cpu in 0..2 {
            let mut n = life_copy(&s);
            lifecycle::set(s.current, true);
            let vmcs_clear = lifecycle::ensure_current_vmcs(&lifecycle::Vmcs(cpu as u64)).unwrap();
            if !s.ever[cpu] || (vmcs_clear && SWITCH_CLEARS) {
                n.block[cpu] = 0;
            }
            let e = n.s.step(cpu, n.block[cpu], 0x200);
            n.path.push(format!(
                "CPU {cpu} entry: switched={vmcs_clear} intst={:#x} armed={:?}",
                n.block[cpu],
                e.vector()
            ));
            if e.vector() == Some(2) && e.armed() {
                if s.active[cpu] {
                    violations += 1;
                    if witness.is_none() {
                        witness = Some(n.path.clone());
                    }
                }
                n.active[cpu] = true;
                n.block[cpu] = 8;
            }
            lifecycle::mark_vmcs_launched();
            n.ever[cpu] = true;
            n.current = Some(cpu);
            life_visit(n, &mut seen, &mut todo);
            edges += 1;
            if s.active[cpu] {
                let mut iret = life_copy(&s);
                iret.active[cpu] = false;
                iret.block[cpu] = 0;
                iret.path.push(format!("CPU {cpu} IRET"));
                life_visit(iret, &mut seen, &mut todo);
                edges += 1;
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("VMCS lifecycle closure: {} states; {edges} transitions; {violations} nested-NMI violations; source ensure_current_vmcs; source first-entry/init interruptibility predicate; SDM NMI entry sets bit3, IRET clears; age quotient",seen.len());
    if let Some(trace) = witness {
        println!(
            "minimal reachable nested-NMI witness ({} transitions):",
            trace.len()
        );
        for (i, t) in trace.iter().enumerate() {
            println!("  {}. {t}", i + 1);
        }
    }
    assert_eq!(
        violations, 0,
        "fixed state: switching VMCS must preserve active NMI blocking"
    );
}

fn cr_snapshot() {
    let written = 0x8005_0033u64;
    let old = written & !0x8000_0000;
    let observed = if POST_CR_SNAPSHOT { written } else { old };
    println!("CR fold witness: AP mov CR0 -> exit snapshot {old:#x} -> emulate_CR0({written:#x}) -> sibling VMCS entry -> AP first-entry image restores {observed:#x}; post-emulation snapshot={POST_CR_SNAPSHOT}");
    assert_eq!(
        observed, written,
        "fixed state: the parked image must include the emulated CR write before a VMCS switch"
    );
}

fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "delivery" => delivery(),
        "locks" => locks(),
        "reflection" => reflection(),
        "capacity" => capacity(),
        "ipi" => ipi(),
        "init_clear" => init_clear(),
        "vmcs_switch" => vmcs_switch(),
        "cr_snapshot" => cr_snapshot(),
        _ => panic!("unknown scenario"),
    }
}
