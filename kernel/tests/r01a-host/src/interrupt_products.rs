//! Bounded interrupt products. Keys retain the complete input prefix: no
//! hidden production state can be merged by a lossy observational key.
use crate::{
    bfs::{self, Counts},
    boot::{consumer::*, ioapic_guest::*, pit::Pit},
    guest_apic::{Bus, Event},
    projection,
    witnesses::rte,
};

#[derive(Clone, Debug)]
pub(crate) struct Trace {
    pub(crate) seed: usize,
    pub(crate) steps: Vec<u8>,
}

pub(crate) fn prefixes(
    name: &str,
    seeds: usize,
    actions: u8,
    depth: usize,
    execute: impl Fn(&Trace) -> (String, Option<String>, Counts),
) -> Counts {
    bfs::graph(
        name,
        Trace {
            seed: usize::MAX,
            steps: vec![],
        },
        |s| format!("{}:{:?}", s.seed, s.steps),
        |s| {
            if s.seed == usize::MAX {
                return (0..seeds)
                    .map(|seed| {
                        let next = Trace {
                            seed,
                            steps: vec![],
                        };
                        let (first, why, tally) = execute(&next);
                        let (second, _, _) = execute(&next);
                        let why = why.or_else(|| {
                            (first != second).then(|| "I5 unequal exact-prefix executions".into())
                        });
                        (
                            format!("production configuration seed={seed}"),
                            next,
                            why,
                            tally,
                        )
                    })
                    .collect();
            }
            if s.steps.len() == depth {
                return vec![];
            }
            (0..actions)
                .map(|action| {
                    let mut next = s.clone();
                    next.steps.push(action);
                    let (first, why, tally) = execute(&next);
                    let (second, _, _) = execute(&next);
                    let why = why.or_else(|| {
                        (first != second).then(|| "I5 unequal exact-prefix executions".into())
                    });
                    (
                        format!("action={action} prefix={:?}", next.steps),
                        next,
                        why,
                        tally,
                    )
                })
                .collect()
        },
        |s| s.seed != usize::MAX && s.steps.len() == depth,
    )
}

fn io_trace(s: &Trace, original_mask_invariant: bool) -> (String, Option<String>, Counts) {
    let mut io = IoApic::new();
    let level = s.seed != 0;
    let trigger = if level { 1 << 15 } else { 0 };
    let mut values = [0x40 | trigger, 0x51 | trigger];
    rte(&mut io, 2, values[0]);
    rte(&mut io, 4, values[1]);
    let mut pending = [None, None];
    let mut remote_irr = [false; 2];
    let mut masked_level = [false; 2];
    let mut flags = 0u64;
    let mut injected = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for (index, &action) in s.steps.iter().enumerate() {
        match action {
            0 | 1 => {
                let q = action as usize;
                let pin = [2, 4][q];
                io.assert_line(pin);
                if level && remote_irr[q] {
                    // The outstanding level token owns remote IRR.
                } else if values[q] & (1 << 16) != 0 {
                    if level {
                        masked_level[q] = true;
                    }
                } else if !level || !remote_irr[q] {
                    pending[q].get_or_insert(values[q] as u8);
                    remote_irr[q] |= level;
                }
            }
            2 | 3 => {
                if action == 2 {
                    values[0] |= 1 << 16;
                } else {
                    values[0] &= !(1 << 16);
                }
                rte(&mut io, 2, values[0]);
                if action == 3 && masked_level[0] {
                    masked_level[0] = false;
                    pending[0].get_or_insert(values[0] as u8);
                    remote_irr[0] |= level;
                }
            }
            4 => {
                values[0] = (values[0] & !0xff) | 0x62;
                rte(&mut io, 2, values[0]);
            }
            5 => flags ^= 0x200,
            6 | 7 => {
                let refused = action == 7;
                let offered = pending
                    .iter()
                    .enumerate()
                    .find_map(|(q, v)| v.map(|v| (q, v)));
                let got = projection::io_drain(&mut io, flags, refused);
                let expected = if flags & 0x200 != 0 && !refused {
                    offered.map(|(_, v)| v)
                } else {
                    None
                };
                if got != expected {
                    why = Some(format!(
                        "I1/I3/I6 IO commit: expected={expected:?} actual={got:?}"
                    ));
                }
                if let Some(v) = got {
                    if let Some((q, expected_v)) = offered {
                        if original_mask_invariant && values[q] & (1 << 16) != 0 {
                            why = Some("SPEC-I3: masking after acceptance does not recall a pending IRR request".into());
                        }
                        if v != expected_v {
                            why = Some("I6 vector has no accepted producer witness".into());
                        }
                        pending[q] = None;
                    } else {
                        why = Some("I6 injection without source edge".into());
                    }
                    injected.push(v);
                }
                if index + 1 == s.steps.len() {
                    tally.fires = u64::from(got.is_some());
                    tally.suppressed = u64::from(got.is_none());
                    tally.rejects = u64::from(refused);
                }
            }
            _ => unreachable!(),
        }
        let expected = pending
            .iter()
            .enumerate()
            .find_map(|(q, v)| v.map(|v| ([2, 4][q], v)));
        if io.peek_pending() != expected {
            why = Some(format!(
                "I1 accepted IO pending mismatch: {:?} != {expected:?}",
                io.peek_pending()
            ));
        }
        let irr = (u32::from(remote_irr[0]) << 2) | (u32::from(remote_irr[1]) << 4);
        let pend = (u32::from(masked_level[0]) << 2) | (u32::from(masked_level[1]) << 4);
        if io.irr_bits() != irr || io.pend_bits() != pend || io.delivered() != injected.len() as u64
        {
            why = Some("I1/I2 accepted, masked, or committed token conservation".into());
        }
    }
    (
        format!(
            "{:?}/{}/{}/{}/{:?}/{:?}",
            io.peek_pending(),
            io.irr_bits(),
            io.pend_bits(),
            io.delivered(),
            io.last_delivery(),
            injected
        ),
        why,
        tally,
    )
}

fn timer_trace(s: &Trace) -> (String, Option<String>, Counts) {
    // mode * 12 + initial-mask * 6 + divisor * 2 + reload.
    let mode = s.seed / 12;
    let masked = s.seed % 12 / 6 != 0;
    let divide = [0xb, 0, 0xa][s.seed % 6 / 2];
    let divisor = [1, 2, 128][s.seed % 6 / 2];
    let reload = [3u64, 2_500_003][s.seed % 2];
    let debit = LAPIC_TICKS_PER_EXIT / divisor;
    let mut lvt = 0x40 | ((mode as u64) << 17) | ((masked as u64) << 16);
    let mut lapic = Lapic::new();
    lapic.write(LAPIC_SVR, 0x1ff);
    lapic.write(LAPIC_LVTT, lvt);
    lapic.write(LAPIC_DCR, divide);
    lapic.write(LAPIC_TMICT, reload);
    if mode == 2 {
        projection::arm_at(&mut lapic, 2, 0);
    }
    let mut elapsed = 0u64;
    let mut now = 0u64;
    let mut deadline = if mode == 2 { 2 } else { 0 };
    let mut pending = None;
    let mut injected = vec![];
    let mut expected_tsc_fires = 0;
    let mut why = None;
    let mut tally = Counts::default();
    for (index, &action) in s.steps.iter().enumerate() {
        match action {
            0 => {
                now += 1;
                let old_periods = elapsed / reload;
                elapsed += debit;
                let expires = if mode == 2 {
                    deadline != 0 && now >= deadline
                } else if mode == 1 {
                    elapsed / reload > old_periods
                } else {
                    elapsed >= reload && elapsed - debit < reload
                };
                if mode == 2 && expires {
                    deadline = 0;
                }
                if expires && lvt & (1 << 16) == 0 && pending.is_none() {
                    pending = Some(lvt as u8);
                    expected_tsc_fires += u64::from(mode == 2);
                }
                lapic.tick_at(now);
            }
            1 | 2 => {
                if action == 1 {
                    lvt |= 1 << 16;
                } else {
                    lvt &= !(1 << 16);
                }
                lapic.write(LAPIC_LVTT, lvt);
            }
            3 => {
                lvt = (lvt & !0xff) | 0x51;
                lapic.write(LAPIC_LVTT, lvt);
            }
            4 | 5 => {
                let flags = if action == 4 { 0x200 } else { 0 };
                let got = projection::lapic_drain(&mut lapic, flags, false, false);
                let expected = pending.filter(|_| flags != 0 && lvt & (1 << 16) == 0);
                if got != expected {
                    why = Some(format!(
                        "I1/I3/I6 timer expected={expected:?} actual={got:?}"
                    ));
                }
                if let Some(v) = got {
                    injected.push(v);
                    pending = None;
                }
                if index + 1 == s.steps.len() {
                    tally.fires = u64::from(got.is_some());
                    tally.suppressed = u64::from(got.is_none());
                }
            }
            _ => unreachable!(),
        }
        let count = match mode {
            0 => reload.saturating_sub(elapsed),
            1 => reload - elapsed % reload,
            // SDM count register reads zero in TSC-deadline mode.
            _ => 0,
        };
        if u64::from(lapic.tmcct_value()) != count
            || lapic.tsc_deadline() != deadline
            || lapic.tsc_fires() != expected_tsc_fires
        {
            why = Some(format!(
                "timer clock/expiry mismatch at prefix {:?}",
                s.steps
            ));
        }
        let due = pending.filter(|_| lvt & (1 << 16) == 0);
        if lapic.peek_due() != due {
            why = Some("I1 timer overwrote or fabricated a fire-time vector".into());
        }
    }
    (
        format!(
            "{:?}/{:?}/{}/{}/{:?}",
            lapic.state(),
            lapic.peek_due(),
            lapic.tsc_deadline(),
            lapic.tsc_fires(),
            injected
        ),
        why,
        tally,
    )
}

fn pit_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let mode = [0u8, 2, 3, 6, 7][s.seed / 4];
    let reload = [2u64, 3, 4, 5][s.seed % 4];
    let mut pit = Pit::new();
    pit.write_mode(u64::from(0x30 | (mode << 1)));
    pit.write_data(0, reload);
    pit.write_data(0, 0);
    let periodic = mode != 0;
    let mut io = IoApic::new();
    rte(&mut io, 2, 0x40);
    let mut elapsed = 0u64;
    let mut why = None;
    let mut delivered = vec![];
    let mut tally = Counts::default();
    for (index, &action) in s.steps.iter().enumerate() {
        let before = if periodic {
            elapsed / reload
        } else {
            u64::from(elapsed >= reload)
        };
        elapsed += [0, 1, 2, 4, 7][action as usize];
        let after = if periodic {
            elapsed / reload
        } else {
            u64::from(elapsed >= reload)
        };
        let edges = pit.advance([0, 1, 2, 4, 7][action as usize]);
        if u64::from(edges) != after - before || pit.ch0_edges() != after {
            why = Some("PIT source edge conservation/periodicity".into());
        }
        let expected_out = match mode {
            0 => elapsed >= reload,
            2 | 6 => elapsed % reload != reload - 1,
            _ => elapsed % reload < reload.div_ceil(2),
        };
        if pit.out(0) != expected_out {
            why = Some("PIT OUT waveform mismatch".into());
        }
        for _ in 0..edges {
            io.assert_line(2);
        }
        let got = projection::io_drain(&mut io, 0x200, false);
        if got != (edges > 0).then_some(0x40) {
            why = Some("I1/I6 PIT -> IOAPIC -> door count mismatch".into());
        }
        if let Some(v) = got {
            delivered.push(v);
        }
        if index + 1 == s.steps.len() {
            tally.completions = u64::from(edges);
            tally.fires = u64::from(got.is_some());
        }
    }
    (
        format!(
            "{}/{:?}/{}/{:?}",
            pit.ch0_edges(),
            pit.out(0),
            io.delivered(),
            delivered
        ),
        why,
        tally,
    )
}

fn ipi_trace(s: &Trace) -> (String, Option<String>, Counts) {
    ipi_execution(s, false)
}

fn ipi_execution(s: &Trace, terminal: bool) -> (String, Option<String>, Counts) {
    let mut bus = Bus::new();
    bus.populated = 3;
    bus.local[0].enabled = true;
    bus.local[1].enabled = true;
    let mut produced = [[false; 256]; 2];
    let mut oracle_irr = [[0u64; 4]; 2];
    let mut oracle_isr = [[0u64; 4]; 2];
    let mut claims = [None; 2];
    let mut injected = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for (index, &action) in s.steps.iter().enumerate() {
        match action {
            0..=4 => {
                let (sender, shorthand, dest, vector, targets) = match action {
                    0 => (0, 0, 1, 0x41, 2),
                    1 => (1, 0, 0, 0x52, 1),
                    2 => (0, 1, 0, 0x41, 1),
                    3 => (1, 2, 0, 0x52, 3),
                    _ => (0, 3, 0, 0x41, 2),
                };
                let value = vector
                    | (shorthand << 18)
                    | ((dest as u64) << if s.seed == 0 { 56 } else { 32 });
                bus.send(sender, value, s.seed != 0, 3);
                for (cpu, p) in produced.iter_mut().enumerate() {
                    if targets & (1 << cpu) != 0 {
                        p[vector as usize] = true;
                        oracle_irr[cpu][vector as usize / 64] |= 1 << (vector % 64);
                    }
                }
                // Destination soundness is checked immediately after send,
                // including sends while either entry has an in-flight claim.
                for (cpu, p) in produced.iter().enumerate() {
                    for (v, witness) in p.iter().enumerate() {
                        if bus.local[cpu].pending.irr[v / 64] & (1 << (v % 64)) != 0 && !witness {
                            why = Some(
                                "I4 pending IPI in a CPU outside the producer destination set"
                                    .into(),
                            );
                        }
                    }
                }
            }
            5 | 6 | 7 => {
                let cpu = usize::from(action == 6);
                let flags = if action == 7 { 0 } else { 0x200 };
                if claims[cpu].is_none() {
                    let highest = |bits: &[u64; 4]| {
                        (0u8..=255)
                            .rev()
                            .find(|v| bits[*v as usize / 64] & (1 << (*v % 64)) != 0)
                    };
                    let expected = highest(&oracle_irr[cpu])
                        .filter(|v| {
                            flags != 0
                                && (v & 0xf0) > (highest(&oracle_isr[cpu]).unwrap_or(0) & 0xf0)
                        })
                        .map(Event::Fixed);
                    let event = bus.local[cpu].take(flags, 0);
                    if event != expected {
                        why = Some(
                            "I1/I3/I6 claim did not consume exactly one eligible producer token"
                                .into(),
                        );
                    }
                    if flags == 0 && event.is_some() {
                        why = Some("I3 fixed IPI passed guest CLI".into());
                    }
                    if let Some(Event::Fixed(v)) = event {
                        if !produced[cpu][v as usize] {
                            why = Some(
                                "I4/I6 claimed IPI without a destination-scoped producer".into(),
                            );
                        }
                        oracle_irr[cpu][v as usize / 64] &= !(1 << (v % 64));
                    }
                    claims[cpu] = event;
                }
            }
            8 | 9 => {
                let cpu = (action - 8) as usize;
                if let Some(event) = claims[cpu].take() {
                    bus.local[cpu].accepted(event);
                    injected.push((cpu, event));
                    if let Event::Fixed(v) = event {
                        oracle_isr[cpu][v as usize / 64] |= 1 << (v % 64);
                    }
                    if index + 1 == s.steps.len() {
                        tally.fires = 1;
                    }
                }
            }
            10 | 11 => {
                let cpu = (action - 10) as usize;
                if let Some(event) = claims[cpu].take() {
                    bus.local[cpu].failed(event);
                    if let Event::Fixed(v) = event {
                        oracle_irr[cpu][v as usize / 64] |= 1 << (v % 64);
                    }
                    if index + 1 == s.steps.len() {
                        tally.rejects = 1;
                    }
                }
            }
            12 | 13 => {
                let cpu = (action - 12) as usize;
                bus.local[cpu].eoi();
                if let Some(v) = (0u8..=255)
                    .rev()
                    .find(|v| oracle_isr[cpu][*v as usize / 64] & (1 << (*v % 64)) != 0)
                {
                    oracle_isr[cpu][v as usize / 64] &= !(1 << (v % 64));
                }
            }
            _ => unreachable!(),
        }
        for cpu in 0..2 {
            if bus.local[cpu].pending.irr != oracle_irr[cpu]
                || bus.local[cpu].pending.isr != oracle_isr[cpu]
            {
                why = Some("I1/I4/I6 exact destination-scoped IRR/ISR conservation".into());
            }
        }
    }
    if terminal
        && (claims.iter().any(Option::is_some)
            || (0..2).any(|cpu| {
                bus.local[cpu].pending.irr != [0; 4] || bus.local[cpu].pending.isr != [0; 4]
            }))
    {
        why = Some("I1/I6 complete two-actor schedule leaked a producer token".into());
    }
    (format!("{bus:?}/{claims:?}/{injected:?}"), why, tally)
}

fn arbitration(s: &Trace) -> (String, Option<String>, Counts) {
    let mut lapic = Lapic::new();
    lapic.write(LAPIC_SVR, 0x1ff);
    lapic.write(LAPIC_LVTT, 0x40 | (1 << 17));
    lapic.write(LAPIC_DCR, 0xb);
    lapic.write(LAPIC_TMICT, 3);
    let mut due = false;
    let mut nmi = false;
    let mut ipis = std::collections::BTreeSet::new();
    let mut flags = 0;
    let mut ap_noisy = false;
    let mut now = 0;
    let mut injected = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for (index, &action) in s.steps.iter().enumerate() {
        match action {
            0 => {
                now += 1;
                lapic.tick_at(now);
                due = true;
            }
            1 | 2 => {
                let vector = if action == 1 { 0x51 } else { 0x62 };
                lapic.write(LAPIC_ICR, vector | (1 << 18));
                ipis.insert(vector as u8);
            }
            3 => flags ^= 0x200,
            4 | 5 => {
                let refused = action == 5;
                let expected = if refused {
                    None
                } else if nmi {
                    Some(2)
                } else if flags == 0 {
                    None
                } else {
                    ipis.last()
                        .copied()
                        .or_else(|| (due && !ap_noisy).then_some(0x40))
                };
                let got = projection::lapic_drain(&mut lapic, flags, ap_noisy, refused);
                if got != expected {
                    why = Some(
                        "I1/I3/I6 production injection arbitration lost/duplicated a producer"
                            .into(),
                    );
                }
                if let Some(v) = got {
                    if v == 2 {
                        nmi = false;
                    } else if ipis.remove(&v) {
                    } else if v == 0x40 && due {
                        due = false;
                    } else {
                        why = Some("I6 vector has no available producer token".into());
                    }
                    injected.push(v);
                }
                if index + 1 == s.steps.len() {
                    tally.fires = u64::from(got.is_some());
                    tally.rejects = u64::from(refused);
                    tally.suppressed = u64::from(got.is_none());
                }
            }
            6 => ap_noisy = !ap_noisy,
            7 => {
                lapic.write(LAPIC_ICR, (4 << 8) | (1 << 18));
                nmi = true;
            }
            _ => unreachable!(),
        }
        if lapic.peek_due() != due.then_some(0x40)
            || lapic.peek_ipi() != ipis.last().copied()
            || lapic.peek_nmi() != nmi.then_some(2)
        {
            why = Some("I1/I6 arbitration pending producer conservation".into());
        }
    }
    (
        format!(
            "{:?}/{:?}/{:?}/{injected:?}",
            lapic.state(),
            lapic.peek_ipi(),
            lapic.peek_nmi()
        ),
        why,
        tally,
    )
}

#[derive(Clone)]
struct Concurrent {
    trace: Trace,
    pc: [u8; 2],
}

fn concurrent_complete() -> Counts {
    bfs::graph(
        "IRQ two-vCPU complete retry schedules",
        Concurrent {
            trace: Trace {
                seed: usize::MAX,
                steps: vec![],
            },
            pc: [0; 2],
        },
        |s| format!("{}:{:?}/{:?}", s.trace.seed, s.pc, s.trace.steps),
        |s| {
            if s.trace.seed == usize::MAX {
                return (0..2)
                    .map(|seed| {
                        let next = Concurrent {
                            trace: Trace {
                                seed,
                                steps: vec![],
                            },
                            pc: [0; 2],
                        };
                        let (a, why, tally) = ipi_execution(&next.trace, false);
                        let (b, _, _) = ipi_execution(&next.trace, false);
                        (
                            format!("production two-vCPU seed={seed}"),
                            next,
                            why.or_else(|| {
                                (a != b).then(|| "I5 unequal concurrent executions".into())
                            }),
                            tally,
                        )
                    })
                    .collect();
            }
            let mut edges = vec![];
            for actor in 0..2 {
                let pc = s.pc[actor];
                if pc == 6 {
                    continue;
                }
                let send = actor as u8;
                let take = if actor == 0 { 6 } else { 5 };
                let accept = if actor == 0 { 9 } else { 8 };
                let fail = if actor == 0 { 11 } else { 10 };
                let eoi = if actor == 0 { 13 } else { 12 };
                let options = match pc {
                    0 => vec![(send, 1)],
                    1 => vec![(take, 2)],
                    2 => vec![(accept, 5), (fail, 3)],
                    3 => vec![(take, 4)],
                    4 => vec![(accept, 5)],
                    _ => vec![(eoi, 6)],
                };
                for (action, next_pc) in options {
                    let mut next = s.clone();
                    next.pc[actor] = next_pc;
                    next.trace.steps.push(action);
                    let terminal = next.pc == [6; 2];
                    let (a, why, tally) = ipi_execution(&next.trace, terminal);
                    let (b, _, _) = ipi_execution(&next.trace, terminal);
                    edges.push((
                        format!("actor={actor} pc={pc} action={action}"),
                        next,
                        why.or_else(|| (a != b).then(|| "I5 unequal concurrent executions".into())),
                        tally,
                    ));
                }
            }
            edges
        },
        |s| s.pc == [6; 2],
    )
}

fn level_eoi_bound() -> Counts {
    // F-IRQ-6 (corr-w25-irq-delivery-fixes): the bus ledger is shared
    // static model state -- earlier traces' in-service vectors must
    // not shadow this witness's retire, so the ledger resets at the
    // same boundary the io/lapic pair does.
    crate::boot::eoi_bus::reset();
    bfs::graph(
        "F-IRQ-6 missing level EOI bridge",
        0u8,
        |s| s.to_string(),
        |phase| {
            if *phase == 3 {
                return vec![];
            }
            crate::boot::eoi_bus::reset();
            let mut io = IoApic::new();
            let mut lapic = Lapic::new();
            rte(&mut io, 4, 0x51 | (1 << 15));
            io.assert_line(4);
            let mut why = None;
            let action = match *phase {
                0 => "assert unmasked level pin4 vector=0x51",
                1 => {
                    projection::io_drain(&mut io, 0x200, false);
                    "commit vector=0x51; source remains asserted"
                }
                _ => {
                    projection::io_drain(&mut io, 0x200, false);
                    // The intercepted legacy MSR path calls this exact method.
                    // It has no IOAPIC reference and cannot retire remote IRR.
                    lapic.write(0x80b, 0);
                    if io.peek_pending().is_none() {
                        why = Some("I2 still-asserted level did not retrigger at EOI".into());
                    }
                    "guest LAPIC EOI write=0; still-asserted source must retrigger once"
                }
            };
            vec![(action.into(), phase + 1, why, Counts::default())]
        },
        |s| *s == 3,
    )
}

pub fn legacy_destination_bound() {
    let c = prefixes("F-IRQ-7 legacy VM door destination", 2, 5, 4, |s| {
        crate::door_bound::reset();
        projection::kernel_facade(true);
        let mut io = IoApic::new();
        rte(&mut io, 2, 0x40);
        io.mmio_write(IOREGSEL_OFF, u64::from(REG_RED_HI + 4), 4);
        io.mmio_write(IOWIN_OFF, (s.seed as u64) << 24, 4);
        let mut why = None;
        let mut injected = vec![];
        let mut tally = Counts::default();
        for (index, &action) in s.steps.iter().enumerate() {
            match action {
                0 => {
                    io.assert_line(2);
                }
                1 => {
                    projection::io_drain(&mut io, 0x200, false);
                }
                2 | 3 | 4 => {
                    let cpu = usize::from(action == 3);
                    let flags = if action == 4 { 0 } else { 0x200 };
                    let got = crate::door_bound::enter(cpu, flags);
                    if let Some(v) = got {
                        injected.push((cpu, v));
                        if cpu != s.seed {
                            why = Some(
                                "I4 IOAPIC physical destination leaks through broadcast VM door"
                                    .into(),
                            );
                        }
                        if index + 1 == s.steps.len() {
                            tally.fires = 1;
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        projection::kernel_facade(false);
        (
            format!(
                "{:?}/{}/{injected:?}",
                io.peek_pending(),
                crate::door_bound::snapshot()
            ),
            why,
            tally,
        )
    });
    c.print("F-IRQ-7 legacy VM door destination");
}

pub fn run() {
    let c = prefixes("IRQ IO edge composition", 1, 8, 5, |s| io_trace(s, false));
    c.print("IRQ IO edge composition");
    let c = prefixes("IRQ IO level unmask bound", 1, 8, 5, |s| {
        let mut s = s.clone();
        s.seed = 1;
        io_trace(&s, false)
    });
    c.print("IRQ IO level unmask bound");
    let c = prefixes("SPEC original mask invariant", 1, 8, 4, |s| {
        io_trace(s, true)
    });
    c.print("SPEC original mask invariant");
    let c = prefixes("IRQ timer composition", 36, 6, 4, timer_trace);
    c.print("IRQ timer composition");
    let c = prefixes("IRQ PIT composition", 20, 5, 4, pit_trace);
    c.print("IRQ PIT composition");
    let c = prefixes("IRQ two-vCPU ICR entry composition", 2, 14, 4, ipi_trace);
    c.print("IRQ two-vCPU ICR entry composition");
    let c = concurrent_complete();
    c.print("IRQ two-vCPU complete retry schedules");
    let c = prefixes("IRQ production arbitration", 1, 8, 5, arbitration);
    c.print("IRQ production arbitration");
    let c = level_eoi_bound();
    c.print("F-IRQ-6 missing level EOI bridge");
    crate::door_bound::run();
    crate::witnesses::run();
}
