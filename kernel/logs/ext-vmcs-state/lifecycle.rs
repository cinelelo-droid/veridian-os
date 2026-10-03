// Same Life/System abstraction and NMI/IRET hardware steps as the SMP audit;
// add CR0.PG and replay live capture/restore instead of a clear-state predicate.
struct State {
    life: Life,
    paging: [bool; 2],
}

fn state_copy(s: &State) -> State {
    State {
        life: life_copy(&s.life),
        paging: s.paging,
    }
}

fn state_visit(mut n: State, seen: &mut HashSet<String>, todo: &mut VecDeque<State>) {
    for c in &mut n.life.s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    let l = &n.life;
    let key = format!(
        "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
        l.s.vm, l.s.cpus, l.current, l.ever, l.block, l.active, n.paging
    );
    if seen.insert(key) {
        todo.push_back(n);
    }
}

fn state_graph() {
    let seed = State {
        life: Life {
            s: System::new(2),
            current: None,
            ever: [false; 2],
            block: [0; 2],
            active: [false; 2],
            path: Vec::new(),
        },
        paging: [false; 2],
    };
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    state_visit(seed, &mut seen, &mut todo);
    let mut edges = 0;
    let mut nested = 0;
    let mut stale = 0;
    while let Some(s) = todo.pop_front() {
        let mut n = state_copy(&s);
        if n.life.s.door(2).is_ok() {
            edges += 1;
            state_visit(n, &mut seen, &mut todo);
        }
        for cpu in 0..2 {
            for write in [None, Some(false), Some(true)] {
                let mut n = state_copy(&s);
                lifecycle::set(s.life.current, true);
                let cleared = lifecycle::ensure_current_vmcs(&lifecycle::Vmcs(cpu as u64)).unwrap();
                if cleared || !s.life.ever[cpu] {
                    let restored = projected::roundtrip(s.life.block[cpu], s.paging[cpu], None);
                    stale += usize::from(restored.1 != s.paging[cpu]);
                    n.life.block[cpu] = restored.0;
                    n.paging[cpu] = restored.1;
                    n.life.current = Some(cpu);
                }
                let o = n.life.s.step(cpu, n.life.block[cpu], 0x200);
                if o.vector() == Some(2) && o.armed() {
                    nested += usize::from(n.life.active[cpu]);
                    n.life.active[cpu] = true;
                    n.life.block[cpu] |= 8;
                }
                let expected = (n.life.block[cpu], write.unwrap_or(s.paging[cpu]));
                let restored = projected::roundtrip(n.life.block[cpu], s.paging[cpu], write);
                stale += usize::from(restored != expected);
                n.life.block[cpu] = restored.0;
                n.paging[cpu] = restored.1;
                n.life.current = Some(cpu);
                n.life.ever[cpu] = true;
                lifecycle::mark_vmcs_launched();
                edges += 1;
                state_visit(n, &mut seen, &mut todo);
            }
            if s.life.active[cpu] {
                let mut n = state_copy(&s);
                n.life.active[cpu] = false;
                n.life.block[cpu] &= !8;
                edges += 1;
                state_visit(n, &mut seen, &mut todo);
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("VMCS state closure: {} states; {edges} transitions; {nested} nested-NMI violations; {stale} stale-CR restores; live capture/re-author/CR0 fold; 2 CPUs; PG=0,1; NMI/IRET; age quotient", seen.len());
    assert_eq!((nested, stale), (0, 0));
}

fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "registers" => projected::registers(),
        "state" => state_graph(),
        _ => prior_main(),
    }
}
