//! Timer composition through the shared exact-prefix engine and real devices.
use crate::{
    bfs::Counts,
    boot::{consumer::*, ioapic_guest::IoApic, pit::Pit, rtc::*},
    door_bound,
    guest_apic::{Bus, Event},
    products::{Trace, prefixes},
    projection, timer_projection,
    witnesses::rte,
};
fn reg(r: &mut Rtc, index: u8, value: u8) {
    r.write_index(index as u64);
    r.write_data(value as u64);
}
fn rd(r: &mut Rtc, index: u8) -> u8 {
    r.write_index(index as u64);
    r.read_data() as u8
}
fn apic() -> Lapic {
    let mut l = Lapic::new();
    l.write(LAPIC_SVR, 0x1ff);
    l.write(LAPIC_LVTT, (2 << 17) | 0xec);
    l
}
fn result(text: String, why: Option<String>) -> (String, Option<String>, Counts) {
    (text, why, Counts::default())
}
fn period(rate: u8) -> Option<u64> {
    match rate {
        0 => None,
        1 => Some(128),
        2 => Some(256),
        3..=15 => Some(1 << (rate - 1)),
        _ => unreachable!(),
    }
}

fn deadline(s: &Trace) -> (String, Option<String>, Counts) {
    let mut l = apic();
    let mut now = [0, 1, u64::MAX - 2, u64::MAX][s.seed];
    let mut d = 0;
    let mut pending = false;
    let mut masked = false;
    let mut ipi = false;
    let mut fires = 0;
    let mut delivered = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for &a in &s.steps {
        tally = Counts::default();
        let before = l.tsc_fires();
        match a {
            0..=3 => {
                d = match a {
                    0 => 0,
                    1 => 2,
                    2 => u64::MAX,
                    _ => now.wrapping_add(3),
                };
                projection::arm_at(&mut l, d, now);
                if d != 0 && now >= d {
                    d = 0;
                    if !masked && !pending {
                        pending = true;
                        fires += 1;
                    }
                }
            }
            4 => {
                now = now.wrapping_add(1);
                l.tick_at(now);
                if d != 0 && now >= d {
                    d = 0;
                    if !masked && !pending {
                        pending = true;
                        fires += 1;
                    }
                }
            }
            5 => {
                let expected = if ipi {
                    Some(0x51)
                } else if pending && !masked {
                    Some(0xec)
                } else {
                    None
                };
                let got = projection::lapic_drain(&mut l, 0x200, false, false);
                if got != expected {
                    why = Some("I2 accepted producer/commit mismatch".into());
                }
                if ipi {
                    ipi = false;
                } else if got.is_some() {
                    pending = false;
                }
                tally.fires = u64::from(got.is_some());
                delivered.push(got);
            }
            6 => {
                l.write(LAPIC_ICR, (1 << 18) | 0x51);
                ipi = true;
            }
            7 => {
                masked = !masked;
                l.write(LAPIC_LVTT, (2 << 17) | 0xec | ((masked as u64) << 16));
            }
            _ => unreachable!(),
        }
        tally.completions = l.tsc_fires() - before;
        if l.tsc_deadline() != d || l.state().4 != pending || l.tsc_fires() != fires {
            why = Some(format!(
                "I1/I2/I3 unsigned deadline window: now={now} expected={d}/{pending}/{fires} actual={}/{}/{}",
                l.tsc_deadline(),
                l.state().4,
                l.tsc_fires()
            ));
        }
    }
    (
        format!(
            "{:?}/{}/{}/{:?}/{:?}",
            l.state(),
            l.tsc_deadline(),
            l.tsc_fires(),
            l.pending_ipi(),
            delivered
        ),
        why,
        tally,
    )
}

fn pit_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let mode = [2, 3, 6, 7][s.seed / 4];
    let reload = [2, 5, 11933, 65536][s.seed % 4];
    let mut p = Pit::new();
    p.write_mode(0x30 | (mode << 1));
    p.write_data(0, reload & 255);
    p.write_data(0, (reload >> 8) & 255);
    let mut phase = 0;
    let mut sum = 0;
    let mut why = None;
    let mut tail = 0;
    for &a in &s.steps {
        let t = [0, 1, 4, 11932, 65537][a as usize];
        let expected = (phase + t) / reload;
        phase = (phase + t) % reload;
        let actual = p.advance(t);
        sum += actual as u64;
        tail = actual as u64;
        if actual as u64 != expected {
            why = Some("I5 PIT debit/period conservation".into());
        }
    }
    (
        format!("{sum}/{}", p.read_data(0)),
        why,
        Counts {
            fires: tail,
            ..Counts::default()
        },
    )
}
fn rtc_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let mut r = Rtc::new();
    let mut rate = (s.seed % 16) as u8;
    let pie = s.seed / 16 % 2 != 0;
    let set = s.seed / 32 != 0;
    reg(&mut r, REG_A, 0x20 | rate);
    reg(
        &mut r,
        REG_B,
        2 | if pie { REGB_PIE } else { 0 } | if set { REGB_SET } else { 0 },
    );
    let mut phase = 0;
    let mut frac = 0;
    let mut sec_phase = 0;
    let mut secs = 0;
    let mut flags = 0;
    let mut delivered = 0;
    let mut why = None;
    let mut tail = 0;
    for &a in &s.steps {
        tail = 0;
        if a == 4 {
            rate = 3;
            reg(&mut r, REG_A, 0x20 | rate);
        } else if a == 5 {
            let c = rd(&mut r, REG_C);
            let expected = flags
                | if flags & REGC_PF != 0 && pie {
                    REGC_IRQF
                } else {
                    0
                };
            if c != expected {
                why = Some("I5 RTC RegC acknowledgement".into());
            }
            flags = 0;
        } else {
            let mt = [0, 1000, 32760000, 8000][a as usize];
            let t = (frac + mt) / 1000;
            frac = (frac + mt) % 1000;
            let n = period(rate).map(|p| (phase % p + t) / p).unwrap_or(0);
            phase = (phase + t) % 32768;
            if n != 0 {
                flags |= REGC_PF;
            }
            if !set {
                let n = (sec_phase + t) / 32768;
                sec_phase = (sec_phase + t) % 32768;
                secs += n;
                if n != 0 {
                    flags |= REGC_UF;
                }
            }
            let got = r.advance(mt);
            tail = got as u64;
            let expected = if pie { n } else { 0 };
            delivered += expected;
            if got as u64 != expected {
                why = Some(format!(
                    "I5 RTC rate={rate} debit returned{got}, expected{expected}"
                ));
            }
        }
        if r.seconds_elapsed() != secs
            || r.irq_fires() != delivered
            || ((rd(&mut r, REG_A) & 0x80) != 0) != (!set && sec_phase >= 32760)
        {
            why = Some("I5 RTC UIP/time/divider coherence".into());
        }
    }
    (
        format!(
            "{}/{}/{}/{}/{}",
            r.seconds_elapsed(),
            r.irq_fires(),
            rd(&mut r, REG_A),
            rd(&mut r, REG_B),
            rd(&mut r, REG_C)
        ),
        why,
        Counts {
            fires: tail,
            ..Counts::default()
        },
    )
}

fn compose(s: &Trace) -> (String, Option<String>, Counts) {
    let mut l = apic();
    let mut p = Pit::new();
    let mut r = Rtc::new();
    let mut io = IoApic::new();
    let reload = [11932, 65536][s.seed % 2];
    let rate = [6, 11][s.seed / 2];
    let per = period(rate).unwrap();
    p.write_mode(0x34);
    p.write_data(0, reload & 255);
    p.write_data(0, reload >> 8);
    reg(&mut r, REG_A, 0x20 | rate);
    reg(&mut r, REG_B, 0x42);
    rte(&mut io, 2, 0x40);
    rte(&mut io, 8, 0x48);
    let mut masked = false;
    let mut now = 0;
    let mut d = 0;
    let mut due = false;
    let mut nmi = false;
    let mut ipi = false;
    let mut pend = [false; 2];
    let mut flags = 0x200;
    let mut mt = 0;
    let mut pt = 0;
    let mut injected = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for &a in &s.steps {
        tally = Counts::default();
        match a {
            0 => {
                now += 1;
                l.tick_at(now);
                if d != 0 && now >= d {
                    d = 0;
                    due = true;
                }
                let pe = p.advance(crate::boot::pit::PIT_TICKS_PER_EXIT);
                let rf = r.advance(RTC_MILLITICKS_PER_EXIT);
                tally.completions = pe as u64 + rf as u64;
                let ep = (pt + 11932) / reload - pt / reload;
                pt += 11932;
                let old = mt / 1000;
                mt += RTC_MILLITICKS_PER_EXIT;
                let er = (mt / 1000) / per - old / per;
                if pe as u64 != ep || rf as u64 != er {
                    why = Some("I5 composed source debit conservation".into());
                }
                for _ in 0..pe {
                    io.assert_line(2);
                }
                for _ in 0..rf {
                    io.assert_line(8);
                }
                if !masked {
                    pend[0] |= ep != 0;
                    pend[1] |= er != 0;
                }
            }
            1 => {
                d = now + 2;
                projection::arm_at(&mut l, d, now);
            }
            2 | 4 => {
                let refused = a == 4;
                let expected = if refused {
                    None
                } else if nmi {
                    Some(2)
                } else if flags == 0 {
                    None
                } else if ipi {
                    Some(0x51)
                } else if due {
                    Some(0xec)
                } else if pend[0] {
                    Some(0x40)
                } else if pend[1] {
                    Some(0x48)
                } else {
                    None
                };
                let got = timer_projection::drain(&mut l, &mut io, flags, false, refused);
                if got != expected {
                    why = Some(format!("I6 arbitration {got:?} != {expected:?}"));
                }
                if let Some(v) = got {
                    match v {
                        2 => nmi = false,
                        0x51 => ipi = false,
                        0xec => due = false,
                        0x40 => pend[0] = false,
                        0x48 => pend[1] = false,
                        _ => why = Some("I6 fabricated producer".into()),
                    }
                }
                tally.fires = u64::from(got.is_some());
                tally.suppressed = u64::from(got.is_none());
                tally.rejects = u64::from(refused);
                injected.push(got);
            }
            3 => flags ^= 0x200,
            5 => {
                l.write(LAPIC_ICR, (1 << 18) | (4 << 8));
                nmi = true;
            }
            6 => {
                l.write(LAPIC_ICR, (1 << 18) | 0x51);
                ipi = true;
            }
            7 => {
                masked = !masked;
                let mask = (masked as u32) << 16;
                rte(&mut io, 2, 0x40 | mask);
                rte(&mut io, 8, 0x48 | mask);
            }
            _ => unreachable!(),
        }
        if l.tsc_deadline() != d || l.state().4 != due {
            why = Some("I1/I2 composed deadline producer conservation".into());
        }
    }
    (
        format!(
            "{:?}/{}/{}/{:?}/{:?}",
            l.state(),
            r.irq_fires(),
            r.seconds_elapsed(),
            io.peek_pending(),
            injected
        ),
        why,
        tally,
    )
}
fn two_cpu(s: &Trace) -> (String, Option<String>, Counts) {
    let mut b = Bus::new();
    for cpu in 0..2 {
        b.local[cpu].enabled = true;
        b.local[cpu].halted = true;
        timer_projection::write(&mut b, cpu, 0x320, (2 << 17) | (0xe0 + cpu as u64));
    }
    let mut d = [0; 2];
    let mut pending = [false; 2];
    let mut isr = [false; 2];
    let mut flags = [0x200; 2];
    let mut shadow = [0; 2];
    let mut now = 0;
    let mut events = vec![];
    let mut why = None;
    let mut tally = Counts::default();
    for &a in &s.steps {
        tally = Counts::default();
        match a {
            0 | 1 => {
                let c = a as usize;
                d[c] = now + 2 + c as u64;
                timer_projection::write(&mut b, c, 0xffff, d[c]);
            }
            2 => {
                now += 1;
                for c in 0..2 {
                    b.local[c].tick_deadline(now);
                    if d[c] != 0 && now >= d[c] {
                        d[c] = 0;
                        pending[c] = true;
                    }
                }
            }
            3 | 4 | 6 => {
                let c = if a == 4 { 1 } else { 0 };
                let expected = if pending[c] && !isr[c] && flags[c] != 0 && shadow[c] == 0 {
                    Some(Event::Fixed(0xe0 + c as u8))
                } else {
                    None
                };
                let got = b.local[c].take(flags[c], shadow[c]);
                if got != expected {
                    why = Some("I4 per-CPU deadline acceptance leak/loss".into());
                }
                if let Some(e) = got {
                    if a == 6 {
                        b.local[c].failed(e);
                        tally.rejects = 1;
                    } else {
                        b.local[c].accepted(e);
                        pending[c] = false;
                        isr[c] = true;
                        tally.fires = 1;
                        events.push((c, e));
                    }
                }
            }
            5 => {
                for c in 0..2 {
                    b.local[c].eoi();
                    isr[c] = false;
                }
            }
            7 => flags[1] ^= 0x200,
            8 => shadow[0] ^= 1,
            9 | 10 => {
                now += 1;
                let c = (a - 9) as usize;
                b.local[c].tick_deadline(now);
                if d[c] != 0 && now >= d[c] {
                    d[c] = 0;
                    pending[c] = true;
                }
            }
            _ => unreachable!(),
        }
        for c in 0..2 {
            let expected = !pending[c] || isr[c] || flags[c] == 0 || shadow[c] != 0;
            let asleep = timer_projection::sleeping(&b, c, flags[c], shadow[c], false).unwrap();
            if asleep != expected || b.local[c].deadline != d[c] {
                why = Some("I4 AP-HLT deadline wake/epoch mismatch".into());
            }
        }
    }
    (format!("{:?}/{events:?}", &b.local[..2]), why, tally)
}

fn defect(s: &Trace) -> (String, Option<String>, Counts) {
    let mut why = None;
    let mut l = apic();
    let mut r = Rtc::new();
    let mut observation = String::new();
    match s.seed {
        0 => {
            l.write(LAPIC_TMICT, 7);
            if l.read(LAPIC_TMCCT) != 0 || l.state().2 != 0 {
                why = Some("F-TMR-1 TSC-deadline count-register semantics".into());
            }
        }
        1 => {
            let mut page = [0u8; 4096];
            for (o, v) in [
                (Lapic::MMIO_SVR, 0x1ffu32),
                (Lapic::MMIO_LVTT, 0xec),
                (Lapic::MMIO_TMICT, 3),
            ] {
                page[o..o + 4].copy_from_slice(&v.to_le_bytes());
            }
            l.mmio_sync(&page);
            if !s.steps.is_empty() {
                page[Lapic::MMIO_TMICT..Lapic::MMIO_TMICT + 4].fill(0);
                l.mmio_sync(&page);
                l.tick_at(0);
                if l.tmcct_value() != 0 || l.due() {
                    why = Some("F-TMR-2 observed MMIO zero failed to stop the count timer".into());
                }
            }
        }
        2 | 3 => {
            let rate = (s.seed - 1) as u8;
            reg(&mut r, REG_A, 0x20 | rate);
            reg(&mut r, REG_B, 0x42);
            for _ in &s.steps {
                let n = r.advance(period(rate).unwrap() * 1000);
                if n != 1 {
                    why = Some("F-TMR-3 RTC rate1/2 periodic expiry missing".into());
                }
            }
        }
        4 => {
            reg(&mut r, REG_A, 0x2f);
            reg(&mut r, REG_B, 0x42);
            r.advance(127000);
            if !s.steps.is_empty() {
                reg(&mut r, REG_A, 0x23);
                let n = r.advance(0);
                if n > 1 {
                    why = Some("F-TMR-4 rate change fabricated a burst without clocks".into());
                }
                if s.steps.len() > 1 && r.advance(1000) != 1 {
                    why = Some("F-TMR-4 divider phase lost across rate change".into());
                }
            }
        }
        5 => {
            reg(&mut r, REG_A, 0x66);
            reg(&mut r, REG_B, 0x42);
            if !s.steps.is_empty() {
                if r.advance(32768000) != 0
                    || r.seconds_elapsed() != 0
                    || rd(&mut r, REG_A) & 0x80 != 0
                {
                    why = Some("F-TMR-5 RTC divider reset did not halt the chain".into());
                }
            }
            if s.steps.len() > 1 {
                reg(&mut r, REG_A, 0x26);
                if r.advance(32000) != 1 {
                    why = Some("F-TMR-5 reset release periodic interval".into());
                }
            }
            if s.steps.len() > 2 {
                r.advance(16344000);
                if r.seconds_elapsed() != 0 || rd(&mut r, REG_A) & 0x80 == 0 {
                    why =
                        Some("F-TMR-5 reset release UIP precedes first half-second update".into());
                }
                r.advance(8000);
                if r.seconds_elapsed() != 1 {
                    why = Some("F-TMR-5 reset release first calendar half-second".into());
                }
            }
        }
        6 => {
            projection::arm_at(&mut l, 2, u64::MAX);
            if !l.due() || l.tsc_deadline() != 0 {
                why = Some("F-TMR-8 past arm missed eligibility before clock wrap".into());
            }
            if !s.steps.is_empty() {
                l.tick_at(0);
                if !l.due() {
                    why = Some("F-TMR-8 past arm lost across wrap".into());
                }
            }
        }
        _ => unreachable!(),
    }
    observation.push_str(&format!(
        "{:?}/{}/{}/{}",
        l.state(),
        l.read(LAPIC_TMCCT),
        r.irq_fires(),
        r.seconds_elapsed()
    ));
    result(observation, why)
}
fn kernels(s: &Trace) -> (String, Option<String>, Counts) {
    if s.seed == 0 {
        let mut b = Bus::new();
        b.local[0].enabled = true;
        timer_projection::write(&mut b, 0, 0x320, (2 << 17) | 0xec);
        if !s.steps.is_empty() {
            timer_projection::write(&mut b, 0, 0x380, 7);
        }
        if s.steps.len() > 1 {
            timer_projection::write(&mut b, 0, 0x320, 0xec);
            b.local[0].tick_deadline(0);
        }
        let why = (s.steps.len() > 1 && b.local[0].peek(0x200, 0).is_some()).then(|| {
            "F-TMR-6 kernel TMICT accepted in deadline mode then fired in count mode".into()
        });
        result(format!("{:?}", b.local[0]), why)
    } else {
        projection::kernel_facade(true);
        door_bound::reset();
        let mut l = apic();
        projection::arm_at(&mut l, 1, 0);
        l.tick_at(1);
        if !s.steps.is_empty() {
            projection::lapic_drain(&mut l, 0x200, false, false);
        }
        let other = if s.steps.len() > 1 {
            door_bound::enter(1, 0x200)
        } else {
            None
        };
        let why = other
            .is_some()
            .then(|| "F-TMR-7 BSP deadline delivered on AP via VM-wide broadcast door".into());
        let observed = door_bound::snapshot();
        projection::kernel_facade(false);
        result(observed, why)
    }
}
fn spec(s: &Trace) -> (String, Option<String>, Counts) {
    let mut l = apic();
    let mut why = None;
    match s.seed {
        0 => {
            projection::arm_at(&mut l, 10, 0);
            if !s.steps.is_empty() {
                projection::arm_at(&mut l, 20, 0);
                if l.tsc_fires() == 0 {
                    why=Some("SPEC-I2: hardware permits overwrite before expiry; original always-fires-before-rearm false".into());
                }
            }
        }
        1 => {
            projection::arm_at(&mut l, 2, 0);
            if !s.steps.is_empty() {
                l.tick_at(u64::MAX - 1);
                if l.due() {
                    why=Some("SPEC-I3: small raw unsigned deadline is already past, not a post-wrap epoch".into());
                }
            }
        }
        2 => {
            let mut other = apic();
            projection::arm_at(&mut other, 1, 0);
            other.tick_at(1);
            other.write(LAPIC_TSCD_MSR, 0);
            l.write(LAPIC_TSCD_MSR, 0);
            if !s.steps.is_empty() {
                let a = projection::lapic_drain(&mut l, 0x200, false, false);
                let b = projection::lapic_drain(&mut other, 0x200, false, false);
                if a != b {
                    why = Some(
                        "SPEC-I6: identical armed-set/advance omits accepted pending state".into(),
                    );
                }
            }
        }
        _ => unreachable!(),
    }
    result(format!("{:?}/{}", l.state(), l.tsc_deadline()), why)
}
fn prior(s: &Trace) -> (String, Option<String>, Counts) {
    let mut why = None;
    let mut l = Lapic::new();
    l.write(LAPIC_SVR, 0x1ff);
    l.write(LAPIC_LVTT, (1 << 17) | 0xec);
    l.write(LAPIC_DCR, 0xb);
    l.write(LAPIC_TMICT, 3);
    let mut p = Pit2::new();
    p.write_mode(0x34);
    p.tick();
    if p.irq0_due() {
        why = Some("prior rev9 armed-zero phantom reproduced".into());
    }
    for _ in &s.steps {
        l.tick_at(0);
        if !l.due() || l.tmcct_value() == 0 || l.tmcct_value() > 3 {
            why = Some("prior rev6 correct-DCR due-after-debit violated".into());
        }
        l.take_due();
        l.write(LAPIC_BASE_MSR, 0);
        l.tick_at(0);
        if l.due() {
            why = Some("prior rev11 APIC-base gating violated".into());
        }
        l.write(LAPIC_BASE_MSR, 1 << 11);
    }
    result(format!("{:?}/{:?}", l.state(), p.state()), why)
}

fn pacing(s: &Trace) -> (String, Option<String>, Counts) {
    let mut l = apic();
    let mut why = None;
    let mut tally = Counts::default();
    for i in 0..s.steps.len() {
        let before = l.tsc_fires();
        let previous = (i * 3) as u64;
        let target = previous + 3;
        projection::arm_at(&mut l, target, previous);
        l.tick_at(target - 1);
        if l.due() || l.tsc_deadline() != target {
            why = Some("I1 HZ arm reanchored before absolute expiry".into());
        }
        l.tick_at(target);
        let got = projection::lapic_drain(&mut l, 0x200, false, false);
        if got != Some(0xec) || l.tsc_fires() != (i + 1) as u64 || l.deadline_armed() {
            why = Some("I2 HZ consecutive absolute arm lost/duplicated".into());
        }
        tally.fires = u64::from(got.is_some());
        tally.completions = l.tsc_fires() - before;
    }
    (format!("{:?}/{}", l.state(), l.tsc_fires()), why, tally)
}

pub fn run(pre: bool) {
    for (seed, name, depth) in [
        (0, "F-TMR-1 count registers", 1),
        (1, "F-TMR-2 MMIO zero stop", 1),
        (2, "F-TMR-3 RTC RS1", 2),
        (3, "F-TMR-3 RTC RS2", 2),
        (4, "F-TMR-4 RTC rate phase", 2),
        (5, "F-TMR-5 RTC divider reset", 3),
        (6, "F-TMR-8 past deadline arm", 1),
    ] {
        prefixes(name, 1, 1, depth, |s| {
            let mut t = s.clone();
            t.seed = seed;
            defect(&t)
        })
        .print(name);
    }
    for (seed, name) in [
        (0, "F-TMR-6 kernel count mode"),
        (1, "F-TMR-7 timer recipient"),
    ] {
        prefixes(name, 1, 1, 2, |s| {
            let mut t = s.clone();
            t.seed = seed;
            kernels(&t)
        })
        .print(name);
    }
    for (seed, name) in [
        (0, "SPEC I2 overwrite"),
        (1, "SPEC I3 unsigned wrap"),
        (2, "SPEC I6 omitted pending"),
    ] {
        prefixes(name, 1, 1, 1, |s| {
            let mut t = s.clone();
            t.seed = seed;
            spec(&t)
        })
        .print(name);
    }
    if pre {
        return;
    }
    for (name, seeds, actions, depth, execute) in [
        ("TMR deadline windows", 4, 8, 5, deadline as fn(&Trace) -> _),
        ("TMR PIT debit", 16, 5, 4, pit_trace),
        ("TMR RTC divider UIP", 64, 6, 4, rtc_trace),
        ("TMR source door composition", 4, 8, 4, compose),
        ("TMR two-vCPU deadlines HLT", 1, 11, 5, two_cpu),
        ("TMR prior findings corrected DCR", 1, 1, 3, prior),
        ("TMR HZ absolute pacing", 1, 1, 8, pacing),
    ] {
        prefixes(name, seeds, actions, depth, execute).print(name);
    }
}
