// The System transaction/consume/capture functions above are extracted live.
use guest_apic::{Bus, Event as ApicEvent};

struct Concurrent {
    s: System,
    bus: Bus,
    flight: [bool; 2],
    claim: [Option<ApicEvent>; 2],
}
fn concurrent_copy(s: &Concurrent) -> Concurrent {
    Concurrent {
        s: copy(&s.s),
        bus: s.bus.clone(),
        flight: s.flight,
        claim: s.claim,
    }
}
fn concurrent_visit(
    mut s: Concurrent,
    seen: &mut HashSet<String>,
    todo: &mut VecDeque<Concurrent>,
) {
    unique(&s.s);
    for c in &mut s.s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    assert!(s.s.cpus[1].wait_sipi == s.bus.local[1].waiting);
    for cpu in 0..2 {
        assert!(s.claim[cpu].is_none() || s.flight[cpu]);
    }
    let key = format!(
        "{:?}/{:?}/{:?}/{:?}/{:?}",
        s.s.vm, s.s.cpus, s.bus, s.flight, s.claim
    );
    if seen.insert(key) {
        assert!(seen.len() < 500000);
        todo.push_back(s);
    }
}
fn concurrent_delivery() {
    let mut initial = Concurrent {
        s: System::new(2),
        bus: Bus::new(),
        flight: [false; 2],
        claim: [None; 2],
    };
    initial.bus.populated = 3;
    for local in &mut initial.bus.local[..2] {
        local.enabled = true;
    }
    initial.s.cpus[0].staged_inject = Some(14);
    initial.s.cpus[0].staged_inject_code = Some(5);
    initial.s.cpus[0]
        .staged_inject_tail
        .push((48, None))
        .unwrap();
    initial.s.cpus[1].staged_inject = Some(49);
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    concurrent_visit(initial, &mut seen, &mut todo);
    let (mut edges, mut init_busy, mut init_occupants, mut failures) = (0u64, 0u64, 0u64, 0u64);
    while let Some(s) = todo.pop_front() {
        for sender in 0..2 {
            let target = sender ^ 1;
            for shorthand in [0u64, 3] {
                let mut n = concurrent_copy(&s);
                let sibling = n.bus.local[sender];
                let software = (n.s.vm.clone(), n.s.cpus.clone());
                let value = ((target as u64) << 56) | (shorthand << 18) | (48 + sender as u64);
                assert_eq!(
                    n.bus.send(sender, value, false, 3),
                    guest_apic::Disposition::Delivered(1 << target)
                );
                assert_eq!(n.bus.local[sender], sibling);
                assert_eq!((n.s.vm.clone(), n.s.cpus.clone()), software);
                edges += 1;
                concurrent_visit(n, &mut seen, &mut todo);
            }
        }
        for cpu in 0..2 {
            if s.s.cpus[cpu].wait_sipi {
                continue;
            }
            if !s.flight[cpu] {
                for flags in [2, 0x202] {
                    let mut n = concurrent_copy(&s);
                    n.s.step(cpu, 0, flags);
                    n.claim[cpu] = n.bus.local[cpu].take(flags, 0);
                    n.flight[cpu] = true;
                    n.s.cpus[cpu].active = true;
                    edges += 1;
                    concurrent_visit(n, &mut seen, &mut todo);
                }
            } else {
                for failed in [false, true] {
                    let mut n = concurrent_copy(&s);
                    if let Some(event) = n.claim[cpu].take() {
                        if failed {
                            n.bus.local[cpu].failed(event);
                            failures += 1;
                        } else {
                            n.bus.local[cpu].accepted(event);
                        }
                    }
                    n.flight[cpu] = false;
                    n.s.cpus[cpu].active = false;
                    edges += 1;
                    concurrent_visit(n, &mut seen, &mut todo);
                }
                let mut n = concurrent_copy(&s);
                n.bus.local[cpu].eoi();
                edges += 1;
                concurrent_visit(n, &mut seen, &mut todo);
            }
        }
        for phase in 0..2 {
            let mut n = concurrent_copy(&s);
            let sibling = (n.s.vm.clone(), n.s.cpus[0].clone(), n.bus.local[0]);
            let before = (n.s.cpus.clone(), n.bus.clone());
            let r = n.s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, phase);
            if r.is_ok() {
                if phase == 0 {
                    if s.s.cpus[0].staged_inject.is_some()
                        && !s.s.cpus[0].staged_inject_tail.is_empty()
                    {
                        init_occupants += 1;
                    }
                    assert!(!n.flight[1]);
                    n.bus.reset_target(1);
                    assert!(clear(&n.s.cpus[1]));
                } else {
                    n.bus.release_target(1);
                    n.bus.local[1].enabled = true;
                }
            } else {
                assert_eq!((n.s.cpus.clone(), n.bus.clone()), before);
                if n.flight[1] {
                    init_busy += 1;
                }
            }
            assert_eq!(
                (n.s.vm.clone(), n.s.cpus[0].clone(), n.bus.local[0]),
                sibling
            );
            LOG.lock().unwrap().clear();
            edges += 1;
            concurrent_visit(n, &mut seen, &mut todo);
        }
    }
    assert!(init_busy > 0 && init_occupants > 0 && failures > 0);
    println!("concurrent delivery closure: {} states; {edges} transitions; {init_busy} INIT in-flight refusals; {init_occupants} INIT edges with BSP head+tail; {failures} failed claim returns; 0 sibling contamination; target latch serializes claim through capture", seen.len());
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Switch {
    pc: [u8; 2],
    gate: Option<usize>,
    current: Option<usize>,
    evolved: [bool; 2],
    paging: [bool; 2],
    bank: Vec<(u64, u64)>,
    image: [Vec<(u64, u64)>; 2],
}
fn concurrent_vmcs() {
    let start = Switch {
        pc: [0; 2],
        gate: None,
        current: None,
        evolved: [false; 2],
        paging: [false; 2],
        bank: vec![],
        image: [
            projected::palette(0, false, false),
            projected::palette(1, false, false),
        ],
    };
    let mut seen = HashSet::from([start.clone()]);
    let mut todo = VecDeque::from([start]);
    let (mut edges, mut refusals) = (0u64, 0u64);
    while let Some(s) = todo.pop_front() {
        for cpu in 0..2 {
            let mut next = Vec::new();
            match s.pc[cpu] {
                0 => {
                    let mut n = s.clone();
                    n.pc[cpu] = 1;
                    next.push(n);
                }
                1 if s.gate.is_none() => {
                    let mut n = s.clone();
                    n.gate = Some(cpu);
                    n.pc[cpu] = 2;
                    next.push(n);
                }
                1 => {
                    refusals += 1;
                }
                2 => {
                    assert_eq!(s.gate, Some(cpu));
                    let mut n = s.clone();
                    n.current = Some(cpu);
                    n.bank = n.image[cpu].clone();
                    n.pc[cpu] = 3;
                    next.push(n);
                }
                3 => {
                    assert_eq!(s.current, Some(cpu));
                    assert_eq!(s.bank, s.image[cpu]);
                    for evolved in [false, true] {
                        for paging in [false, true] {
                            let mut n = s.clone();
                            n.evolved[cpu] = evolved;
                            n.paging[cpu] = paging;
                            n.bank = projected::palette(cpu, evolved, paging);
                            n.pc[cpu] = 4;
                            next.push(n);
                        }
                    }
                }
                4 => {
                    assert_eq!(s.gate, Some(cpu));
                    assert_eq!(s.current, Some(cpu));
                    let mut n = s.clone();
                    n.image[cpu] = n.bank.clone();
                    n.pc[cpu] = 5;
                    next.push(n);
                }
                5 => {
                    let mut n = s.clone();
                    n.gate = None;
                    n.pc[cpu] = 0;
                    next.push(n);
                }
                _ => unreachable!(),
            }
            for n in next {
                if (2..=5).contains(&n.pc[cpu]) {
                    assert_eq!(n.gate, Some(cpu));
                }
                assert_eq!(n.image[cpu ^ 1], s.image[cpu ^ 1]);
                edges += 1;
                if seen.insert(n.clone()) {
                    todo.push_back(n);
                }
            }
        }
    }
    assert!(refusals > 0);
    println!("concurrent VMCS closure: {} states; {edges} transitions; {refusals} displaced actor waits; arbitrary prepare/select/re-author/entry/evolve/capture/release interleavings; 9 live capture/restore fields; 0 sibling image writes",seen.len());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("destination") => bus_proof::destination_cases(),
        Some("wake") => bus_proof::lost_wakeup(),
        Some("delivery") => concurrent_delivery(),
        Some("vmcs") => concurrent_vmcs(),
        Some("defects") => svm_defects(),
        _ => panic!("missing concurrency product"),
    }
}
