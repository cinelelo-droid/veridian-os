use guest_apic::{Bus, Disposition, Event, Local};
use std::collections::{HashSet, VecDeque};

fn destination_cases() {
    let mut cases = 0;
    for sender in 0..2 {
        for x2 in [false, true] {
            for destination in [0u32, 1, 2, 255, u32::MAX] {
                for shorthand in 0..4 {
                    for vector in 0..=255u8 {
                        for mode in [0u64, 1, 4, 5, 6] {
                            let mut bus = Bus::new();
                            let high = if x2 {
                                u64::from(destination) << 32
                            } else {
                                u64::from(destination & 255) << 56
                            };
                            let value = high | (shorthand << 18) | (mode << 8) | u64::from(vector);
                            let result = bus.send(sender, value, x2, 3);
                            let destinations: u16 = match shorthand {
                                1 => 1 << sender,
                                2 => 3,
                                3 => 3 & !(1 << sender),
                                _ if destination == if x2 { u32::MAX } else { 255 }
                                    || (!x2 && destination == u32::MAX) =>
                                {
                                    3
                                }
                                _ if destination < 2 => 1 << destination,
                                _ => 0,
                            };
                            if let Disposition::Delivered(mask) = result {
                                let expected = if mode == 1 && destinations != 0 {
                                    1 << destinations.trailing_zeros()
                                } else {
                                    destinations
                                };
                                assert_eq!(mask, expected);
                                for target in 0..2 {
                                    let pending = &bus.local[target].pending;
                                    assert_eq!(pending.nmi, mode == 4 && mask & (1 << target) != 0);
                                    let bit = pending.irr[usize::from(vector) / 64]
                                        & (1 << (vector % 64));
                                    assert_eq!(bit != 0, mode != 4 && mask & (1 << target) != 0);
                                    if mask & (1 << target) == 0 {
                                        assert_eq!(bus.local[target], Local::new());
                                    }
                                }
                            } else {
                                assert!(bus.local.iter().all(|l| *l == Local::new()));
                            }
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    let mut bus = Bus::new();
    for sender in 0..2 {
        for destination in 0..=255u32 {
            bus.local[0].ldr = 1 << 24;
            bus.local[1].ldr = 2 << 24;
            for shorthand in 0..4u64 {
                let value = (u64::from(destination) << 56) | (1 << 11) | (shorthand << 18) | 48;
                let mask = bus.targets(sender, value, false, 3).unwrap();
                let expected = match shorthand {
                    1 => 1 << sender,
                    2 => 3,
                    3 => 3 & !(1 << sender),
                    _ => destination as u16 & 3,
                };
                assert_eq!(mask, expected);
                cases += 1;
            }
        }
    }
    println!("destination cases: {cases}; both senders; all vectors; xAPIC/x2APIC physical; four shorthands; flat logical; 0 recipient mismatches");
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Wake {
    ap: Local,
    phase: u8,
    flags: bool,
    claim: Option<Event>,
    delivered: bool,
}

fn lost_wakeup() {
    let seed = Wake {
        ap: Local::new(),
        phase: 0,
        flags: false,
        claim: None,
        delivered: false,
    };
    let mut seen = HashSet::from([seed.clone()]);
    let mut todo = VecDeque::from([seed]);
    let (mut edges, mut masked, mut post_hlt) = (0, 0, 0);
    while let Some(s) = todo.pop_front() {
        let mut next = Vec::new();
        // One asynchronous ICR may occur at EVERY boundary, including after
        // the HLT exit and after a parked poll. It never mutates the BSP.
        let mut bus = Bus::new();
        bus.local[1] = s.ap;
        let bsp = bus.local[0];
        assert_eq!(
            bus.send(0, (1 << 56) | 48, false, 3),
            Disposition::Delivered(2)
        );
        assert_eq!(bus.local[0], bsp);
        let mut n = s.clone();
        n.ap = bus.local[1];
        next.push(n);
        match s.phase {
            0 => {
                for flags in [false, true] {
                    let mut n = s.clone();
                    n.flags = flags;
                    n.ap.enabled = true;
                    n.phase = 1;
                    next.push(n);
                }
            }
            // Guest is committed to its HLT instruction. Under STI;HLT,
            // the STI shadow ends when HLT executes, not by a host shortcut.
            1 => {
                let mut n = s.clone();
                n.phase = 2;
                next.push(n);
            }
            2 => {
                let mut n = s.clone();
                n.phase = 3;
                next.push(n);
            }
            3 => {
                let mut n = s.clone();
                n.claim = n.ap.take(if n.flags { 0x200 } else { 0 }, 0);
                if n.claim.is_some() {
                    n.phase = 4;
                    post_hlt += 1;
                } else {
                    assert!(n.ap.peek(if n.flags { 0x200 } else { 0 }, 0).is_none());
                    if n.ap.pending.irr[0] != 0 {
                        assert!(!n.flags);
                        masked += 1;
                    }
                }
                next.push(n);
            }
            4 => {
                let event = s.claim.unwrap();
                let mut fail = s.clone();
                fail.ap.failed(event);
                fail.claim = None;
                fail.phase = 3;
                next.push(fail);
                let mut n = s.clone();
                n.ap.accepted(event);
                n.claim = None;
                n.delivered = true;
                n.phase = 5;
                next.push(n);
            }
            5 => {
                let mut n = s.clone();
                n.ap.eoi();
                n.phase = 0;
                n.delivered = false;
                next.push(n);
            }
            _ => unreachable!(),
        }
        for n in next {
            if s.phase == 4 && n.phase == 3 {
                assert_ne!(n.ap.pending.irr[0], 0);
            }
            edges += 1;
            if seen.insert(n.clone()) {
                assert!(seen.len() < 10000);
                todo.push_back(n);
            }
        }
    }
    assert!(post_hlt > 0 && masked > 0);
    println!("HLT race closure: {} states; {edges} transitions; {post_hlt} post-HLT claim edges; {masked} IF=0 masked edges; instruction/exit/park/claim/entry-failure boundaries; 0 lost-wakeup edges; fairness and eventual IF enable outside safety proof",seen.len());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("destination") => destination_cases(),
        Some("wake") => lost_wakeup(),
        _ => {
            destination_cases();
            lost_wakeup();
        }
    }
}
