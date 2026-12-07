//! CFGSPACE composition: exact production methods, shared prefix BFS.
//! Keys retain the entire seed/input prefix. Snapshots retain all model
//! state, ordered results, and RAM bytes; no probabilistic state merging.
#[cfg(not(cfgspace_fidelity))]
use crate::BoundRegion as Region;
#[cfg(cfgspace_fidelity)]
use crate::virtio::pci::BarRegion as Region;
use crate::{
    bfs::Counts,
    carrier,
    products::{Trace, prefixes},
    pt::{
        self,
        barmirror::{Aperture, BarMirror},
        cfgshadow::*,
    },
    virtio::{self, guestmem::GuestMem, pci::*},
};
use std::collections::BTreeMap;

fn require(ok: bool, why: &mut Option<String>, msg: impl Into<String>) {
    if !ok && why.is_none() {
        *why = Some(msg.into());
    }
}
fn printed(
    name: &str,
    seeds: usize,
    actions: u8,
    depth: usize,
    execute: impl Fn(&Trace) -> (String, Option<String>, Counts),
) {
    prefixes(name, seeds, actions, depth, execute).print(name);
}
fn image<const N: usize>(d: &VirtioPciDevice<N>) -> Vec<u8> {
    (0..256).map(|i| d.cfg_read(i, 1).unwrap() as u8).collect()
}
fn cap_check<const N: usize>(d: &VirtioPciDevice<N>, expected: usize) -> Option<String> {
    let mut at = d.cfg_read(0x34, 1).unwrap() as usize;
    let mut seen = vec![];
    while at != 0 {
        if at < 0x40 || at % 4 != 0 || at + 4 > 256 || seen.contains(&at) || seen.len() >= expected
        {
            return Some(format!("I3 invalid/cyclic cap pointer={at:x}"));
        }
        seen.push(at);
        let id = d.cfg_read(at as u16, 1).unwrap();
        let len = if id == 17 {
            12
        } else {
            d.cfg_read((at + 2) as u16, 1).unwrap() as usize
        };
        if at + len > 256 {
            return Some("I3 cap leaves config window".into());
        }
        if id == 17 {
            for off in [4, 8] {
                let f = d.cfg_read((at + off) as u16, 4).unwrap();
                if f & 7 != 3
                    || (f & !7) as usize + if off == 4 { (N + 1) * 16 } else { 8 } > 0x1000
                {
                    return Some("I3 MSI-X BIR/table/PBA disagrees with claimed BAR3".into());
                }
            }
        } else {
            let bir = d.cfg_read((at + 4) as u16, 1).unwrap();
            let off = d.cfg_read((at + 8) as u16, 4).unwrap();
            let length = d.cfg_read((at + 12) as u16, 4).unwrap();
            let extent = if bir == 0 {
                256
            } else if bir == 1 {
                (N as u32 * 4096).next_power_of_two()
            } else {
                0
            };
            if length == 0 || off.checked_add(length).is_none_or(|end| end > extent) {
                return Some("I3 vendor region outside declared BAR".into());
            }
        }
        at = d.cfg_read((at + 1) as u16, 1).unwrap() as usize;
    }
    (seen.len() != expected).then(|| "I3 capability count/termination mismatch".into())
}
fn headers(s: &Trace) -> (String, Option<String>, Counts) {
    let dc = if s.seed == 2 { &[][..] } else { &[0u8; 12][..] };
    let id = [0x1042, 0x1041, 0x1044, 0x1043][s.seed];
    let class = [0x010000, 0x020000, 0xff0000, 0x078000][s.seed];
    let mut d = VirtioPciDevice::<2>::new(id, class, dc, 0, 8, 0x10000);
    let constant = image(&d);
    let mut outcomes = vec![];
    let mut why = cap_check(&d, if dc.is_empty() { 4 } else { 5 });
    let mut count = Counts::default();
    for (i, &a) in s.steps.iter().enumerate() {
        let (off, size) = [(0, 4), (8, 4), (0xe, 1), (0x34, 1), (0x40, 4), (0xfc, 4)][a as usize];
        outcomes.push(format!("{:?}", d.cfg_write(off, size, u32::MAX)));
        let got = image(&d);
        for at in 0..256 {
            if at != 0x43 {
                require(
                    got[at] == constant[at],
                    &mut why,
                    format!("I2 RO byte mutated at {at:x}"),
                );
            }
        }
        require(
            d.cfg_read(0, 4).unwrap() == ((id as u32) << 16) | 0x1af4,
            &mut why,
            "I1 header identity",
        );
        require(
            d.cfg_read(8, 4).unwrap() == (class << 8) | 1,
            &mut why,
            "I1 class/revision",
        );
        require(
            d.cfg_read(0xe, 1).unwrap() == 0 && d.cfg_read(0xfc, 4).unwrap() == 0,
            &mut why,
            "I1 header/hole bound",
        );
        require(
            cap_check(&d, if dc.is_empty() { 4 } else { 5 }).is_none(),
            &mut why,
            "I3 caps changed by RO writes",
        );
        if i + 1 == s.steps.len() {
            count.completions = 1;
        }
    }
    (format!("{d:?}/{outcomes:?}"), why, count)
}
fn bar_trace<const N: usize>(s: &Trace) -> (String, Option<String>, Counts) {
    let mut d = VirtioPciDevice::<N>::new(0x1042, 0x010000, &[0; 12], 0, 8, 0x10000);
    let lens = [256, (N as u32 * 4096).next_power_of_two(), 0, 4096, 0, 0];
    let flags = [1, 4, 0, 0, 0, 0];
    let writable = [0xff00, !(lens[1] - 1), u32::MAX, 0xfffff000, 0, 0];
    let probe_values = [0xffffff01, !(lens[1] - 1) | 4, u32::MAX, 0xfffff000, 0, 0];
    let mut committed = flags;
    let mut probe = [false; 6];
    let initial = if s.seed / 10 == 0 { 0 } else { 0x9000 };
    for bar in [0, 1, 3] {
        d.cfg_write((0x10 + bar * 4) as u16, 4, initial).unwrap();
        committed[bar] = (initial & writable[bar]) | flags[bar];
    }
    let saved = committed;
    let target = s.seed % 5;
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (i, &a) in s.steps.iter().enumerate() {
        let base = 0x10 + target * 4;
        let (off, size, value) = match a {
            0 => (base, 4, u32::MAX),
            1 => (base, 1, 0xff),
            2 => (base + 1, 1, 0xab),
            3 => (base + 2, 2, 0x9000),
            4 => (base, 4, if target == 2 { 1 } else { 0x804123 }),
            5 => (base, 4, saved[target]),
            6 => (
                base,
                4,
                if target == 2 {
                    0xffff_fffe
                } else {
                    0xffff_f000
                },
            ),
            _ => (0xfc, 4, 0x55aa),
        };
        outcomes.push(format!("{:?}", d.cfg_write(off as u16, size, value)));
        if a < 7 && target < 4 {
            let addr = if target == 0 {
                !3
            } else if target == 2 {
                u32::MAX
            } else {
                !15
            };
            if size == 4 && value & addr == addr {
                probe[target] = true;
            } else {
                probe[target] = false;
                let mut lanes = committed[target].to_le_bytes();
                lanes[off - base..off - base + size as usize]
                    .copy_from_slice(&value.to_le_bytes()[..size as usize]);
                committed[target] = (u32::from_le_bytes(lanes) & writable[target]) | flags[target];
            }
        }
        for bar in 0..6 {
            let want = if probe[bar] {
                probe_values[bar]
            } else {
                committed[bar]
            };
            let got = d.cfg_read((0x10 + bar * 4) as u16, 4).unwrap();
            require(
                got == want,
                &mut why,
                format!(
                    "I1/I2 BAR{bar}: read={got:#x} expected={want:#x}; target={target} action={a}"
                ),
            );
            for lane in 0..4 {
                require(
                    d.cfg_read((0x10 + bar * 4 + lane) as u16, 1).unwrap()
                        == u32::from(want.to_le_bytes()[lane]),
                    &mut why,
                    "I2 byte/dword read disagreement",
                );
            }
        }
        require(
            d.bar_base(1) == ((committed[2] as u64) << 32) | u64::from(committed[1] & writable[1]),
            &mut why,
            "I1 64-bit region base/pair consumption",
        );
        require(
            d.bar_base(0) == u64::from(committed[0] & 0xff00)
                && d.bar_base(3) == u64::from(committed[3] & !0xfff),
            &mut why,
            "I1 probe-lookalike or partial write left stale region",
        );
        require(
            d.bar_base(2) == 0 && d.bar_base(4) == 0,
            &mut why,
            "I1 high/absent slot claims a region",
        );
        if i + 1 == s.steps.len() {
            tally.completions = 1;
        }
    }
    (format!("{d:?}/{outcomes:?}"), why, tally)
}
fn sizing(s: &Trace) -> (String, Option<String>, Counts) {
    let mut d = VirtioPciDevice::<2>::new(0x1041, 0x020000, &[0; 12], 0, 8, 0x10000);
    let bar = [0, 1, 3][s.seed % 3];
    let off = (0x10 + 4 * bar) as u16;
    let saved = d.cfg_read(off, 4).unwrap();
    let mut why = None;
    let mut tally = Counts::default();
    let mut outcomes = vec![];
    let len = [256, 8192, 4096][s.seed % 3];
    let base = if s.seed / 3 == 0 {
        0x8000
    } else if bar == 0 {
        0xf000
    } else {
        0xffff_e000
    };
    for (phase, _) in s.steps.iter().enumerate() {
        match phase {
            0 => {
                d.cfg_write(off, 4, u32::MAX).unwrap();
            }
            1 => {
                if bar == 1 {
                    d.cfg_write(off + 4, 4, u32::MAX).unwrap();
                }
            }
            2 => {
                let low = d.cfg_read(off, 4).unwrap();
                let address = if bar == 0 { low & !3 } else { low & !15 };
                require(
                    address.wrapping_neg() == len,
                    &mut why,
                    "I1 sizing mask declares wrong extent",
                );
                if bar == 1 {
                    require(
                        d.cfg_read(off + 4, 4).unwrap() == u32::MAX,
                        &mut why,
                        "I1 missing high mask",
                    );
                }
            }
            3 => {
                d.cfg_write(off, 4, saved).unwrap();
            }
            4 => {
                if bar == 1 {
                    d.cfg_write(off + 4, 4, 0).unwrap();
                }
            }
            5 => {
                d.cfg_write(off, 4, base).unwrap();
            }
            6 => {
                require(
                    d.bar_base(bar) == u64::from(base),
                    &mut why,
                    "I1 second commit resurrected probe",
                );
                require(
                    d.cfg_read(off, 4).unwrap() == base | saved,
                    &mut why,
                    "I2 restore/commit mask leak",
                );
                tally.completions = 1;
            }
            _ => unreachable!(),
        }
        outcomes.push(format!("phase={phase}:{}", d.cfg_read(off, 4).unwrap()));
    }
    (format!("{d:?}/{outcomes:?}"), why, tally)
}
fn table(s: &Trace) -> (String, Option<String>, Counts) {
    let mut bytes = vec![0u8; 0x7000];
    let mut expected = bytes.clone();
    let mut d = VirtioPciDevice::<2>::new(0x1041, 0x020000, &[0; 12], 0, 8, bytes.len() as u64);
    let assigned = s.seed == 1;
    let base = if assigned { 0x4000 } else { 0 };
    d.cfg_write(0x1c, 4, base).unwrap();
    // PCI_COMMAND.MEM + BUS_MASTER: MSI-X delivery is a posted DMA
    // write, so production (virtio/pci.rs msix_decide) requires BME.
    d.cfg_write(4, 2, 2 | 4).unwrap();
    d.cfg_write(0x42, 2, 0x8000).unwrap();
    let mut enabled = true;
    let mut mem_enabled = true;
    let mut function_mask = false;
    let mut why = None;
    let mut outcomes = vec![];
    let mut tally = Counts::default();
    for (index, &a) in s.steps.iter().enumerate() {
        if a < 3 {
            let at = base as usize + a as usize * 16;
            // CPU writes go directly to the RAM-backed table, as in the
            // carrier. Compare every byte, including neighboring entries.
            let addr = 0xfee00000u64 + (u64::from(a) << 12);
            let data = 0x40 + u32::from(a);
            let mut mem = GuestMem::new(&mut bytes);
            mem.write_obj_unaligned(at as u64, addr).unwrap();
            mem.write_obj_unaligned(at as u64 + 8, data).unwrap();
            expected[at..at + 8].copy_from_slice(&addr.to_le_bytes());
            expected[at + 8..at + 12].copy_from_slice(&data.to_le_bytes());
        } else if a == 3 {
            let at = base as usize + 12;
            let v = u32::from_le_bytes(expected[at..at + 4].try_into().unwrap()) ^ 1;
            GuestMem::new(&mut bytes)
                .write_obj_unaligned(at as u64, v)
                .unwrap();
            expected[at..at + 4].copy_from_slice(&v.to_le_bytes());
        } else if a == 4 {
            function_mask = !function_mask;
            d.cfg_write(0x43, 1, if function_mask { 0xc0 } else { 0x80 })
                .unwrap();
        } else if a == 5 {
            mem_enabled = !mem_enabled;
            // Keep BME set whenever MEM decode is on, matching the
            // delivery gate modeled by `want` below.
            d.cfg_write(4, 2, if mem_enabled { 2 | 4 } else { 0 }).unwrap();
        } else if a == 6 {
            let vector = (index % 3) as u16;
            let at = base as usize + vector as usize * 16;
            let ctrl = u32::from_le_bytes(expected[at + 12..at + 16].try_into().unwrap());
            let want = if !enabled || !mem_enabled || !assigned {
                InjectDecision::Disabled
            } else if function_mask || ctrl & 1 != 0 {
                expected[base as usize + 0x800] |= 1 << vector;
                InjectDecision::Masked
            } else {
                InjectDecision::Inject {
                    addr: u64::from_le_bytes(expected[at..at + 8].try_into().unwrap()),
                    data: u32::from_le_bytes(expected[at + 8..at + 12].try_into().unwrap()),
                }
            };
            let got = d.msix_decide(&mut GuestMem::new(&mut bytes), vector);
            require(
                got == Ok(want),
                &mut why,
                format!("I4 mask/PBA/delivery decision {got:?} != {want:?}"),
            );
            outcomes.push(format!("{got:?}"));
            if index + 1 == s.steps.len() {
                tally.suppressed = u64::from(want == InjectDecision::Masked);
                tally.fires = u64::from(matches!(want, InjectDecision::Inject { .. }));
            }
        } else {
            let got = d.msix_table_entry(&GuestMem::new(&mut bytes), 3);
            require(
                got.is_err(),
                &mut why,
                "I4 direct table index aliases entry outside declared count",
            );
            outcomes.push(format!("{got:?}"));
            if index + 1 == s.steps.len() {
                tally.rejects = 1;
            }
        }
        require(
            bytes == expected,
            &mut why,
            "I4 write/index/masking mutated neighboring table or PBA bytes",
        );
        if assigned {
            for v in 0..3 {
                let at = base as usize + v * 16;
                let got = d
                    .msix_table_entry(&GuestMem::new(&mut bytes), v as u16)
                    .unwrap();
                let want = (
                    u64::from_le_bytes(expected[at..at + 8].try_into().unwrap()),
                    u32::from_le_bytes(expected[at + 8..at + 12].try_into().unwrap()),
                    u32::from_le_bytes(expected[at + 12..at + 16].try_into().unwrap()),
                );
                require(got == want, &mut why, "I4 vector write lost while masked");
            }
        }
    }
    (format!("{d:?}/{bytes:?}/{outcomes:?}"), why, tally)
}

#[derive(Debug)]
struct Door {
    cfg: [u8; 256],
    maps: BTreeMap<u64, u64>,
    events: Vec<String>,
    fail: bool,
}
impl pt::PtDoor for Door {
    fn device_cfg_read(&mut self, o: u16) -> Result<u32, u64> {
        Ok(u32::from_le_bytes(
            self.cfg[o as usize..o as usize + 4].try_into().unwrap(),
        ))
    }
    fn device_cfg_write_command(&mut self, v: u16) -> Result<(), u64> {
        self.events.push(format!("command:{v}"));
        if self.fail { Err(3) } else { Ok(()) }
    }
    fn device_cfg_write_msix_mc(&mut self, o: u16, v: u32) -> Result<(), u64> {
        self.events.push(format!("msix:{o}:{v}"));
        if self.fail { Err(3) } else { Ok(()) }
    }
    fn gmem_map_iomem(&mut self, c: u64, g: u64, _: u64) -> Result<(), u64> {
        self.events.push(format!("map:{g:x}:{c}"));
        if self.maps.contains_key(&g) {
            Err(1)
        } else {
            self.maps.insert(g, c);
            Ok(())
        }
    }
    fn gmem_unmap(&mut self, g: u64) -> Result<(), u64> {
        self.events.push(format!("unmap:{g:x}"));
        self.maps.remove(&g).map(|_| ()).ok_or(1)
    }
    fn interrupt_msi_bind(&mut self, _: u64, _: u64, _: u64, _: u64) -> Result<(u32, u32), u64> {
        unreachable!()
    }
    fn dma_domain_create(&mut self, _: u64) -> Result<u64, u64> {
        unreachable!()
    }
    fn dma_map(&mut self, _: u64, _: u64, _: u64, _: u64, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn dma_unmap(&mut self, _: u64, _: u64, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn dma_attach(&mut self, _: u64, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn dma_detach(&mut self, _: u64, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn dma_quiesce(&mut self, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn interrupt_bind(&mut self, _: u64, _: u64, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn irq_ack(&mut self, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn vm_inject(&mut self, _: u8) -> Result<(), u64> {
        unreachable!()
    }
    fn frame_free(&mut self, _: u64) -> Result<(), u64> {
        unreachable!()
    }
    fn anchor_revoke(&mut self, _: u64) -> Result<(), u64> {
        unreachable!()
    }
}
fn door() -> Door {
    let mut cfg = [0u8; 256];
    cfg[0..4].copy_from_slice(&0x100e8086u32.to_le_bytes());
    cfg[6] = 0x10;
    Door {
        cfg,
        maps: BTreeMap::new(),
        events: vec![],
        fail: false,
    }
}
fn shadow_image(d: &CfgShadow) -> Vec<u8> {
    (0..256).map(|i| d.read(i, 1).unwrap() as u8).collect()
}
fn pt_trace(s: &Trace) -> (String, Option<String>, Counts) {
    let mut door = door();
    let len = [4096, 8192, 16384][s.seed % 3];
    let kind = s.seed / 3;
    let bar = if kind == 2 { 6 } else { 0 };
    let off = if kind == 2 { 0x30 } else { 0x10 };
    let raw = 0x100000
        | if kind == 1 {
            12
        } else if kind == 2 {
            1
        } else {
            0
        };
    door.cfg[off..off + 4].copy_from_slice(&(raw as u32).to_le_bytes());
    if kind == 1 {
        door.cfg[off + 4..off + 8].copy_from_slice(&1u32.to_le_bytes());
    }
    let mut lengths = [0; 7];
    lengths[bar] = len;
    let mut d = CfgShadow::build(&mut door, lengths).unwrap();
    let phys = d.bar_base(bar);
    let saved = d.read(off as u16, 4).unwrap();
    let windows = [pt::ClaimedWindow {
        phys_base: phys,
        len: u64::from(len),
        cap_slot: 100,
        chunk_count: (len / 4096) as u16,
    }];
    let mut mirror = BarMirror::new(&d, &windows);
    let mut committed = [saved, if kind == 1 { 1 } else { 0 }];
    let mut probes = [false; 2];
    let mut why = None;
    let mut results = vec![];
    let mut tally = Counts::default();
    let ap = Aperture {
        lo: 4096,
        hi: u64::MAX - 0x10000,
    };
    for (i, &a) in s.steps.iter().enumerate() {
        let (at, value) = match a {
            0 => (off, u32::MAX),
            1 => (off, saved),
            2 => (off, 0x804123),
            3 => (if kind == 1 { off + 4 } else { 0x38 }, u32::MAX),
            4 => (if kind == 1 { off + 4 } else { 0x38 }, 0),
            _ => (off, 0xffffc000),
        };
        let r = d.write(&mut door, at as u16, 4, value);
        results.push(format!("{r:?}"));
        if at == off || kind == 1 && at == off + 4 {
            let half = usize::from(at != off);
            let address = if half == 1 {
                u32::MAX
            } else if kind == 2 {
                !0x7ff
            } else {
                !15
            };
            if value & address == address {
                probes[half] = true;
            } else {
                probes[half] = false;
                committed[half] = if half == 1 {
                    value
                } else {
                    (value & !(len - 1)) | if kind == 2 { value & 1 } else { saved & 15 }
                };
            }
        }
        for half in 0..if kind == 1 { 2 } else { 1 } {
            let want = if probes[half] {
                if half == 1 {
                    u32::MAX
                } else {
                    !(len - 1)
                        | if kind == 2 {
                            committed[0] & 1
                        } else {
                            saved & 15
                        }
                }
            } else {
                committed[half]
            };
            require(
                d.read((off + half * 4) as u16, 4).unwrap() == want,
                &mut why,
                format!("I1/I2 PT per-dword sizing/readback kind={kind} half={half}"),
            );
        }
        if let Ok(WriteVerdict::BarProgram { bar: got, base }) = r {
            let expected = ((committed[1] as u64) << 32) | u64::from(committed[0] & !(len - 1));
            require(
                got as usize == bar && base == expected,
                &mut why,
                "I1 PT unaligned programmed region",
            );
            let result = mirror.program(&mut door, bar, base, ap);
            require(
                result.is_ok(),
                &mut why,
                format!("I1 claimed region refused after sound BAR commit: {result:?}"),
            );
            require(
                door.maps.len() == (len / 4096) as usize,
                &mut why,
                "I1 mirror extent differs from sizing mask",
            );
            for page in 0..len / 4096 {
                require(
                    door.maps.get(&(base + u64::from(page) * 4096))
                        == Some(&(100 + u64::from(page))),
                    &mut why,
                    "I1 region routes into wrong claimed chunk",
                );
            }
            if i + 1 == s.steps.len() {
                tally.completions = 1;
            }
        }
    }
    {
        #[cfg(cfgspace_fidelity)]
        let snap = format!("{d:?}/{mirror:?}");
        #[cfg(not(cfgspace_fidelity))]
        let snap = format!(
            "{:?}/{:?}",
            shadow_image(&d),
            (0..7).map(|i| d.bar_base(i)).collect::<Vec<_>>()
        );
        (format!("{snap}/{door:?}/{results:?}"), why, tally)
    }
}
fn pt_caps(s: &Trace) -> (String, Option<String>, Counts) {
    let mut door = door();
    door.cfg[0x34] = 0x40;
    door.cfg[0x40] = 9;
    door.cfg[0x42] = 4;
    match s.seed {
        0 => {}
        1 => door.cfg[0x41] = 0x40,
        2 => {
            door.cfg[0x41] = 0x44;
            door.cfg[0x44] = 9;
            door.cfg[0x46] = 4;
            door.cfg[0x45] = 0x40;
        }
        3 => door.cfg[0x41] = 0x43,
        4 => door.cfg[0x41] = 0x3c,
        5 => {
            door.cfg[0x41] = 0xfc;
            door.cfg[0xfc] = 17;
        }
        6 => {
            for i in 0..17 {
                let at = 0x40 + i * 4;
                door.cfg[at] = 9;
                door.cfg[at + 2] = 4;
                door.cfg[at + 1] = if i == 16 { 0 } else { (at + 4) as u8 };
            }
        }
        _ => door.cfg[6] = 0,
    }
    let d = CfgShadow::build(&mut door, [0; 7]).unwrap();
    let mut why = None;
    let mut visited = vec![];
    let mut ptr = d.read(0x34, 1).unwrap() as usize;
    while ptr != 0 {
        if ptr < 0x40
            || ptr % 4 != 0
            || ptr + 4 > 256
            || visited.contains(&ptr)
            || visited.len() >= d.capabilities().len()
        {
            why = Some("I3 guest-visible malformed chain remains live".into());
            break;
        }
        visited.push(ptr);
        let id = d.read(ptr as u16, 1).unwrap();
        if id == 17 && ptr + 12 > 256 {
            why = Some("I3 truncated MSI-X structure still advertised".into());
            break;
        }
        ptr = d.read((ptr + 1) as u16, 1).unwrap() as usize;
    }
    require(
        visited.len() == d.capabilities().len(),
        &mut why,
        "I3 recorded chain differs from guest chain",
    );
    require(
        s.seed != 7 || visited.is_empty(),
        &mut why,
        "I3 CAP_PTR consulted while STATUS denies cap list",
    );
    (
        format!(
            "{:?}/{:?}/{}",
            shadow_image(&d),
            d.capabilities(),
            d.cap_walk_truncated()
        ),
        why,
        Counts::default(),
    )
}
fn pt_extent(s: &Trace) -> (String, Option<String>, Counts) {
    let mut door = door();
    door.cfg[0x10..0x14].copy_from_slice(&0x100000u32.to_le_bytes());
    let len = if s.seed == 0 { 0x3000 } else { 0x4000 };
    let mut lengths = [0; 7];
    lengths[0] = len;
    let result = CfgShadow::build(&mut door, lengths);
    let mut why = None;
    let mut outputs = vec![];
    if s.seed == 0 {
        require(
            result.is_err(),
            &mut why,
            "I1 non-power-of-two extent admitted by sizing model",
        );
    } else {
        let d = result.unwrap();
        let windows = [pt::ClaimedWindow {
            phys_base: 0x100000,
            len: 0x3000,
            cap_slot: 100,
            chunk_count: 3,
        }];
        let mut m = BarMirror::new(&d, &windows);
        let r = m.program(
            &mut door,
            0,
            0x8000,
            Aperture {
                lo: 4096,
                hi: 0x100000,
            },
        );
        require(
            r.is_err() && door.maps.is_empty(),
            &mut why,
            "I1 short claimed chunk set admitted for larger declared BAR",
        );
        outputs.push(format!("{r:?}"));
    }
    (format!("{door:?}/{outputs:?}"), why, Counts::default())
}

fn pt_registers(s: &Trace) -> (String, Option<String>, Counts) {
    let mut door = door();
    door.cfg[0x34] = 0x40;
    door.cfg[0x40] = 17;
    door.cfg[0x41] = 0x50;
    door.cfg[0x50] = 5;
    door.cfg[0x52] = 0x80;
    let mut d = CfgShadow::build(&mut door, [0; 7]).unwrap();
    let mut command = 0u16;
    let mut mc = 0u32;
    let mut why = None;
    let mut outcomes = vec![];
    for &a in &s.steps {
        door.fail = matches!(a, 4 | 5);
        match a {
            0 | 4 => {
                let r = d.write(&mut door, 4, 4, if a == 0 { u32::MAX } else { 0 });
                if a == 0 {
                    command = 0x407;
                } else {
                    require(r.is_err(), &mut why, "I2 refused COMMAND write committed");
                }
                outcomes.push(format!("{r:?}"));
            }
            1 | 5 => {
                let r = d.write(&mut door, 0x40, 4, if a == 1 { u32::MAX } else { 0 });
                if a == 1 {
                    mc = 0xc0000000;
                } else {
                    require(
                        r.is_err(),
                        &mut why,
                        "I2 refused MSI-X control write committed",
                    );
                }
                outcomes.push(format!("{r:?}"));
            }
            2 => {
                let old = d.read(0x44, 4).unwrap();
                let r = d.write(&mut door, 0x44, 4, u32::MAX);
                require(
                    d.read(0x44, 4).unwrap() == old,
                    &mut why,
                    "I3 BIR/PBA fields writable",
                );
                outcomes.push(format!("{r:?}"));
            }
            3 => {
                let r = d.write(&mut door, 0, 4, 0);
                require(
                    d.read(0, 4).unwrap() == 0x100e8086,
                    &mut why,
                    "I1 passthrough header changed",
                );
                outcomes.push(format!("{r:?}"));
            }
            6 => {
                let r = d.write(&mut door, 0x54, 4, 0xfee01000);
                require(
                    d.read(0x54, 4).unwrap() == 0xfee01000,
                    &mut why,
                    "I2 authored MSI address not committed",
                );
                outcomes.push(format!("{r:?}"));
            }
            _ => {
                let r = d.write(&mut door, 6, 2, u32::MAX);
                require(
                    d.read(6, 2).unwrap() == 0x10,
                    &mut why,
                    "I2 STATUS ignore contract changed",
                );
                outcomes.push(format!("{r:?}"));
            }
        }
        require(
            d.command() == command,
            &mut why,
            "I2 COMMAND mask/refusal read-back",
        );
        require(
            d.read(0x40, 4).unwrap() == mc | 0x5011,
            &mut why,
            "I2 MSI-X read-only id/next/table-size changed",
        );
    }
    #[cfg(cfgspace_fidelity)]
    let snap = format!("{d:?}");
    #[cfg(not(cfgspace_fidelity))]
    let snap = format!("{:?}/{:?}", shadow_image(&d), d.drops());
    (
        format!("{snap}/{door:?}/{outcomes:?}"),
        why,
        Counts::default(),
    )
}
fn bdf_matrix(s: &Trace) -> (String, Option<String>, Counts) {
    let mut cf8 = crate::boot::pcihost::PciCf8::new();
    let cases = [
        (0, 2, 0),
        (0, 3, 0),
        (1, 2, 0),
        (0, 2, 1),
        (0, 31, 0),
        (0, 0, 0),
    ];
    let (bus, dev, fun) = cases[s.seed % 6];
    let enabled = s.seed / 6 == 0;
    let mut raw = if enabled { 0x80000000 } else { 0 };
    raw |= (bus << 16) | (dev << 11) | (fun << 8) | 0xfc;
    cf8.write(0, 4, raw);
    let mut why = None;
    let mut out = vec![];
    for &a in &s.steps {
        match a {
            0 => {
                raw ^= 1 << 31;
                cf8.write(3, 1, raw >> 24);
            }
            1 => {
                raw = (raw & !0xff) | 0x10;
                cf8.write(0, 1, 0x10);
            }
            _ => {}
        }
        for lane in 0..4 {
            let got = carrier::decode(&cf8, 0xcfc + lane);
            let slot = if raw & (1 << 31) == 0 || bus != 0 || fun != 0 {
                usize::MAX
            } else {
                match dev {
                    2 => 0,
                    3 => 1,
                    0 => 2,
                    _ => usize::MAX,
                }
            };
            let off = if slot == usize::MAX {
                0
            } else {
                (raw as u16 & 0xfc) + lane
            };
            require(got == (slot, off), &mut why, "I5 BDF/byte-lane route alias");
            out.push(format!("{got:?}"));
        }
        for size in [1, 2, 4] {
            require(
                crate::boot::consumer::bus_in_default(size) == ((1u64 << (size * 8)) - 1),
                &mut why,
                "I1 absent config fill bound",
            );
        }
    }
    (format!("{}/{out:?}", cf8.raw()), why, Counts::default())
}
fn regions(dev: &virtio::blk::VirtioBlk, owner: u8, state: &carrier::State) -> [Region; 3] {
    [0, 1, 3].map(|bar| Region {
        device: owner,
        bar,
        base: if bar == 3 {
            u64::from(state.shadow & !0xfff)
        } else {
            dev.transport().bar_base(bar as usize)
        },
        len: if bar == 0 { 256 } else { 4096 },
        memory: bar != 0,
    })
}
fn carrier_trace(s: &Trace) -> (String, Option<String>, Counts) {
    carrier::reset();
    let cfg = virtio::blk::BlkDeviceCfg::new(100);
    let mut a = virtio::blk::VirtioBlk::new(&cfg, 8, 0x20000);
    let mut b = virtio::blk::VirtioBlk::new(&cfg, 8, 0x20000);
    let mut state = [carrier::State::default(), carrier::State::default()];
    let mut cf8 = crate::boot::pcihost::PciCf8::new();
    let mut why = None;
    let mut results = vec![];
    let mut tally = Counts::default();
    for (i, &action) in s.steps.iter().enumerate() {
        let mut target = usize::from(action == 1);
        if s.seed == 1 {
            target ^= 1;
        }
        let (off, size, val) = match action {
            0 => (0x1c, 4, 0x8007),
            1 => (0x1c, 4, 0x9000),
            2 => (0x1c, 4, u32::MAX),
            3 => (0x1c, 4, 0xfffff000),
            4 => (
                0x14,
                4,
                if target == 0 {
                    state[1].shadow
                } else {
                    state[0].shadow
                },
            ),
            5 => (0x1c, 4, 0),
            6 | 7 => (0x1c, 4, 0xa000),
            8 => (0x14, 4, 0x6000),
            10 => (0x1c, 4, 0x8000),
            _ => (0x14, 4, 0x7000),
        };
        let peer_before = if target == 0 {
            format!("{:?}/{:?}", b.transport(), state[1])
        } else {
            format!("{:?}/{:?}", a.transport(), state[0])
        };
        let peers = [regions(&a, 0, &state[0]), regions(&b, 1, &state[1])].concat();
        cf8.write(
            0,
            4,
            0x80000000 | ((2 + target as u32) << 11) | u32::from(off),
        );
        let (slot, effective) = carrier::decode(&cf8, 0xcfc);
        require(
            slot == target && effective == off,
            &mut why,
            "I5 BDF/offset routed config to sibling",
        );
        carrier::STORE.with(|st| {
            let mut st = st.borrow_mut();
            st.fail_map = action == 6;
            st.fail_unmap = action == 7;
        });
        let dev = if slot == 0 { &mut a } else { &mut b };
        let old_notify = dev.transport().notify_bar_base();
        let old_shadow = state[target].shadow;
        let candidate = u64::from(val & !0xfff);
        let collision = off == 0x1c
            && val & !15 != !15
            && candidate != 0
            && peers.iter().any(|r| {
                r.memory
                    && r.base != 0
                    && (r.device, r.bar) != (target as u8, 3)
                    && candidate < r.base + r.len
                    && r.base < candidate + 4096
            });
        carrier::write(
            dev,
            target as u8,
            &mut state[target],
            effective,
            size,
            val,
            &peers,
        );
        carrier::STORE.with(|st| {
            let mut st = st.borrow_mut();
            st.fail_map = false;
            st.fail_unmap = false;
        });
        let got = carrier::read(dev, &state[target], 0x1c, 4);
        results.push(format!("{target}:{off:x}:{val:x}->{got:x}"));
        if action == 3 && !collision {
            require(
                got == 0xfffff000 && !state[target].probe,
                &mut why,
                "I2 carrier legitimate page base resurrects sizing mask",
            );
        }
        if action == 0 && !collision {
            require(
                got == 0x8000,
                &mut why,
                "I2 carrier echoes reserved BAR low bits",
            );
        }
        if action == 4 && val != 0 {
            require(
                dev.transport().notify_bar_base() == old_notify,
                &mut why,
                "I5 carrier admits notify region over sibling MSI-X page",
            );
        }
        if action == 8 && dev.transport().notify_bar_base() == 0x6000 {
            // Syscall storage boundary: seed the page that an NPF map
            // would install. No queue service or VM entry is simulated.
            carrier::STORE.with(|st| {
                st.borrow_mut().maps.insert(0x6000, 200 + target as u64);
            });
            state[target].notify_base = 0x6000;
            state[target].notify_bits = 1;
        }
        if action == 9 && old_notify == 0x6000 && dev.transport().notify_bar_base() != old_notify {
            require(
                carrier::mapped(0x6000).is_none(),
                &mut why,
                "I5 moved notify BAR leaves stale MMIO mapping",
            );
        }
        let peer_after = if target == 0 {
            format!("{:?}/{:?}", b.transport(), state[1])
        } else {
            format!("{:?}/{:?}", a.transport(), state[0])
        };
        require(
            peer_before == peer_after,
            &mut why,
            "I5 config port write mutated sibling shadow",
        );
        require(
            carrier::mapped(0).is_none(),
            &mut why,
            "I1 unassigned BAR maps guest RAM0",
        );
        for owner in 0..2 {
            let st = &state[owner];
            require(
                st.mapped == 0 || carrier::mapped(st.mapped) == Some(st.pin_slot),
                &mut why,
                "I5 claimed table page resolves into sibling pin",
            );
            require(
                st.probe || u64::from(st.shadow & !0xfff) == st.mapped,
                &mut why,
                "I1/I2 failed table commit publishes stale/unmapped claim",
            );
        }
        for owner in 0..2 {
            let st = &state[owner];
            for bit in 0..2 {
                if st.notify_bits & (1 << bit) != 0 {
                    require(
                        carrier::mapped(st.notify_base + bit * 4096) == Some(200 + owner as u64),
                        &mut why,
                        "I5 notify claim resolves into sibling mapping",
                    );
                }
            }
        }
        let all = [regions(&a, 0, &state[0]), regions(&b, 1, &state[1])].concat();
        for x in 0..all.len() {
            for y in x + 1..all.len() {
                let (r, t) = (&all[x], &all[y]);
                require(
                    r.base == 0
                        || t.base == 0
                        || r.memory != t.memory
                        || r.base >= t.base + t.len
                        || t.base >= r.base + r.len,
                    &mut why,
                    "I5 claimed BAR windows overlap; dispatch depends on order",
                );
            }
        }
        // Resolve a CPU table write through the installed guest GPA,
        // then read it through the model's internal pin and real GuestMem.
        for owner in 0..2 {
            let st = &state[owner];
            if st.mapped != 0 {
                let peer = carrier::frame(state[1 - owner].pin_slot);
                let value = 0x40 + owner as u32 + u32::from(action);
                let slot = carrier::cpu_write(st.mapped + owner as u64 * 16 + 8, value);
                require(
                    slot == Some(st.pin_slot),
                    &mut why,
                    "I4/I5 CPU table write reached wrong frame",
                );
                require(
                    carrier::frame(state[1 - owner].pin_slot) == peer,
                    &mut why,
                    "I5 table MMIO changed sibling bytes",
                );
                let entry = if owner == 0 {
                    carrier::entry(&a, owner as u16)
                } else {
                    carrier::entry(&b, owner as u16)
                };
                require(
                    entry.1 == value,
                    &mut why,
                    "I4 CPU table write not visible through internal pin",
                );
            }
        }
        carrier::STORE.with(|st| {
            for (&gpa, &pin) in &st.borrow().maps {
                if pin < 200 {
                    require(
                        state.iter().any(|s| s.pin_slot == pin && s.mapped == gpa),
                        &mut why,
                        "I5 stale installed table mapping survives rewrite",
                    );
                }
            }
        });
        if i + 1 == s.steps.len() {
            tally.completions = 1;
            tally.rejects = u64::from(action == 6 || action == 7);
        }
    }
    (
        format!(
            "{:?}/{:?}/{state:?}/{}/{results:?}",
            a.transport(),
            b.transport(),
            carrier::snapshot()
        ),
        why,
        tally,
    )
}
fn native_caps(s: &Trace) -> (String, Option<String>, Counts) {
    let count = [1, 2, 47, 48][s.seed];
    let mut cfg = [0u8; 256];
    cfg[0x34] = 0x40;
    for i in 0..count {
        let at = 0x40 + i * 4;
        cfg[at] = 9;
        cfg[at + 2] = 4;
        cfg[at + 1] = if i + 1 == count { 0 } else { (at + 4) as u8 };
    }
    let result = crate::native::walk(cfg);
    let why = result.list_malformed.then(|| {
        format!(
            "F-CFG-8 native legal {count}-cap chain marked malformed before reading terminal next=0"
        )
    });
    (format!("{result:?}"), why, Counts::default())
}
fn curated_spec(_: &Trace) -> (String, Option<String>, Counts) {
    let mut door = door();
    door.cfg[0x34] = 0x40;
    door.cfg[0x40] = 17;
    door.cfg[0x44] = 3;
    door.cfg[0x48] = 3;
    door.cfg[0x49] = 8;
    door.cfg[0x1c..0x20].copy_from_slice(&0x100000u32.to_le_bytes());
    let d = CfgShadow::build(&mut door, [0; 7]).unwrap();
    let bir = d.read(0x44, 4).unwrap() & 7;
    let advertised = d.read((0x10 + 4 * bir) as u16, 4).unwrap();
    (
        format!("bir={bir},bar={advertised},caps={:?}", d.capabilities()),
        (advertised == 0).then(|| {
            "SPEC I3: documented passthrough curation keeps MSI-X capability over hidden BAR".into()
        }),
        Counts::default(),
    )
}
fn script(
    name: &str,
    seed: usize,
    actions: &[u8],
    execute: fn(&Trace) -> (String, Option<String>, Counts),
) {
    printed(name, 1, 1, actions.len(), |s| {
        execute(&Trace {
            seed,
            steps: actions[..s.steps.len()].to_vec(),
        })
    });
}
fn bars_one(s: &Trace) -> (String, Option<String>, Counts) {
    bar_trace::<1>(s)
}
fn probe_spec(s: &Trace) -> (String, Option<String>, Counts) {
    let mut d = VirtioPciDevice::<1>::new(0x1042, 0x010000, &[0; 12], 0, 8, 0x10000);
    let committed = d.cfg_read(0x1c, 4).unwrap();
    let why = if s.steps.is_empty() {
        None
    } else {
        d.cfg_write(0x1c, 4, u32::MAX).unwrap();
        let mask = d.cfg_read(0x1c, 4).unwrap();
        (mask != committed).then(|| {
            format!("SPEC I2: active sizing read={mask:#x} differs from committed={committed:#x}")
        })
    };
    (format!("{d:?}"), why, Counts::default())
}
pub fn run() {
    // Real device constructors, independent constants and header holes.
    let blk_cfg = virtio::blk::BlkDeviceCfg::new(100);
    let blk = virtio::blk::VirtioBlk::new(&blk_cfg, 8, 0x20000);
    let net_cfg = virtio::net::NetDeviceCfg::new([2, 3, 4, 5, 6, 7], 0);
    let net = virtio::net::VirtioNet::new(&net_cfg, 8, 0x20000);
    let rng_cfg = virtio::rng::RngDeviceCfg::new();
    let rng = virtio::rng::VirtioRng::new(&rng_cfg, 8, 0x20000);
    let con_cfg = virtio::console::ConsoleDeviceCfg::new(80, 25);
    let con = virtio::console::VirtioConsole::new(&con_cfg, 8, 0x20000);
    for (name, got, want) in [
        ("blk", blk.cfg_read(0, 4).unwrap(), 0x10421af4),
        ("net", net.cfg_read(0, 4).unwrap(), 0x10411af4),
        ("rng", rng.cfg_read(0, 4).unwrap(), 0x10441af4),
        ("console", con.cfg_read(0, 4).unwrap(), 0x10431af4),
    ] {
        assert_eq!(got, want);
        println!("PRODUCTION CHECK {name} identity={got:#x}");
    }
    let hb = crate::boot::pcihost::PciHostBridge::new();
    assert_eq!(hb.cfg_read(0, 4).unwrap(), 0x12378086);
    assert_eq!(hb.cfg_read(8, 4).unwrap(), 0x06000002);
    assert_eq!(hb.cfg_read(0xfc, 4).unwrap(), 0);
    println!(
        "PRODUCTION CHECK host bridge identity=0x12378086 hole-fill=0; absent/disabled-fill=0xff"
    );
    printed("CFG header capability integrity", 4, 6, 4, headers);
    printed("CFG BAR per-dword lifecycle", 20, 8, 4, |s| {
        if s.seed % 10 < 5 {
            bar_trace::<1>(s)
        } else {
            bar_trace::<2>(s)
        }
    });
    printed("CFG canonical sizing composition", 6, 1, 7, sizing);
    printed("CFG MSI-X table PBA indexing", 2, 8, 4, table);
    printed("CFG passthrough mirror composition", 9, 6, 4, pt_trace);
    printed("CFG passthrough hostile capabilities", 8, 1, 0, pt_caps);
    printed("CFG passthrough register readback", 1, 8, 4, pt_registers);
    printed("CFG BDF latch lane isolation", 12, 3, 4, bdf_matrix);
    printed("CFG declared claimed extent integrity", 2, 1, 0, pt_extent);
    printed("CFG two-device carrier routing", 2, 10, 4, carrier_trace);
    script("F-CFG-1 partial BAR type and latch", 0, &[1], bars_one);
    script("F-CFG-2 64-bit independent probe halves", 1, &[0], bars_one);
    script("F-CFG-3 legal top page commit", 3, &[6], bars_one);
    script("F-CFG-4 nonrepresentable extent", 0, &[], pt_extent);
    script("F-CFG-4 claimed extent mismatch", 1, &[], pt_extent);
    script("F-CFG-5 cyclic guest capability chain", 1, &[], pt_caps);
    script("F-CFG-5 truncated MSI-X capability", 5, &[], pt_caps);
    script("F-CFG-6 carrier reserved readback", 0, &[0], carrier_trace);
    script(
        "F-CFG-6 cross-device window overlap",
        0,
        &[1, 4],
        carrier_trace,
    );
    script("F-CFG-6 unassign maps RAM0", 0, &[10, 5], carrier_trace);
    script(
        "F-CFG-6 map refusal stale claim",
        0,
        &[10, 6],
        carrier_trace,
    );
    script(
        "F-CFG-6 unmap refusal stale route",
        0,
        &[10, 7],
        carrier_trace,
    );
    script(
        "F-CFG-6 notify rewrite stale route",
        0,
        &[8, 9],
        carrier_trace,
    );
    script("F-CFG-7 unassigned MSI-X delivery", 0, &[6], table);
    script("F-CFG-7 direct table index alias", 1, &[7], table);
    printed(
        "F-CFG-8 native capability terminal bound",
        4,
        1,
        0,
        native_caps,
    );
    printed("SPEC I3 passthrough curated BIR", 1, 1, 0, curated_spec);
    printed("SPEC I2 active sizing read", 1, 1, 1, probe_spec);
    println!("EMIT-AFTER-CHECK: CFGSPACE products completed; guest marks not-run");
}
