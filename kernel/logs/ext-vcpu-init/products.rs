fn populated() -> System {
    let mut s = System::new(3);
    s.vm.boot_generation = 17;
    s.vm.irq_injection.pending_vector = Some(48);
    for (i, c) in s.cpus.iter_mut().enumerate() {
        c.staged_inject = Some(49 + i as u8);
        c.staged_inject_code = Some(5);
        for v in [14, 50, 51, 52] {
            c.staged_inject_tail.push((v, Some(7))).unwrap();
        }
        c.staged_inject_age = 31;
        c.reported_exception = Some((14, Some(5)));
        c.reported_pf_qual = Some(0xdead);
        c.last_exit_hlt = true;
        c.opaque = [i as u8; 32];
    }
    s
}

fn guards() {
    let mut cases = 0;
    for mask in 0..512 {
        for waiting in [false, true] {
            for target in [0, 1, 2, 3, 16, u64::MAX] {
                for phase in [0, 1, 2, u64::MAX] {
                    let mut s = populated();
                    for c in &mut s.cpus[1..] {
                        c.wait_sipi = waiting;
                        c.init_pending = waiting;
                    }
                    *ACCESS.lock().unwrap() = Access {
                        root: mask & 1 == 0,
                        present: mask & 2 == 0,
                        kind: mask & 4 == 0,
                        write: mask & 8 == 0,
                        cdt: mask & 16 == 0,
                    };
                    s.cpus[1].active = mask & 32 != 0;
                    s.cpus[1].latch.0.borrow_mut().dying = mask & 64 != 0;
                    s.cpus[1].latch.0.borrow_mut().run_state = if mask & 128 == 0 {
                        VcpuRunState::Parked
                    } else {
                        VcpuRunState::Entered
                    };
                    s.cpus[1].kick_pending.0 = mask & 256 != 0;
                    let before = (s.vm.clone(), s.cpus.clone());
                    let success = mask & 31 == 0
                        && (phase == 0 || (phase == 1 && waiting))
                        && ((target == 1 && mask & 480 == 0) || target == 2);
                    let r = s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, target, phase);
                    assert_eq!(
                        r.is_ok(),
                        success,
                        "mask={mask} target={target} phase={phase}"
                    );
                    assert_eq!(s.vm, before.0);
                    if success {
                        for i in 0..3 {
                            if i == target as usize {
                                if phase == 0 {
                                    assert!(clear(&s.cpus[i]));
                                    assert!(s.cpus[i].wait_sipi);
                                    assert!(s.cpus[i].init_pending);
                                } else {
                                    let mut expected = before.1[i].clone();
                                    expected.wait_sipi = false;
                                    assert_eq!(s.cpus[i], expected);
                                }
                                assert_eq!(s.cpus[i].opaque, before.1[i].opaque);
                            } else {
                                assert_eq!(s.cpus[i], before.1[i]);
                            }
                        }
                    } else {
                        assert_eq!(s.cpus, before.1);
                    }
                    LOG.lock().unwrap().clear();
                    cases += 1;
                }
            }
        }
    }
    *ACCESS.lock().unwrap() = Access {
        root: true,
        present: true,
        kind: true,
        write: true,
        cdt: true,
    };
    let mut s = populated();
    s.cpus[0].active = true;
    assert!(s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, 0).is_ok());
    assert!(entry_gate(&mut s.cpus[1]).is_err());
    assert!(s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, 1).is_ok());
    assert!(!s.cpus[1].wait_sipi && s.cpus[1].init_pending);
    assert!(entry_gate(&mut s.cpus[1]).is_ok());
    assert!(s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, 1).is_err());
    println!("INIT guards: {cases} cases; root/cap/CDT/write/selector/phase/active/dying/entered/kick; 3 vCPUs; all refusals unchanged; active BSP allowed; WaitSipi blocks entry; SIPI-release one-shot");
}

fn init_fixed() {
    let mut cases = 0;
    for v in 0..=255u8 {
        for owner in 0..2 {
            let mut s = System::new(2);
            s.cpus[owner].reported_exception = if v < 32 { Some((v, Some(5))) } else { None };
            s.door(v).unwrap();
            let bsp = s.cpus[0].clone();
            let shadow = s.vm.clone();
            let mut ap = startup(startup::Phase::Active, 0x99);
            assert_eq!(
                ap.accept((1u64 << 56) | 0xc500, false, true),
                startup::Action::SelectiveResetDecision
            );
            s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, 0).unwrap();
            ap.init_committed();
            assert_eq!(s.cpus[0], bsp, "target INIT modified BSP");
            assert!(clear(&s.cpus[1]),"fixed contract requires target-only delivery reset before WaitSipi; current ABI has only VM-wide reset");
            assert_eq!(ap.phase, startup::Phase::WaitSipi);
            assert_eq!(s.vm, shadow);
            assert_eq!(
                ap.accept((1u64 << 56) | 0x699, false, true),
                startup::Action::None
            );
            assert_eq!(
                ap.accept((1u64 << 56) | 0x69a, false, false),
                startup::Action::Start(0x9a)
            );
            assert_eq!(ap.vector, 0x9a);
            s.vm_vcpu_init(ObjectHandle { id: 0 }, 0, 1, 1).unwrap();
            let e = s.step(1, 0, 0x200);
            if v < 32 {
                assert!(!e.armed());
                assert_eq!(s.vm, shadow, "ownerless target exception shadow consumed");
            }
            assert_eq!(s.cpus[0], bsp);
            LOG.lock().unwrap().clear();
            cases += 1;
        }
    }
    println!("warm INIT fixed witness: {cases} cases; all vectors, both reporters; assertion verbatim; live clear/guard/park/release; shared shadow retained; no old exception qualification; blocked SIPI drops");
}

mod init_projection {
    use super::*;
    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    struct Control {
        owner: [u8; 2],
        flight: [bool; 2],
        payload: [u8; 2],
        wait: bool,
        phase: u8,
    }
    pub fn locks() {
        let seed = Control {
            owner: [0; 2],
            flight: [false; 2],
            payload: [255; 2],
            wait: false,
            phase: 0,
        };
        let mut seen = HashSet::from([seed]);
        let mut todo = VecDeque::from([seed]);
        let (mut edges, mut refusals, mut partial) = (0u64, 0u64, 0u64);
        while let Some(s) = todo.pop_front() {
            let mut next = Vec::new();
            for cpu in 0..2 {
                if s.phase == 0 && s.owner[cpu] == 0 && !s.flight[cpu] && !(cpu == 1 && s.wait) {
                    let mut n = s;
                    n.flight[cpu] = true;
                    n.owner[cpu] = 2;
                    next.push(n);
                }
                if s.owner[cpu] == 2 {
                    let mut n = s;
                    n.payload[cpu] = 255;
                    n.owner[cpu] = 0;
                    // A runner can finish under the held CAP_SPACE; its marker
                    // can be cleared only after CAP_SPACE becomes available.
                    next.push(n);
                }
                if s.phase == 0 && s.owner[cpu] == 0 && s.flight[cpu] {
                    let mut n = s;
                    n.flight[cpu] = false;
                    next.push(n);
                }
            }
            if s.phase == 0 {
                if s.flight[1] {
                    refusals += 1;
                    next.push(s);
                } else {
                    let mut n = s;
                    n.phase = 1;
                    next.push(n);
                }
                if s.wait {
                    let mut n = s;
                    n.wait = false;
                    next.push(n);
                }
            } else if s.phase == 1 && s.owner[1] == 0 {
                let mut n = s;
                n.owner[1] = 1;
                n.phase = 2;
                next.push(n);
            } else if (2..=9).contains(&s.phase) {
                assert_eq!(s.owner[1], 1);
                assert!(!s.flight[1]);
                let mut n = s;
                n.payload[1] &= !(1 << (s.phase - 2));
                n.phase += 1;
                assert_eq!(n.payload[0], s.payload[0]);
                next.push(n);
                if s.phase > 2 {
                    partial += 1;
                }
            } else if s.phase == 10 {
                let mut n = s;
                assert_eq!(s.payload[1], 0);
                n.wait = true;
                n.owner[1] = 0;
                n.phase = 0;
                next.push(n);
            }
            for n in next {
                if s.phase != 0 && s.owner[1] == 1 {
                    assert!(!n.flight[1]);
                }
                edges += 1;
                if seen.insert(n) {
                    todo.push_back(n);
                }
            }
        }
        println!("target lock closure: {} states; {edges} transitions; {refusals} active refusals; {partial} partial states protected; BSP may finish mid-INIT; no target entry/door observer during commit; no sibling commit writes",seen.len());
    }
}

fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "delivery_init" => delivery_init(),
        "locks_init" => {
            locks_init();
            init_projection::locks();
        }
        "lifecycle_init" => lifecycle_init(),
        "extended_init" => extended_init(),
        "guards" => guards(),
        "init_fixed" => {
            fixed_original_init_clear();
            init_fixed();
        }
        _ => prior_image_main(),
    }
}
