//! Finite production-executed capability products. Trace keys never merge
//! prefixes with potentially different hidden CSpace/CDT state.
use super::{carrier, dispatch};
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cdt::{CDT, CapDerivationTree};
use crate::cap::space::{CAP_SPACE, CapabilitySpace};
use crate::sched::scheduler::{self, TestTcb, ThreadEntry};
use crate::syscall_abi::{SYS_CNODE_COPY, SYS_CNODE_MINT, SYS_CNODE_REVOKE};
use std::sync::OnceLock;

#[path = "virtq_graph_products.rs"]
mod bfs;
pub use bfs::Counts;

fn cap_key(cap: Option<&Capability>) -> String {
    match cap {
        None => "empty".into(),
        Some(c) => format!(
            "{}/{}/{}/{}/{}/{}/{}",
            c.cap_type as u8,
            c.rights.bits(),
            c.badge,
            c.object_ref,
            c.object_gen,
            c.cdt_node,
            c.cdt_gen
        ),
    }
}

#[derive(Clone)]
struct Algebra {
    root: u32,
    cap: Option<Capability>,
    phase: u8,
}

fn algebra() -> Counts {
    bfs::graph(
        "cap rights derive-grant-derive",
        Algebra {
            root: 0,
            cap: None,
            phase: 0,
        },
        |s| format!("{}:{}:{}", s.phase, s.root, cap_key(s.cap.as_ref())),
        |s| {
            if s.phase == 0 {
                return (0..32)
                    .map(|r| {
                        (
                            format!("minted CNode root rights={r}"),
                            Algebra {
                                root: r,
                                cap: Some(Capability::for_object(
                                    CapType::CNode,
                                    CapRights::from_bits(r),
                                    crate::cap::capability::ObjectHandle {
                                        id: 1,
                                        generation: 1,
                                    },
                                )),
                                phase: 1,
                            },
                            None,
                            Counts::default(),
                        )
                    })
                    .collect();
            }
            if s.phase == 4 || s.cap.is_none() {
                return Vec::new();
            }
            let parent = s.cap.as_ref().unwrap();
            let requests: Vec<_> = if s.phase == 2 {
                vec![parent.rights.bits()]
            } else {
                (0..32).collect()
            };
            requests
                .into_iter()
                .map(|mask| {
                    let cap = parent.mint(CapRights::from_bits(mask), 0);
                    let repeated = parent.mint(CapRights::from_bits(mask), 0);
                    let mut why = None;
                    if cap_key(cap.as_ref()) != cap_key(repeated.as_ref()) {
                        why = Some("I6 nondeterministic production mint".into());
                    }
                    if let Some(c) = &cap {
                        if c.rights.bits() & !parent.rights.bits() != 0 {
                            why = Some("I1 derived rights exceed parent".into());
                        }
                        if c.rights.bits() & !s.root != 0 {
                            why = Some("I3 derive-grant-derive laundered a right".into());
                        }
                    }
                    (
                        format!("phase{} production mint request={mask}", s.phase),
                        Algebra {
                            root: s.root,
                            cap,
                            phase: s.phase + 1,
                        },
                        why,
                        Counts::default(),
                    )
                })
                .collect()
        },
        |s| s.phase == 4 || (s.phase > 0 && s.cap.is_none()),
    )
}

#[derive(Clone, Debug)]
enum Step {
    DeriveA(u32),
    Grant,
    DeriveB(u32),
    Revoke,
    Probe {
        domain: usize,
        nr: u64,
        source: u64,
        dest: u64,
        mask: u64,
    },
}
#[derive(Clone, Debug)]
struct Composition {
    seed: u32,
    phase: u8,
    revoked: bool,
    granted: bool,
    finished: bool,
    trace: Vec<Step>,
}

fn fresh(seed: u32, radix: u8) {
    // Dispose old CNodes before resetting the CDT. This is fixture reset,
    // never a modeled operation or a guest-reachable authority mint.
    *CAP_SPACE.lock() = CapabilitySpace::new();
    *CDT.lock() = CapDerivationTree::new();
    CDT.lock().init(64);
    crate::platform::ownership::reset_ownership();
    CapabilitySpace::test_clear_pending_reclaim();
    CapabilitySpace::test_set_orphan_work_pending(false);
    for t in &scheduler::THREADS {
        *t.lock() = None;
    }
    let roots = {
        let mut space = CAP_SPACE.lock();
        let a = space.test_create_cnode(radix).unwrap();
        let b = space.test_create_cnode(radix).unwrap();
        for root in [a, b] {
            space
                .test_insert_cap(
                    root,
                    0,
                    Capability::new(CapType::CNode, CapRights::ALL, root),
                )
                .unwrap();
        }
        // Explicit initial management authority to deposit into B. This
        // edge gives A access to B, never B access to A's minted root.
        let b_cap = space.test_slot_cap(b, 0).unwrap();
        space.test_insert_cap(a, 1, b_cap).unwrap();
        space
            .mint_cap_to_cnode_slot(a, 0, 0, 2, CapRights::from_bits(seed), 0)
            .unwrap();
        [
            space.test_slot_cap(a, 0).unwrap(),
            space.test_slot_cap(b, 0).unwrap(),
        ]
    };
    for (domain, root) in roots.into_iter().enumerate() {
        let mut tcb = TestTcb::new();
        tcb.cspace_root = Some(root);
        *scheduler::THREADS[domain].lock() = Some(ThreadEntry { tcb });
    }
    *scheduler::CURRENT_THREAD_IDX.lock() = Some(0);
}

fn root_id(domain: usize) -> u64 {
    scheduler::THREADS[domain]
        .lock()
        .as_ref()
        .unwrap()
        .tcb
        .cspace_root
        .as_ref()
        .unwrap()
        .object_ref
}
fn snapshot() -> String {
    let mut out = String::new();
    let space = CAP_SPACE.lock();
    for d in 0..2 {
        for slot in 0..8 {
            out += &format!(
                "{d}:{slot}={};",
                cap_key(space.test_slot_cap(root_id(d), slot).as_ref())
            );
        }
    }
    let cdt = CDT.lock();
    out += &format!("cdt={}/{}", cdt.count(), cdt.available());
    out
}
fn call(domain: usize, nr: u64, a: [u64; 5]) -> u64 {
    *scheduler::CURRENT_THREAD_IDX.lock() = Some(domain);
    let mut f = dispatch::Frame {
        rax: nr,
        rdi: a[0],
        rsi: a[1],
        rdx: a[2],
        r10: a[3],
        r8: a[4],
    };
    if nr == SYS_CNODE_REVOKE {
        dispatch::revoke(&mut f)
    } else {
        dispatch::dispatch(&mut f)
    }
}
fn parameters(step: &Step) -> (usize, u64, [u64; 5]) {
    match *step {
        Step::DeriveA(mask) => (0, SYS_CNODE_MINT, [2, 0, 3, mask as u64, 0]),
        Step::Grant => (0, SYS_CNODE_COPY, [3, 1, 2, 0, 0]),
        Step::DeriveB(mask) => (1, SYS_CNODE_MINT, [2, 0, 3, mask as u64, 0]),
        Step::Revoke => (0, SYS_CNODE_REVOKE, [2, 0, 0, 0, 0]),
        Step::Probe {
            domain,
            nr,
            source,
            dest,
            mask,
        } => (domain, nr, [source, dest, 4, mask, 0]),
    }
}
fn replay(s: &Composition) {
    fresh(s.seed, 3);
    for action in &s.trace {
        let (d, nr, a) = parameters(action);
        let _ = call(d, nr, a);
    }
}

fn checked_edge(s: &Composition, step: Step) -> (String, Composition, Option<String>, Counts) {
    replay(s);
    let before = snapshot();
    let (d, nr, a) = parameters(&step);
    let (source, destination) = {
        let space = CAP_SPACE.lock();
        (
            space.lookup_slot_cap(root_id(d), a[0]),
            space.lookup_slot_cap(root_id(d), a[1]),
        )
    };
    let rights_denied = nr != SYS_CNODE_REVOKE
        && (source
            .as_ref()
            .is_some_and(|c| !c.has_right(CapRights::GRANT))
            || destination
                .as_ref()
                .is_some_and(|c| !c.has_right(CapRights::WRITE)));
    let result = call(d, nr, a);
    let after = snapshot();
    let mut why = None;
    if s.revoked && nr != SYS_CNODE_REVOKE && result != u64::MAX {
        why = Some("I2 door accepted after ancestor revoke".into());
    }
    if rights_denied && (result != u64::MAX || before != after) {
        why = Some(format!(
            "I4 rights refusal mutated state: {before} -> {after}, rc={result}"
        ));
    }
    let mut next = s.clone();
    next.trace.push(step.clone());
    match step {
        Step::Revoke => {
            if result != 0 {
                why = Some(format!("root revoke failed rc={result}"));
            }
            next.revoked = true;
        }
        Step::Probe { .. } => next.finished = true,
        Step::Grant => {
            next.granted = result == 0;
            next.phase += 1;
        }
        _ => next.phase += 1,
    }
    {
        let space = CAP_SPACE.lock();
        if nr != SYS_CNODE_REVOKE && result == 0 {
            match (source.as_ref(), destination.as_ref()) {
                (Some(parent), Some(dest)) => {
                    match space.test_slot_cap(dest.object_ref, a[2] as usize) {
                        Some(child)
                            if child.rights.bits() & !parent.rights.bits() == 0
                                && child.cap_type == parent.cap_type
                                && child.object_ref == parent.object_ref
                                && child.object_gen == parent.object_gen => {}
                        _ => why = Some("I1 door failed parent rights/object conservation".into()),
                    }
                }
                _ => why = Some("door accepted an absent source/destination".into()),
            }
        }
        for dom in 0..2 {
            for slot in 2..8 {
                if let Some(c) = space.test_slot_cap(root_id(dom), slot) {
                    if c.object_ref == root_id(0) && c.rights.bits() & !s.seed != 0 {
                        why = Some("I1/I3 door derived right exceeds minted root".into());
                    }
                    if next.revoked && c.object_ref == root_id(0) {
                        why = Some("I2 pre-revoke descendant remains in a CSpace".into());
                    }
                    if dom == 1 && c.object_ref == root_id(0) && !next.granted {
                        why = Some("I5 B can reach A without explicit grant".into());
                    }
                    if next.revoked && space.lookup_slot_cap(root_id(dom), slot as u64).is_some() {
                        why = Some("I2 revoked descendant still resolves".into());
                    }
                }
            }
        }
    }
    // Exact-prefix replay recreates the same production state. Compare the
    // verdict and all scoped observable fields, including generation stamps.
    replay(s);
    let repeated = call(d, nr, a);
    if result != repeated || after != snapshot() {
        why = Some("I6 identical state/call produced a different verdict/state".into());
    }
    let tally = Counts {
        rejects: u64::from(result == u64::MAX),
        resets: u64::from(matches!(step, Step::Revoke)),
        ..Counts::default()
    };
    (format!("{step:?} -> rc={result:#x}"), next, why, tally)
}

fn composition() -> Counts {
    let mut total = Counts::default();
    for seed in 0..32 {
        let name = format!("CNode composition root={seed}");
        let counts = bfs::graph(
            &name,
            Composition {
                seed,
                phase: 0,
                revoked: false,
                granted: false,
                finished: false,
                trace: Vec::new(),
            },
            |s| format!("{s:?}"),
            |s| {
                if s.finished || (s.phase == 3 && s.revoked) {
                    return Vec::new();
                }
                let mut steps = Vec::new();
                match s.phase {
                    0 => {
                        for m in [0, 1, 9, 31] {
                            steps.push(Step::DeriveA(m));
                        }
                    }
                    1 => steps.push(Step::Grant),
                    2 => {
                        for m in [0, 1, 9, 31] {
                            steps.push(Step::DeriveB(m));
                        }
                    }
                    _ => {}
                }
                if !s.revoked {
                    steps.push(Step::Revoke);
                }
                for (domain, source, dest, nr, mask) in [
                    (0, 2, 0, SYS_CNODE_COPY, 0),
                    (0, 3, 0, SYS_CNODE_COPY, 0),
                    (0, 2, 3, SYS_CNODE_COPY, 0),
                    (1, 2, 0, SYS_CNODE_COPY, 0),
                    (1, 3, 0, SYS_CNODE_COPY, 0),
                    (0, 2, 0, SYS_CNODE_MINT, 31),
                    (1, 2, 0, SYS_CNODE_MINT, 31),
                    (0, 2, 0, SYS_CNODE_MINT, 1u64 << 32),
                    (0, 2, 0, SYS_CNODE_MINT, u32::MAX as u64),
                ] {
                    steps.push(Step::Probe {
                        domain,
                        nr,
                        source,
                        dest,
                        mask,
                    });
                }
                steps.into_iter().map(|a| checked_edge(s, a)).collect()
            },
            |s| s.finished || (s.phase == 3 && s.revoked),
        );
        counts.print(&name);
        total.add(&counts);
    }
    total.print("CNode composition aggregate");
    total
}

fn carrier_chain() -> usize {
    fresh(31, 12);
    {
        let mut space = CAP_SPACE.lock();
        let root = root_id(0);
        let payload = space.test_create_cnode(12).unwrap();
        space
            .test_insert_cap(
                root,
                carrier::SOURCE as usize,
                Capability::new(CapType::CNode, CapRights::RW | CapRights::GRANT, payload),
            )
            .unwrap();
        // Match the loader's least-privilege self-cap. The scheduler retains
        // its independently validated CSpace root; userland slot 0 is WRITE.
        let mut self_cap = space.test_remove_cap(root, 0).unwrap();
        self_cap.rights = CapRights::WRITE;
        space.test_insert_cap(root, 0, self_cap).unwrap();
    }
    struct HostDoor {
        receipts: Vec<u64>,
        marks: Vec<&'static str>,
    }
    impl carrier::Door for HostDoor {
        fn call(&mut self, nr: u64, a: [u64; 5]) -> u64 {
            let rc = call(0, nr, a);
            self.receipts.push(rc);
            rc
        }
        fn mark(&mut self, t: &'static str) {
            self.marks.push(t);
        }
    }
    let mut d = HostDoor {
        receipts: Vec::new(),
        marks: Vec::new(),
    };
    assert!(carrier::exercise(&mut d));
    assert_eq!(
        d.receipts,
        vec![0, 0, u64::MAX, u64::MAX, 0, 0, u64::MAX, u64::MAX, u64::MAX]
    );
    assert_eq!(d.marks.len(), 1);
    let space = CAP_SPACE.lock();
    for slot in [carrier::PARENT, carrier::CHILD, carrier::PROBE] {
        assert!(space.test_slot_cap(root_id(0), slot as usize).is_none());
    }
    assert!(space.lookup_slot_cap(root_id(0), 0).is_some());
    assert!(space.lookup_slot_cap(root_id(0), carrier::SOURCE).is_some());
    println!(
        "HOST production VMM exercise: 9 kernel calls checked; signed refusals=-1; marker captured after checks; guest-mark coverage: not-run"
    );
    9
}

#[derive(Clone)]
struct Epoch {
    phase: u8,
}
fn epoch_prefix(phase: u8) -> (Capability, Option<Capability>) {
    fresh(31, 3);
    let old = CAP_SPACE.lock().test_slot_cap(root_id(0), 2).unwrap();
    if phase > 0 {
        assert_eq!(call(0, SYS_CNODE_MINT, [2, 0, 3, 9, 0]), 0);
    }
    let child = CAP_SPACE.lock().test_slot_cap(root_id(0), 3);
    if phase > 1 {
        // An explicit management grant outside the soon-revoked subtree.
        assert_eq!(call(0, SYS_CNODE_COPY, [0, 1, 1, 0, 0]), 0);
        scheduler::THREADS[0]
            .lock()
            .as_mut()
            .unwrap()
            .tcb
            .cspace_root = Some(old.clone());
    }
    if phase > 2 {
        assert_eq!(call(0, SYS_CNODE_REVOKE, [2, 0, 0, 0, 0]), 0);
    }
    if phase > 3 {
        assert_eq!(call(1, SYS_CNODE_MINT, [1, 1, 2, 9, 0]), 0);
    }
    if phase > 4 {
        // B's granted CNode cap permits the real hierarchical CPtr walk.
        assert_eq!(call(1, SYS_CNODE_MINT, [1 | (2 << 3), 1, 3, 9, 0]), 0);
    }
    (old, child)
}
fn epoch() -> Counts {
    let counts = bfs::graph(
        "CNode retained-root generation epoch",
        Epoch { phase: 0 },
        |s| s.phase.to_string(),
        |s| {
            if s.phase == 6 {
                return Vec::new();
            }
            let mut why = None;
            let mut first_snapshot = None;
            for _ in 0..2 {
                let (old, child) = epoch_prefix(s.phase + 1);
                if s.phase >= 2
                    && (crate::cap::space::cap_still_live(&old)
                        || child
                            .as_ref()
                            .is_some_and(crate::cap::space::cap_still_live))
                {
                    why = Some("I2 old retained cap revived after revoke/reuse".into());
                }
                if s.phase == 3 || s.phase == 4 {
                    let space = CAP_SPACE.lock();
                    let new = space.test_slot_cap(root_id(0), 2).unwrap();
                    if new.cdt_node != old.cdt_node || new.cdt_gen <= old.cdt_gen {
                        why = Some("fixture did not reach a real CDT node reuse".into());
                    }
                    if s.phase == 4 {
                        let new_child = space.test_slot_cap(root_id(0), 3).unwrap();
                        let old_child = child.as_ref().unwrap();
                        if new_child.cdt_node != old_child.cdt_node
                            || new_child.cdt_gen <= old_child.cdt_gen
                        {
                            why = Some("fixture did not reuse the descendant node".into());
                        }
                    }
                }
                if s.phase == 5 {
                    let before = snapshot();
                    // A root validated before revoke cannot authorize a later
                    // wrapper call, even after its node id has been recycled.
                    let stale = crate::cap::space::copy_cap_to_cnode_slot(&old, 2, 0, 4);
                    if stale != Err("CSpace root is dead or recycled") || before != snapshot() {
                        why = Some("I2/I4 cached root passed point-of-use gate".into());
                    }
                    if call(0, SYS_CNODE_COPY, [2, 0, 4, 0, 0]) != u64::MAX || before != snapshot()
                    {
                        why = Some("I2/I4 stale TCB root reached fresh caps".into());
                    }
                    // Fresh authority from the surviving management grant works.
                    if call(1, SYS_CNODE_COPY, [1 | (3 << 3), 0, 4, 0, 0]) != 0 {
                        why = Some("fresh control cap refused after legal remint".into());
                    }
                }
                let after = snapshot();
                if first_snapshot
                    .as_ref()
                    .is_some_and(|before| before != &after)
                {
                    why = Some("I6 epoch replay changed scoped state".into());
                }
                first_snapshot = Some(after);
            }
            vec![(
                format!(
                    "epoch phase{} executed production revoke/remint/root check",
                    s.phase
                ),
                Epoch { phase: s.phase + 1 },
                why,
                Counts::default(),
            )]
        },
        |s| s.phase == 6,
    );
    counts.print("CNode retained-root generation epoch");
    counts
}

pub struct Products {
    pub algebra: Counts,
    pub composition: Counts,
    pub carrier_calls: usize,
    pub epoch: Counts,
}
pub fn products() -> &'static Products {
    static P: OnceLock<Products> = OnceLock::new();
    P.get_or_init(|| {
        let _guard = crate::HARNESS_TEST_LOCK.lock().unwrap();
        let algebra = algebra();
        algebra.print("cap rights derive-grant-derive");
        let composition = composition();
        let carrier_calls = carrier_chain();
        let epoch = epoch();
        *CAP_SPACE.lock() = CapabilitySpace::new();
        for t in &scheduler::THREADS {
            *t.lock() = None;
        }
        *scheduler::CURRENT_THREAD_IDX.lock() = None;
        Products {
            algebra,
            composition,
            carrier_calls,
            epoch,
        }
    })
}
