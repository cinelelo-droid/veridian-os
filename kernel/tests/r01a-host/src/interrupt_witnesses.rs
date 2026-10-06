//! Shortest production witnesses, shared by the baseline and fixed trees.
use super::{bfs, boot};
use bfs::Counts;
use boot::{consumer::*, ioapic_guest::*, pit::Pit};

pub fn rte(io: &mut IoApic, pin: u8, value: u32) {
    io.mmio_write(IOREGSEL_OFF, u64::from(REG_RED_LO + 2 * pin), 4);
    io.mmio_write(IOWIN_OFF, u64::from(value), 4);
}

pub fn run() -> Vec<Counts> {
    let mut results = Vec::new();
    for case in 0..5 {
        let name = [
            "F-IRQ-1 masked countdown",
            "F-IRQ-2 accepted vector",
            "F-IRQ-3 PIT rate OUT",
            "F-IRQ-4 level mask cycle",
            "F-IRQ-5 divide selector",
        ][case];
        let c = bfs::graph(
            name,
            0u8,
            |s| s.to_string(),
            |phase| {
                if *phase == 2 {
                    return Vec::new();
                }
                let mut lapic = Lapic::new();
                let mut io = IoApic::new();
                let mut pit = Pit::new();
                let mut why = None;
                match case {
                    0 => {
                        lapic.write(LAPIC_SVR, 0x1ff);
                        lapic.write(LAPIC_LVTT, 0x40 | (1 << 17) | (1 << 16));
                        lapic.write(LAPIC_DCR, 0xb);
                        lapic.write(LAPIC_TMICT, 3);
                    }
                    1 => {
                        rte(&mut io, 2, 0x40);
                        io.assert_line(2);
                    }
                    2 => {
                        pit.write_mode(0x34);
                        pit.write_data(0, 4);
                        pit.write_data(0, 0);
                        if !pit.out(0) {
                            why = Some("mode2 loaded OUT must begin high".into());
                        }
                    }
                    3 => {
                        rte(&mut io, 4, 0x51 | (1 << 15));
                        io.assert_line(4);
                        io.take_pending();
                    }
                    _ => {
                        lapic.write(LAPIC_SVR, 0x1ff);
                        lapic.write(LAPIC_LVTT, 0x40);
                        lapic.write(LAPIC_DCR, 0xb);
                        lapic.write(LAPIC_TMICT, LAPIC_TICKS_PER_EXIT + 3);
                    }
                }
                let action = match (case, *phase) {
                    (0, 0) => "arm periodic count=3 masked divisor=1",
                    (0, _) => {
                        lapic.tick();
                        if lapic.tmcct_value() != 3 - (LAPIC_TICKS_PER_EXIT % 3) as u32 {
                            why = Some("masked counter did not advance".into());
                        }
                        "service timer quantum; masked count must retain elapsed residue"
                    }
                    (1, 0) => "accept pin2 vector=0x40",
                    (1, _) => {
                        rte(&mut io, 2, 0x51);
                        if io.take_pending() != Some((2, 0x40)) {
                            why = Some("accepted vector retargeted by RTE rewrite".into());
                        }
                        "rewrite RTE vector=0x51; commit previously accepted vector"
                    }
                    (2, 0) => "program PIT channel0 mode2 reload=4",
                    (2, _) => {
                        pit.advance(3);
                        let low = !pit.out(0);
                        let edges = pit.advance(1);
                        if !low || !pit.out(0) || edges != 1 {
                            why = Some(
                                "mode2 OUT is not a one-clock low pulse followed by rising edge"
                                    .into(),
                            );
                        }
                        "advance to count1 then period boundary; OUT must rise once"
                    }
                    (3, 0) => "accept and commit level pin4 vector=0x51; remote IRR remains set",
                    (3, _) => {
                        rte(&mut io, 4, 0x51 | (1 << 15) | (1 << 16));
                        io.assert_line(4);
                        rte(&mut io, 4, 0x51 | (1 << 15));
                        if io.peek_pending().is_some() {
                            why = Some("level mask/assert/unmask duplicated an in-flight token without EOI".into());
                        }
                        "mask/assert/unmask without EOI; no second pending token is permitted"
                    }
                    (4, 0) => "arm oneshot count=2500003 DCR=0xb (divide-by-1)",
                    _ => {
                        lapic.tick();
                        if lapic.tmcct_value() != 3 {
                            why = Some(
                                "DCR selected reserved bit2 instead of architectural bit3".into(),
                            );
                        }
                        "service one timer quantum; remaining count must be 3"
                    }
                };
                vec![(action.into(), *phase + 1, why, Counts::default())]
            },
            |s| *s == 2,
        );
        c.print(name);
        results.push(c);
    }
    let name = "F-IRQ-5 complete divide decode";
    let c = bfs::graph(
        name,
        (16u8, 0u8),
        |s| format!("{s:?}"),
        |s| {
            if s.1 == 2 {
                return vec![];
            }
            let raw: Vec<_> = if s.0 == 16 {
                (0..16).collect()
            } else {
                vec![s.0]
            };
            raw.into_iter()
                .map(|raw| {
                    let mut lapic = Lapic::new();
                    lapic.write(LAPIC_LVTT, 0x40);
                    lapic.write(LAPIC_DCR, u64::from(raw));
                    lapic.write(LAPIC_TMICT, LAPIC_TICKS_PER_EXIT + 3);
                    let mut why = None;
                    if s.1 == 1 {
                        lapic.tick();
                        let selector = ((raw & 8) >> 1) | (raw & 3);
                        let divisor = [2, 4, 8, 16, 32, 64, 128, 1][selector as usize];
                        let expected = LAPIC_TICKS_PER_EXIT + 3 - LAPIC_TICKS_PER_EXIT / divisor;
                        if u64::from(lapic.tmcct_value()) != expected {
                            why = Some(
                                "DCR architectural decode mismatch (including ignored bit2)".into(),
                            );
                        }
                    }
                    (
                        format!("DCR raw={raw:#x} phase={} production write/tick", s.1),
                        (raw, s.1 + 1),
                        why,
                        Counts::default(),
                    )
                })
                .collect()
        },
        |s| s.1 == 2,
    );
    c.print(name);
    results.push(c);
    results
}
