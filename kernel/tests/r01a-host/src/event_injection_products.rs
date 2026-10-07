//! Production-executed event products on the existing exact-prefix/BFS engine.
use crate::{
    bfs::{self, Counts},
    door_bound as native,
    event_injection::*,
    products::{Trace, prefixes},
};
use std::collections::BTreeSet;

fn event(class: Class, vector: u8, error: Option<u32>, length: u8) -> Event {
    Event {
        class,
        vector,
        error,
        length,
    }
}
fn irq() -> Event {
    event(Class::External, 0x40, None, 0)
}
fn nmi() -> Event {
    event(Class::Nmi, 2, None, 0)
}
fn pf() -> Event {
    event(Class::Hardware, 14, Some(5), 0)
}
fn software() -> Event {
    event(Class::SoftwareInterrupt, 2, None, 2)
}
fn guest(flags: u64, shadow: u64) -> Guest {
    Guest {
        flags,
        shadow,
        protected: true,
        readable: true,
    }
}
fn require(ok: bool, why: &mut Option<String>, message: impl Into<String>) {
    if !ok && why.is_none() {
        *why = Some(message.into());
    }
}
fn rank(e: Event) -> u8 {
    match e.class {
        Class::External => 2,
        Class::Nmi => 1,
        _ => 0,
    }
}
fn eligible(e: Event, g: Guest, active: bool) -> bool {
    g.readable
        && match e.class {
            Class::External => g.flags & 0x200 != 0 && g.shadow & 3 == 0,
            Class::Nmi => !active && g.shadow & 0xb == 0,
            Class::Hardware | Class::PrivilegedSoftware if e.vector == 1 => g.shadow & 2 == 0,
            _ => true,
        }
}

#[derive(Debug, Default)]
struct Oracle {
    accepted: Vec<Token>,
    delivered: Vec<Token>,
    active: [bool; CPUS],
    replay: [Option<u64>; CPUS],
    outcomes: Vec<String>,
}
impl Oracle {
    fn stage(&mut self, m: &mut Model, cpu: usize, e: Event, why: &mut Option<String>) {
        let before = m.clone();
        let result = m.stage(cpu, e, true);
        match result {
            Ok(t) => self.accepted.push(t),
            Err(_) => require(*m == before, why, "I1 refused stage changed model"),
        }
        self.outcomes.push(format!("stage:{cpu}:{result:?}"));
    }
    fn prepare(&mut self, m: &mut Model, cpu: usize, g: Guest, why: &mut Option<String>) {
        let active = m.active(cpu);
        let mut pending: Vec<_> = self
            .accepted
            .iter()
            .filter(|t| {
                t.cpu == cpu
                    && !self.delivered.contains(t)
                    && eligible(t.event, g, self.active[cpu])
            })
            .copied()
            .collect();
        pending.sort_by_key(|t| (rank(t.event), t.serial));
        let expected = if let Some(id) = self.replay[cpu] {
            pending.into_iter().find(|t| t.serial == id)
        } else {
            pending.first().copied()
        };
        let result = m.prepare(cpu, g);
        require(
            m.kick_pending(cpu) == Some(false),
            why,
            "I4 prepare left kick latched, including refused/busy entry",
        );
        if let Ok(Prepared::Entry(entry)) = result {
            require(
                active.is_none(),
                why,
                "I1 second entry replaced armed transaction",
            );
            require(
                entry.token == expected,
                why,
                format!("I2 priority/FIFO/replay: {:?} != {expected:?}", entry.token),
            );
            if let Some(t) = entry.token {
                let expected = 0x8000_0000
                    | u32::from(t.event.vector)
                    | (t.event.class as u32) << 8
                    | if t.event.error.is_some() { 0x800 } else { 0 };
                require(
                    entry.encoding.information == expected
                        && entry.encoding.error == t.event.error.unwrap_or(0)
                        && entry.encoding.length == u32::from(t.event.length),
                    why,
                    "I1/A1 class/code/length changed before entry",
                );
                require(
                    t.cpu == cpu && eligible(t.event, g, self.active[cpu]),
                    why,
                    "I3/I5 blocked or foreign token armed",
                );
            } else {
                require(
                    entry.encoding == Encoding::default(),
                    why,
                    "I1 phantom valid entry without producer",
                );
            }
        }
        if result == Err(Refusal::Busy) {
            require(
                m.active(cpu) == active,
                why,
                "I1 busy entry replaced previous arm",
            );
        }
        self.outcomes
            .push(format!("prepare:{cpu}:{g:?}:{result:?}"));
    }
    fn finish(&mut self, m: &mut Model, cpu: usize, outcome: Outcome, why: &mut Option<String>) {
        let before = m.clone();
        let armed = m.active(cpu);
        let result = m.finish(cpu, outcome);
        match result {
            Ok(Some(t)) => {
                require(
                    outcome == Outcome::Delivered && armed.is_some_and(|a| a.token == Some(t)),
                    why,
                    "I1 fabricated delivery without matching arm",
                );
                require(
                    !self.delivered.contains(&t) && self.accepted.contains(&t),
                    why,
                    "I1 duplicate or unproduced delivery",
                );
                require(t.cpu == cpu, why, "I5 cross-recipient finish");
                self.delivered.push(t);
                self.replay[cpu] = None;
                if t.event.class == Class::Nmi {
                    self.active[cpu] = true;
                }
            }
            Ok(None) => {
                if outcome == Outcome::Vectoring {
                    if let Some(t) = armed.and_then(|e| e.token) {
                        self.replay[cpu] = Some(t.serial);
                    }
                }
            }
            Err(_) => require(*m == before, why, "I1 refused finish changed armed state"),
        }
        self.outcomes
            .push(format!("finish:{cpu}:{outcome:?}:{result:?}"));
    }
    fn check(&self, m: &Model, why: &mut Option<String>) {
        let mut actual: Vec<_> = (0..CPUS)
            .flat_map(|c| m.pending(c).unwrap().iter().flatten().copied())
            .collect();
        let mut expected: Vec<_> = self
            .accepted
            .iter()
            .filter(|t| !self.delivered.contains(t))
            .copied()
            .collect();
        actual.sort_by_key(|t| t.serial);
        expected.sort_by_key(|t| t.serial);
        require(
            actual == expected,
            why,
            format!("I1 conservation: {actual:?} != {expected:?}"),
        );
        require(
            actual
                .iter()
                .map(|t| t.serial)
                .collect::<BTreeSet<_>>()
                .len()
                == actual.len(),
            why,
            "I1 token duplicated in queues",
        );
        for c in 0..CPUS {
            require(
                m.nmi_active(c) == Some(self.active[c]),
                why,
                "I3 NMI active/IRET state disagrees",
            );
        }
    }
}

fn typed_trace(s: &Trace, two: bool) -> (String, Option<String>, Counts) {
    let mut m = Model::new(s.seed & 1 == 0, s.seed & 1 == 0);
    let mut o = Oracle::default();
    let mut why = None;
    let mut tally = Counts::default();
    for (i, &a) in s.steps.iter().enumerate() {
        let delivered = o.delivered.len();
        if two {
            match a {
                0..=5 => {
                    let cpu = usize::from(a >= 3);
                    let e = match a % 3 {
                        0 => irq(),
                        1 => nmi(),
                        _ => pf(),
                    };
                    o.stage(&mut m, cpu, e, &mut why);
                }
                6 | 7 => {
                    let c = usize::from(a - 6);
                    m.kick(c).unwrap();
                    o.outcomes.push(format!("kick{c}"));
                }
                8 | 9 => {
                    let c = usize::from(a - 8);
                    let flags = if s.seed & 2 != 0 && c == 1 { 0 } else { 0x200 };
                    o.prepare(&mut m, c, guest(flags, 0), &mut why);
                }
                10 | 11 => {
                    let c = usize::from(a - 10);
                    let outcome = if s.seed & 2 != 0 {
                        Outcome::EntryFailed
                    } else {
                        Outcome::Delivered
                    };
                    o.finish(&mut m, c, outcome, &mut why);
                }
                _ => unreachable!(),
            }
        } else {
            match a {
                0..=3 => o.stage(
                    &mut m,
                    0,
                    [irq(), nmi(), pf(), software()][a as usize],
                    &mut why,
                ),
                4 => {
                    m.kick(0).unwrap();
                    o.outcomes.push("kick0".into());
                }
                5 | 6 => o.prepare(
                    &mut m,
                    0,
                    guest(if a == 5 { 0x200 } else { 0 }, if a == 5 { 0 } else { 3 }),
                    &mut why,
                ),
                7 | 8 => o.finish(
                    &mut m,
                    0,
                    if a == 7 {
                        Outcome::Delivered
                    } else {
                        Outcome::EntryFailed
                    },
                    &mut why,
                ),
                9 => {
                    m.iret(0).unwrap();
                    o.active[0] = false;
                    o.outcomes.push("iret0".into());
                }
                _ => unreachable!(),
            }
        }
        o.check(&m, &mut why);
        if i + 1 == s.steps.len() {
            tally.completions = (o.delivered.len() - delivered) as u64;
        }
        if why.is_some() {
            break;
        }
    }
    (format!("{m:?}/{o:?}"), why, tally)
}

fn blocking(s: &Trace) -> (String, Option<String>, Counts) {
    let mut seed = s.seed;
    let class = seed % 6;
    seed /= 6;
    let protected = seed & 1 != 0;
    seed >>= 1;
    let flags = if seed & 1 != 0 { 0x200 } else { 0 };
    seed >>= 1;
    let shadow = (seed & 15) as u64;
    seed >>= 4;
    let active = seed & 1 != 0;
    seed >>= 1;
    let readable = seed & 1 != 0;
    seed >>= 1;
    let caps = seed & 3;
    let e = [
        irq(),
        nmi(),
        event(Class::Hardware, 14, protected.then_some(5), 0),
        event(Class::Hardware, 1, None, 0),
        software(),
        event(Class::SoftwareException, 3, None, 1),
    ][class];
    let mut m = Model::new(caps & 1 != 0, caps & 2 != 0);
    if active {
        m.stage(0, nmi(), true).unwrap();
        m.prepare(0, guest(0x200, 0)).unwrap();
        m.finish(0, Outcome::Delivered).unwrap();
    }
    let token = m.stage(0, e, protected).unwrap();
    let g = Guest {
        flags,
        shadow,
        protected,
        readable,
    };
    let result = m.prepare(0, g);
    let mut why = None;
    let can = eligible(e, g, active);
    match result {
        Ok(Prepared::Entry(entry)) => {
            require(
                entry.token == can.then_some(token),
                &mut why,
                "I3 incorrect class-specific blocking verdict",
            );
            require(
                entry.windows.interrupt == (caps & 1 != 0 && e.class == Class::External && !can),
                &mut why,
                "A3 wrong interrupt-window request",
            );
            require(
                entry.windows.nmi == (caps & 2 != 0 && e.class == Class::Nmi && !can),
                &mut why,
                "A3 wrong NMI-window request",
            );
        }
        Err(Refusal::ReadFailed) => require(
            !readable,
            &mut why,
            "I3 readable entry refused as failed read",
        ),
        _ => require(false, &mut why, format!("I3 unexpected result {result:?}")),
    }
    require(
        m.pending(0)
            .unwrap()
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>()
            == vec![token],
        &mut why,
        "I1 prepare consumed before confirmed delivery",
    );
    (format!("{m:?}/{result:?}"), why, Counts::default())
}

fn word_census(s: &Trace) -> (String, Option<String>, Counts) {
    let mut seed = s.seed;
    let ty = seed % 8;
    seed /= 8;
    let v = (seed % 256) as u8;
    seed /= 256;
    let code = seed & 1 != 0;
    seed >>= 1;
    let protected = seed & 1 != 0;
    seed >>= 1;
    let len = [0, 1, 15, 16][seed % 4];
    let word = Encoding {
        information: 0x8000_0000 | ((ty as u32) << 8) | u32::from(v) | if code { 0x800 } else { 0 },
        error: if v == 8 { 0 } else { 5 },
        length: len,
    };
    let result = Event::decode(word, protected);
    let mut why = None;
    let v_ok = match ty {
        0 => v >= 16,
        2 => v == 2,
        3 => matches!(v,0..=14|16..=21) && v != 2,
        4 => true,
        5 => v == 1,
        6 => matches!(v, 3 | 4),
        _ => false,
    };
    let err = ty == 3 && protected && [8, 10, 11, 12, 13, 14, 17, 21].contains(&v);
    let expected = v_ok && code == err && (!(4..=6).contains(&ty) || (1..=15).contains(&len));
    require(
        result.is_ok() == expected,
        &mut why,
        format!("A1 word {word:?} verdict {result:?} != {expected}"),
    );
    if let Ok(Some(e)) = result {
        let encoded = e.encode(protected).unwrap();
        require(
            encoded.information == word.information
                && encoded.error == if code { word.error } else { 0 }
                && encoded.length == if (4..=6).contains(&ty) { len } else { 0 },
            &mut why,
            "A1 encode/decode changed meaningful fields",
        );
    }
    (format!("{word:?}/{result:?}"), why, Counts::default())
}

fn typed_scripts(s: &Trace) -> (String, Option<String>, Counts) {
    let mut m = Model::new(true, true);
    let mut o = Oracle::default();
    let mut why = None;
    // Every script executes production calls; the horizon exposes deep
    // retry/IRET/replay paths without pretending to enumerate whole guests.
    for phase in 0..s.steps.len() {
        match s.seed {
            0 => match phase {
                0 | 3 => o.stage(&mut m, 0, nmi(), &mut why),
                1 | 4 | 7 => o.prepare(&mut m, 0, guest(0x200, 0), &mut why),
                2 | 5 | 8 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                6 => {
                    m.iret(0).unwrap();
                    o.active[0] = false;
                }
                _ => {}
            },
            1 => match phase {
                0 => o.stage(&mut m, 0, irq(), &mut why),
                1 | 3 | 5 => o.prepare(&mut m, 0, guest(0x200, 0), &mut why),
                2 => o.finish(&mut m, 0, Outcome::EntryFailed, &mut why),
                4 | 6 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                _ => {}
            },
            2 => match phase {
                0 => o.stage(&mut m, 0, software(), &mut why),
                1 | 4 => o.prepare(&mut m, 0, guest(0x200, 0), &mut why),
                2 => o.finish(&mut m, 0, Outcome::Vectoring, &mut why),
                3 => o.stage(&mut m, 0, pf(), &mut why),
                5 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                6 => o.prepare(&mut m, 0, guest(0, 3), &mut why),
                7 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                _ => {}
            },
            3 => match phase {
                0..=4 => o.stage(&mut m, 0, irq(), &mut why),
                5 => {
                    let before = m.clone();
                    let e = event(Class::Hardware, 14, Some(0x10000), 0);
                    require(
                        m.stage(0, e, true) == Err(Refusal::ErrorCode) && m == before,
                        &mut why,
                        "A1 high error bits accepted/mutated",
                    );
                }
                6 => {
                    let before = m.clone();
                    require(
                        m.kick(CPUS) == Err(Refusal::Cpu) && m == before,
                        &mut why,
                        "I5 bad recipient mutated model",
                    );
                }
                _ => {}
            },
            4 => match phase {
                0 => o.stage(
                    &mut m,
                    0,
                    event(Class::SoftwareException, 3, None, 1),
                    &mut why,
                ),
                1 | 5 => o.prepare(&mut m, 0, guest(0, 3), &mut why),
                2 => {
                    m.kick(0).unwrap();
                }
                3 => o.prepare(&mut m, 0, guest(0x200, 0), &mut why),
                4 => o.finish(&mut m, 0, Outcome::EntryFailed, &mut why),
                6 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                _ => {}
            },
            5 => match phase {
                0 => o.stage(&mut m, 0, nmi(), &mut why),
                1 => o.prepare(&mut m, 0, guest(0, 0), &mut why),
                2 => o.finish(&mut m, 0, Outcome::Vectoring, &mut why),
                3 => o.finish(&mut m, 0, Outcome::EntryFailed, &mut why),
                4 => o.prepare(&mut m, 0, guest(0, 0), &mut why),
                5 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                _ => {}
            },
            6 => match phase {
                0 => {
                    m.kick(0).unwrap();
                }
                1 => {
                    require(
                        m.prepare(0, guest(0x200, 0)) == Ok(Prepared::Kick),
                        &mut why,
                        "I4 naked kick not reported",
                    );
                }
                2 => o.prepare(&mut m, 0, guest(0x200, 0), &mut why),
                3 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                4 => {
                    let word = Encoding {
                        information: 0x7fff_ffff,
                        error: u32::MAX,
                        length: u32::MAX,
                    };
                    require(
                        Event::decode(word, true) == Ok(None),
                        &mut why,
                        "A1 invalid bit did not suppress ignored fields",
                    );
                }
                _ => {}
            },
            7 => match phase {
                0 => o.stage(&mut m, 0, pf(), &mut why),
                1 => {
                    let mut g = guest(0x200, 0);
                    g.protected = false;
                    let result = m.prepare(0, g);
                    require(
                        result == Err(Refusal::ErrorCode),
                        &mut why,
                        "A1 real-mode transition armed forbidden code",
                    );
                }
                2 => o.prepare(&mut m, 0, guest(0, 3), &mut why),
                3 => o.finish(&mut m, 0, Outcome::Delivered, &mut why),
                4 => {
                    let word = Encoding {
                        information: 0x8000_1040,
                        error: 0,
                        length: 0,
                    };
                    require(
                        Event::decode(word, true) == Err(Refusal::Reserved),
                        &mut why,
                        "A1 reserved bit12 accepted",
                    );
                }
                _ => {}
            },
            _ => unreachable!(),
        }
        o.check(&m, &mut why);
        if why.is_some() {
            break;
        }
    }
    (format!("{m:?}/{o:?}"), why, Counts::default())
}

fn native_trace(s: &Trace) -> (String, Option<String>, Counts) {
    native::native_reset();
    let mut expected = BTreeSet::new();
    let mut delivered = vec![];
    let mut out = vec![];
    let mut why = None;
    for &a in &s.steps {
        match a {
            0 | 1 => {
                let c = usize::from(a);
                let v = [0x40, 0x51][c];
                if native::native_stage(c, v, None) {
                    expected.insert((c, v));
                }
                out.push(format!("stage{c}"));
            }
            2 | 3 => {
                let c = usize::from(a - 2);
                native::native_kick(c);
                out.push(format!("kick{c}"));
            }
            4..=7 => {
                let c = usize::from((a - 4) % 2);
                let failure = if a >= 6 { 1 + (s.seed % 2) as u8 } else { 0 };
                let flags = if s.seed >= 2 { 0 } else { 0x200 };
                let before = native::native_pending(c);
                let sibling = native::native_pending(1 - c);
                let result = native::native_enter(c, flags, 0, failure, false);
                require(
                    !native::native_flags()[c],
                    &mut why,
                    "I4 runnable entry left kick latched",
                );
                require(
                    !result.0 || before.is_empty(),
                    &mut why,
                    "I4 staged event stranded behind Kick",
                );
                require(
                    native::native_pending(1 - c) == sibling,
                    &mut why,
                    "I5 native entry consumed sibling queue",
                );
                if result.1 & (1 << 31) != 0 {
                    let v = result.1 as u8;
                    require(
                        expected.contains(&(c, v)),
                        &mut why,
                        "I1/I5 native injection without recipient producer",
                    );
                    require(
                        flags & 0x200 != 0,
                        &mut why,
                        "I3 maskable native inject at IF=0",
                    );
                    if failure == 0 {
                        expected.remove(&(c, v));
                        delivered.push((c, v));
                    }
                }
                out.push(format!("entry{c}:{result:?}"));
            }
            _ => unreachable!(),
        }
        let actual: BTreeSet<_> = (0..CPUS)
            .flat_map(|c| native::native_pending(c).into_iter().map(move |t| (c, t.0)))
            .collect();
        require(
            actual == expected,
            &mut why,
            format!("I1 native pending {actual:?} != {expected:?}"),
        );
        if why.is_some() {
            break;
        }
    }
    (
        format!(
            "{}/{expected:?}/{delivered:?}/{out:?}",
            native::native_snapshot()
        ),
        why,
        Counts::default(),
    )
}

fn native_scripts(s: &Trace) -> (String, Option<String>, Counts) {
    native::native_reset();
    let mut why = None;
    let mut out = vec![];
    for phase in 0..s.steps.len() {
        match s.seed {
            0 | 1 => match phase {
                0 => {
                    require(
                        native::native_stage_reflection(0x8000_0b0e, Some(5)),
                        &mut why,
                        "native PF stage refused",
                    );
                }
                1 => {
                    let r = native::native_enter(0, 0, 3, 1 + s.seed as u8, false);
                    require(
                        r.1 == 0x8000_0b0e && r.2 == 5,
                        &mut why,
                        "native PF encoding/error mismatch",
                    );
                    out.push(r);
                }
                2 => {
                    let r = native::native_enter(0, 0, 3, 0, false);
                    require(
                        r.1 == 0x8000_0b0e && r.2 == 5,
                        &mut why,
                        "native failed PF entry lost paired error",
                    );
                    out.push(r);
                }
                _ => {}
            },
            2 => match phase {
                0 => native::native_kick(0),
                1 => {
                    require(
                        native::native_racing(0) && !native::native_flags()[0],
                        &mut why,
                        "ModelOnly race kick was not consumed",
                    );
                }
                2 => {
                    native::native_stage(0, 0x40, None);
                }
                3 => {
                    require(
                        !native::native_racing(0) && !native::native_flags()[0],
                        &mut why,
                        "ModelOnly racing kick stranded staged event",
                    );
                }
                _ => {}
            },
            3 | 4 | 5 => match phase {
                0 => native::native_bus(1, 0x51),
                1 => {
                    let kind = if s.seed == 3 { 3 } else { (s.seed - 3) as u8 };
                    let r = native::native_enter(1, 0x200, 0, kind, false);
                    require(
                        r.1 == 0x8000_0051 && native::native_bus_pending(1, 0x51),
                        &mut why,
                        "native Claim failed/vectoring did not restore IRR",
                    );
                    out.push(r);
                }
                2 => {
                    let r = native::native_enter(1, 0x200, 0, 0, false);
                    require(
                        r.1 == 0x8000_0051 && !native::native_bus_pending(1, 0x51),
                        &mut why,
                        "native Claim retry missing/double",
                    );
                    out.push(r);
                }
                _ => {}
            },
            6 => match phase {
                0 => {
                    native::native_stage(0, 0x40, None);
                }
                1 => {
                    let r = native::native_enter(0, 0, 0, 0, false);
                    require(r.1 == 0, &mut why, "native ext-int ignored cli");
                    out.push(r);
                }
                2 => {
                    let r = native::native_enter(0, 0x200, 0, 0, false);
                    require(
                        r.1 == 0x8000_0040,
                        &mut why,
                        "native window retry lost interrupt",
                    );
                    out.push(r);
                }
                _ => {}
            },
            _ => unreachable!(),
        }
        if why.is_some() {
            break;
        }
    }
    (
        format!("{}/{out:?}", native::native_snapshot()),
        why,
        Counts::default(),
    )
}

fn native_fields(s: &Trace) -> (String, Option<String>, Counts) {
    native::native_reset();
    let mut why = None;
    let vectors: [u8; 15] = [6, 8, 10, 11, 12, 13, 14, 17, 18, 19, 20, 21, 1, 3, 4];
    let v = vectors[s.seed];
    let enabled = native::native_bitmap() & (1u64 << v) != 0;
    let mut out = 0;
    if s.seed >= 12 {
        require(
            !enabled,
            &mut why,
            "B-SOFTWARE changed: software trap now intercepted; widen production product",
        );
        // NMI does not use the exception bitmap. These configurations also
        // execute its real class encoder and conservative blocking gate.
        native::native_kick(0);
        // A host NMI without reported_exception follows the documented
        // native broadcast contract; do not fabricate a fault reporter.
        assert!(native::post(2).is_ok());
        let shadow = [1, 2, 8][s.seed - 12];
        let blocked = native::native_enter(0, 0, shadow, 0, false);
        require(
            blocked.1 == 0 && !native::native_pending(0).is_empty(),
            &mut why,
            "I1/I3 native NMI blocked entry lost or armed event",
        );
        let open = native::native_enter(0, 0, 0, 0, false);
        out = open.1;
        require(
            open.1 == 0x8000_0202 && open.2 == 0,
            &mut why,
            "A1/I3 native NMI type or IF-independent readiness changed",
        );
        require(
            native::native_enter(0, 0, 0, 0, false).1 == 0,
            &mut why,
            "I1 native NMI duplicated after shadow cleared",
        );
    } else {
        require(
            enabled,
            &mut why,
            "native field fixture not admitted by real exception bitmap",
        );
        let code = if [8, 10, 11, 12, 13, 14, 17, 21].contains(&v) {
            Some(if matches!(v, 8 | 17) { 0 } else { 5 })
        } else {
            None
        };
        let info = 0x8000_0300 | u64::from(v) | if code.is_some() { 0x800 } else { 0 };
        require(
            native::native_stage_reflection(info, code),
            &mut why,
            "admitted reflection stage refused",
        );
        let r = native::native_enter(0, 0, 3, 0, false);
        out = r.1;
        require(
            r.1 == info && r.2 == code.unwrap_or(0),
            &mut why,
            "native admitted vector/type/error pairing changed",
        );
    }
    (
        format!(
            "bitmap={:#x};vector={v};admitted={enabled};out={out:#x}/{}",
            native::native_bitmap(),
            native::native_snapshot()
        ),
        why,
        Counts::default(),
    )
}

fn native_halt(s: &Trace) -> (String, Option<String>, Counts) {
    native::native_reset();
    let mut why = None;
    let cpu = s.seed;
    let mut out = vec![];
    for phase in 0..s.steps.len() {
        match phase {
            0 => {
                require(
                    native::native_stage(cpu, 0x40, None),
                    &mut why,
                    "HLT stage refused",
                );
            }
            1 => {
                let r = native::native_enter(cpu, 0, 0, 0, false);
                require(r.1 == 0, &mut why, "HLT masked event armed");
                out.push(r);
            }
            2 => {
                require(
                    native::native_halt_flow(cpu) == (true, true, 1),
                    &mut why,
                    "I4 HaltResident wire did not wake VMM resume consumer",
                );
            }
            3 => {
                let r = native::native_enter(cpu, 0x200, 1, 0, false);
                require(
                    r.1 == 0x8000_0040,
                    &mut why,
                    "I4 resident reentry did not consume deferred wake",
                );
                out.push(r);
            }
            4 => {
                let r = native::native_enter(cpu, 0x200, 0, 0, false);
                require(r.1 == 0, &mut why, "I1 resident wake delivered twice");
                out.push(r);
            }
            _ => unreachable!(),
        }
    }
    (
        format!("{}/{out:?}", native::native_snapshot()),
        why,
        Counts::default(),
    )
}

fn script(name: &str, length: u8, execute: impl Fn(u8) -> Option<String>) -> Counts {
    bfs::graph(
        name,
        0u8,
        |s| s.to_string(),
        |&s| {
            if s == length {
                return vec![];
            }
            let a = execute(s);
            let b = execute(s);
            let why = a
                .clone()
                .or_else(|| (a != b).then(|| "I6 unequal script replay".into()));
            let label = match (name, s) {
                ("F-INJ-4 designation consumed before commit", 0) => "real vcpu_kick(A)".into(),
                ("F-INJ-4 designation consumed before commit", 1) => {
                    "entry(A, IF=1, shadow=0); naked Kick clears designation".into()
                }
                ("F-INJ-4 designation consumed before commit", 2) => {
                    "real vm_inject_interrupt(0x40), no remaining designation".into()
                }
                ("F-INJ-4 designation consumed before commit", _) => {
                    "entry(B, IF=1, shadow=0)".into()
                }
                ("F-INJ-3 accepted capacity loss", phase) if phase % 2 == 0 => {
                    format!("real kick(A)+commit({:#x}); Ok", 0x40 + phase / 2)
                }
                ("F-INJ-3 accepted capacity loss", _) => {
                    "entry(A, IF=1, STI shadow=1); external not armed".into()
                }
                ("SPEC priority direction", _) => {
                    "typed PF+NMI priority; real prior IRQ+reflected PF(code=5)+entry".into()
                }
                (_, 0) => "real kick(A)+commit(0x40); Ok".into(),
                ("F-INJ-2 legacy vectoring loss", _) => {
                    "entry(A, IF=1, shadow=0, IDT-vectoring=0x80000040)".into()
                }
                _ => "entry(A, IF=1, shadow=0)".into(),
            };
            vec![(label, s + 1, why, Counts::default())]
        },
        |&s| s == length,
    )
}

fn findings(historical: bool) {
    let c = script(
        if historical {
            "REGRESSION historical kick wedge"
        } else {
            "INJ corrected kick wedge"
        },
        2,
        |phase| {
            native::native_reset();
            native::native_stage(0, 0x40, None);
            if phase == 1 {
                let r = native::native_enter(0, 0x200, 0, 0, historical);
                return (r.0||r.1!=0x8000_0040).then(||format!("I4 kick stopped entry with staged producer: {r:?}; flags={:?}; pending={:?}",native::native_flags(),native::native_pending(0)));
            }
            None
        },
    );
    c.print(if historical {
        "REGRESSION historical kick wedge"
    } else {
        "INJ corrected kick wedge"
    });
    if historical {
        return;
    }
    let c = script("F-INJ-2 legacy vectoring loss", 2, |phase| {
        native::native_reset();
        native::native_stage(0, 0x40, None);
        if phase == 1 {
            let r = native::native_enter(0, 0x200, 0, 3, false);
            return native::native_pending(0).is_empty().then(||format!("I1 incomplete IDT vectoring after entry {r:?}: no staged, tail or VM latch; Claim occupied/None"));
        }
        None
    });
    c.print("F-INJ-2 legacy vectoring loss");
    let c = script("F-INJ-3 accepted capacity loss", 10, |phase| {
        native::native_reset();
        let mut expected = BTreeSet::new();
        for action in 0..=phase {
            let v = 0x40 + action / 2;
            if action % 2 == 0 {
                assert!(native::native_stage(0, v, None));
                expected.insert(v);
            } else {
                assert_eq!(native::native_enter(0, 0x200, 1, 0, false).1, 0);
            }
        }
        let actual: BTreeSet<_> = native::native_pending(0).iter().map(|t| t.0).collect();
        (actual!=expected).then(||format!("I1 accepted vectors {expected:?} became {actual:?} after blocked consume; youngest accepted IRQ dropped"))
    });
    c.print("F-INJ-3 accepted capacity loss");
    let c = script("F-INJ-4 designation consumed before commit", 4, |phase| {
        native::native_reset();
        native::native_kick(0);
        if phase >= 1 {
            assert!(native::native_enter(0, 0x200, 0, 0, false).0);
        }
        if phase >= 2 {
            assert!(native::post(0x40).is_ok());
        }
        if phase == 3 {
            let r = native::native_enter(1, 0x200, 0, 0, false);
            return (r.1==0x8000_0040).then(||format!("I5 A designation cleared by A naked entry; intended A producer 0x40 staged broadcast and injected on B: {r:?}"));
        }
        None
    });
    c.print("F-INJ-4 designation consumed before commit");
    let c = script("SPEC priority direction", 1, |_| {
        let mut m = Model::new(true, true);
        let fault = m.stage(0, pf(), true).unwrap();
        m.stage(0, nmi(), true).unwrap();
        let entry = m.prepare(0, guest(0x200, 0)).unwrap();
        native::native_reset();
        assert!(native::native_stage(0, 0x40, None));
        assert!(native::native_stage_reflection(0x8000_0b0e, Some(5)));
        let reflected = native::native_enter(0, 0x200, 0, 0, false);
        assert_eq!((reflected.1, reflected.2), (0x8000_0b0e, 5));
        matches!(entry,Prepared::Entry(e) if e.token==Some(fault)).then(||format!("original NMI > ext-int > exception is not the native reinjection contract: reflected PF precedes prior IRQ {reflected:?}; typed PF precedes NMI; full SDM priority bounded"))
    });
    c.print("SPEC priority direction");
}

pub fn run(pre: bool, present: bool) {
    println!("INJ model_present={present}; host API only; guest-mark coverage: not-run");
    findings(true);
    if pre {
        findings(false);
        println!(
            "EMIT-AFTER-CHECK: native injection witnesses completed; absent baseline model; guest marks not-run"
        );
        return;
    }
    for (name, seeds, actions, depth, execute) in [
        (
            "INJ typed transactions",
            2,
            10,
            5,
            typed_one as fn(&Trace) -> _,
        ),
        ("INJ two-vCPU transactions", 4, 12, 4, typed_two),
        ("INJ class blocking windows", 6144, 0, 0, blocking),
        ("INJ event word census", 32768, 0, 0, word_census),
        ("INJ deep retry IRET replay", 8, 1, 9, typed_scripts),
        ("INJ native kick entry composition", 4, 8, 4, native_trace),
        ("INJ native refusal Claim retry", 7, 1, 5, native_scripts),
    ] {
        let counts = prefixes(name, seeds, actions, depth, execute);
        counts.print(name);
    }
    let counts = prefixes("INJ native admissible reflections", 15, 0, 0, native_fields);
    counts.print("INJ native admissible reflections");
    let counts = prefixes("INJ native HaltResident reentry", 2, 1, 5, native_halt);
    counts.print("INJ native HaltResident reentry");
    findings(false);
    println!("EMIT-AFTER-CHECK: injection production products completed; guest marks not-run");
}
fn typed_one(s: &Trace) -> (String, Option<String>, Counts) {
    typed_trace(s, false)
}
fn typed_two(s: &Trace) -> (String, Option<String>, Counts) {
    typed_trace(s, true)
}
