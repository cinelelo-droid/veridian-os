//! Production-bound products, compiled by run-virtq-products.py.
//! Clone and proof_seed in copied modules are snapshot scaffolding only.
#![allow(dead_code)]
#[path = "boot/mod.rs"]
mod boot;
#[path = "virtio/mod.rs"]
mod virtio;
include!("leg_projection.rs");
#[path = "virtq_graph_products.rs"]
mod virtq_graph_products;
use virtq_graph_products::{Counts, graph};

use std::collections::BTreeMap;
use std::sync::OnceLock;
use virtio::blk::{BlkBackend, BlkDeviceCfg, VirtioBlk};
use virtio::console::{ConsoleDeviceCfg, ConsoleSink, VirtioConsole};
use virtio::guestmem::GuestMem;
use virtio::net::{NetBackend, NetDeviceCfg, VirtioNet};
use virtio::pci::{self as pci, InjectDecision, VirtioPciDevice};
use virtio::queue::{self as vq, QueueFeatures, QueueLayout, SplitQueue};
use virtio::rng::{RngBackend, RngDeviceCfg, VirtioRng};

const RAM_LEN: usize = 0x8000;
const IO: u16 = 0xc000;
const NOTIFY: u64 = 0x8000_0000;
const MSIX: u64 = 0x7000;
const SIZE: u16 = 2;
const BASES: [u64; 2] = [0x1000, 0x3000];

fn cfg() -> &'static ConsoleDeviceCfg {
    static CFG: OnceLock<ConsoleDeviceCfg> = OnceLock::new();
    CFG.get_or_init(|| ConsoleDeviceCfg::new(80, 25))
}

fn iow<const N: usize>(dev: &mut VirtioPciDevice<'_, N>, reg: usize, size: u8, value: u32) {
    dev.io_write(IO + reg as u16, size, value).unwrap();
}

fn setup<const N: usize>(dev: &mut VirtioPciDevice<'_, N>, event_idx: bool, indirect: bool) {
    dev.cfg_write(pci::CFG_BAR0 as u16, 4, u32::from(IO))
        .unwrap();
    dev.cfg_write(pci::CFG_BAR0 as u16 + 4, 4, NOTIFY as u32)
        .unwrap();
    dev.cfg_write(pci::CFG_BAR0 as u16 + 8, 4, 0).unwrap();
    dev.cfg_write(pci::CFG_BAR0 as u16 + 12, 4, MSIX as u32)
        .unwrap();
    dev.cfg_write(
        pci::CFG_COMMAND as u16,
        2,
        u32::from(pci::PCI_COMMAND_IO | pci::PCI_COMMAND_MEM | pci::PCI_COMMAND_BUS_MASTER),
    )
    .unwrap();
    dev.cfg_write(pci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
        .unwrap();
    iow(dev, pci::REG_DEVICE_STATUS, 1, 1);
    iow(dev, pci::REG_DEVICE_STATUS, 1, 3);
    let features = pci::VIRTIO_F_VERSION_1
        | if event_idx {
            pci::VIRTIO_F_EVENT_IDX
        } else {
            0
        }
        | if indirect {
            pci::VIRTIO_F_INDIRECT_DESC
        } else {
            0
        };
    iow(dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 0);
    iow(dev, pci::REG_DRIVER_FEATURE, 4, features as u32);
    iow(dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 1);
    iow(dev, pci::REG_DRIVER_FEATURE, 4, (features >> 32) as u32);
    iow(dev, pci::REG_DEVICE_STATUS, 1, 11);
    assert_eq!(dev.features_accepted(), features);
}

fn enable<const N: usize>(
    dev: &mut VirtioPciDevice<'_, N>,
    qid: u16,
    size: u16,
    base: u64,
    vector: u16,
) {
    iow(dev, pci::REG_QUEUE_SELECT, 2, u32::from(qid));
    iow(dev, pci::REG_QUEUE_SIZE, 2, u32::from(size));
    iow(dev, pci::REG_QUEUE_MSIX_VECTOR, 2, u32::from(vector));
    for (reg, addr) in [
        (pci::REG_QUEUE_DESC, base),
        (pci::REG_QUEUE_AVAIL, base + 0x100),
        (pci::REG_QUEUE_USED, base + 0x200),
    ] {
        iow(dev, reg, 4, addr as u32);
        iow(dev, reg + 4, 4, (addr >> 32) as u32);
    }
    iow(dev, pci::REG_QUEUE_ENABLE, 2, 1);
}

fn table(mem: &mut GuestMem) {
    for vector in 0..3u64 {
        mem.write_obj_unaligned::<u64>(MSIX + vector * 16, 0xfee0_0000)
            .unwrap();
        mem.write_obj_unaligned::<u32>(MSIX + vector * 16 + 8, 0x50 + vector as u32)
            .unwrap();
        mem.write_obj_unaligned::<u32>(MSIX + vector * 16 + 12, 0)
            .unwrap();
    }
}

#[derive(Clone, Default)]
struct Sink(Vec<u8>);
impl ConsoleSink for Sink {
    fn emit(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn sparse(ram: &[u8]) -> Vec<(usize, u8)> {
    ram.iter()
        .copied()
        .enumerate()
        .filter(|(_, byte)| *byte != 0)
        .collect()
}

#[derive(Clone)]
struct Composition {
    dev: VirtioConsole<'static>,
    ram: Vec<u8>,
    sink: Sink,
    origin: u16,
    indirect: bool,
    event_idx: bool,
    phase: [[u8; 2]; 2],
    posted: [u8; 2],
    done: [u8; 2],
    read: [u8; 2],
}
impl Composition {
    fn new(origin: u16, indirect: bool, event_idx: bool) -> Self {
        let mut dev = VirtioConsole::new(cfg(), SIZE, RAM_LEN as u64);
        setup(dev.proof_device(), event_idx, true);
        for q in 0..2 {
            // Deliberately swapped: queue 0 -> entry 2, queue 1 -> entry 1.
            enable(dev.proof_device(), q as u16, SIZE, BASES[q], (2 - q) as u16);
            dev.proof_device()
                .queue_engine_mut(q as u16)
                .unwrap()
                .proof_seed(origin);
        }
        iow(dev.proof_device(), pci::REG_DEVICE_STATUS, 1, 15);
        dev.push_rx(&[0xa5; 16]).unwrap();
        let mut ram = vec![0; RAM_LEN];
        let mut mem = GuestMem::new(&mut ram);
        table(&mut mem);
        for q in 0..2 {
            mem.write_obj_unaligned::<u16>(BASES[q] + 0x102, origin)
                .unwrap();
            mem.write_obj_unaligned::<u16>(BASES[q] + 0x202, origin)
                .unwrap();
            let layout = dev.transport().queue_engine(q as u16).unwrap().layout();
            mem.write_obj_unaligned::<u16>(layout.used_event_gpa(), origin.wrapping_add(1))
                .unwrap();
        }
        Self {
            dev,
            ram,
            sink: Sink::default(),
            origin,
            indirect,
            event_idx,
            phase: [[0; 2]; 2],
            posted: [0; 2],
            done: [0; 2],
            read: [0; 2],
        }
    }

    fn key(&self) -> String {
        format!(
            "{:?}/{:?}/{:?}",
            self.dev.proof_key(),
            sparse(&self.ram),
            (
                &self.sink.0,
                self.origin,
                self.indirect,
                self.event_idx,
                self.phase,
                self.posted,
                self.done,
                self.read,
            )
        )
    }

    fn invariant(&self) -> Option<String> {
        let mut ram = self.ram.clone();
        let mem = GuestMem::new(&mut ram);
        for q in 0..2 {
            let e = self.dev.transport().queue_engine(q as u16).unwrap();
            if e.used_published() != self.origin.wrapping_add(u16::from(self.done[q]))
                || e.used_idx(&mem).unwrap() != e.used_published()
                || e.last_avail() != e.used_published()
            {
                return Some(format!(
                    "used-index/conservation q={q} done={} live={e:?}",
                    self.done[q]
                ));
            }
            if !(self.read[q] <= self.done[q]
                && self.done[q] <= self.posted[q]
                && self.posted[q] <= 2)
            {
                return Some(format!("descriptor ownership q={q}"));
            }
        }
        if self.sink.0.len() != usize::from(self.done[1]) * 8 {
            return Some("TX descriptor conservation".into());
        }
        None
    }

    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        let mut result = Vec::new();
        for q in 0..2 {
            for h in 0..2 {
                let phase = self.phase[q][h];
                let enabled = match phase {
                    0..=3 => true,
                    4 => usize::from(self.posted[q]) == h,
                    6 => usize::from(self.read[q]) == h,
                    _ => false,
                };
                if !enabled {
                    continue;
                }
                let mut n = self.clone();
                let mut mem = GuestMem::new(&mut n.ram);
                let base = BASES[q];
                let payload = base + 0x400 + h as u64 * 16;
                let outer = base + h as u64 * 16;
                let indirect = base + 0x800 + h as u64 * 0x40;
                match phase {
                    0 => {
                        mem.copy_in(payload, &[0x40 + h as u8; 8]).unwrap();
                    }
                    1 => {
                        mem.write_obj_unaligned::<u64>(
                            outer,
                            if n.indirect { indirect } else { payload },
                        )
                        .unwrap();
                        mem.write_obj_unaligned::<u32>(outer + 8, if n.indirect { 32 } else { 8 })
                            .unwrap();
                        if n.indirect {
                            for entry in 0..2u64 {
                                mem.write_obj_unaligned::<u64>(
                                    indirect + entry * 16,
                                    payload + entry * 4,
                                )
                                .unwrap();
                                mem.write_obj_unaligned::<u32>(indirect + entry * 16 + 8, 4)
                                    .unwrap();
                            }
                        }
                    }
                    2 => {
                        let writable = if q == 0 { vq::VIRTQ_DESC_F_WRITE } else { 0 };
                        mem.write_obj_unaligned::<u16>(
                            outer + 12,
                            if n.indirect {
                                vq::VIRTQ_DESC_F_INDIRECT
                            } else {
                                writable
                            },
                        )
                        .unwrap();
                        mem.write_obj_unaligned::<u16>(outer + 14, 0).unwrap();
                        if n.indirect {
                            mem.write_obj_unaligned::<u16>(
                                indirect + 12,
                                writable | vq::VIRTQ_DESC_F_NEXT,
                            )
                            .unwrap();
                            mem.write_obj_unaligned::<u16>(indirect + 14, 1).unwrap();
                            mem.write_obj_unaligned::<u16>(indirect + 28, writable)
                                .unwrap();
                            mem.write_obj_unaligned::<u16>(indirect + 30, 0).unwrap();
                        }
                    }
                    3 => {
                        let slot = n.origin.wrapping_add(h as u16) % SIZE;
                        mem.write_obj_unaligned::<u16>(
                            base + 0x104 + u64::from(slot) * 2,
                            h as u16,
                        )
                        .unwrap();
                    }
                    4 => {
                        n.posted[q] += 1;
                        mem.write_obj_unaligned::<u16>(
                            base + 0x102,
                            n.origin.wrapping_add(u16::from(n.posted[q])),
                        )
                        .unwrap();
                    }
                    6 => {
                        let e = n.dev.transport().queue_engine(q as u16).unwrap();
                        let (id, len) = e.used_ring(&mem, n.origin.wrapping_add(h as u16)).unwrap();
                        if id != h as u32 || len != if q == 0 { 8 } else { 0 } {
                            result.push((
                                format!("cpu{} read q={q} head={h}", q ^ h),
                                n.clone(),
                                Some(format!("lost/double/wrong used entry id={id} len={len}")),
                                Counts::default(),
                            ));
                            continue;
                        }
                        n.read[q] += 1;
                    }
                    _ => unreachable!(),
                }
                n.phase[q][h] += 1;
                let violation = n.invariant();
                result.push((
                    format!("cpu{} driver q={q} head={h} phase={phase}", q ^ h),
                    n,
                    violation,
                    Counts::default(),
                ));
            }
            // Event values include behind-current, current, and ahead-current.
            for selector in 0..3u16 {
                let mut n = self.clone();
                let layout = n.dev.transport().queue_engine(q as u16).unwrap().layout();
                let mut mem = GuestMem::new(&mut n.ram);
                let (gpa, value) = if n.event_idx {
                    (layout.used_event_gpa(), n.origin.wrapping_add(selector))
                } else {
                    (BASES[q] + 0x100, selector % 2)
                };
                if mem.read_obj_unaligned::<u16>(gpa).unwrap() == value {
                    continue;
                }
                mem.write_obj_unaligned::<u16>(gpa, value).unwrap();
                result.push((
                    format!("driver event q={q} value={value}"),
                    n,
                    None,
                    Counts::default(),
                ));
            }
            for cpu in 0..2 {
                let mut n = self.clone();
                let before = self.done[q];
                let sibling = format!("{:?}", self.dev.transport().queue_engine((q ^ 1) as u16));
                let mut mem = GuestMem::new(&mut n.ram);
                let e = n.dev.transport().queue_engine(q as u16).unwrap();
                let expect = if before < self.posted[q] {
                    if n.event_idx {
                        e.used_event(&mem).unwrap() == n.origin.wrapping_add(u16::from(before))
                    } else {
                        e.avail_flags(&mem).unwrap() & vq::VIRTQ_AVAIL_F_NO_INTERRUPT == 0
                    }
                } else {
                    false
                };
                let step = n.dev.doorbell(
                    &mut mem,
                    NOTIFY + q as u64 * 4096,
                    &mut n.sink,
                    &mut [None; 4],
                );
                let mut tally = Counts::default();
                let mut violation = None;
                match step {
                    Err(error) => {
                        violation = Some(format!(
                            "valid chain rejected q={q} indirect={} error={error:?}",
                            n.indirect
                        ))
                    }
                    Ok(step) => {
                        if let Some(chain) = step.chain {
                            tally.completions = 1;
                            if before >= self.posted[q]
                                || chain.head != u16::from(before)
                                || step.qid != q as u16
                            {
                                violation = Some("double completion or cross-queue service".into());
                            } else {
                                n.phase[q][usize::from(before)] = 6;
                                n.done[q] += 1;
                            }
                        }
                        if expect != step.irq.is_some() {
                            violation = Some(format!(
                                "EVENT/flags decision q={q} old={} expected={expect} actual={:?}",
                                n.origin.wrapping_add(u16::from(before)),
                                step.irq
                            ));
                        }
                        if let Some(irq) = step.irq {
                            tally.fires = 1;
                            if irq
                                != (InjectDecision::Inject {
                                    addr: 0xfee00000,
                                    data: 0x50 + (2 - q) as u32,
                                })
                            {
                                violation =
                                    Some(format!("MSI-X cross-queue route q={q} irq={irq:?}"));
                            }
                        } else if tally.completions != 0 {
                            tally.suppressed = 1;
                        }
                    }
                }
                if sibling != format!("{:?}", n.dev.transport().queue_engine((q ^ 1) as u16)) {
                    violation = Some("notify changed sibling queue".into());
                }
                violation = violation.or_else(|| n.invariant());
                result.push((format!("cpu{cpu} notify q={q}"), n, violation, tally));
            }
        }
        result
    }
}

fn composition() -> Counts {
    let mut total = Counts::default();
    for origin in [0, 65534, 65535] {
        for indirect in [false, true] {
            for event in [false, true] {
                let name = format!("composition origin={origin} indirect={indirect} event={event}");
                let counts = graph(
                    &name,
                    Composition::new(origin, indirect, event),
                    Composition::key,
                    Composition::edges,
                    |m| m.read == [2, 2],
                );
                counts.print(&name);
                total.add(&counts);
            }
        }
    }
    total.print("composition aggregate");
    total
}

fn desc(mem: &mut GuestMem, gpa: u64, addr: u64, len: u32, flags: u16, next: u16) {
    mem.copy_in(gpa, &vq::encode_desc(addr, len, flags, next))
        .unwrap();
}

fn post_one(core: &mut Composition, q: usize, indirect: bool, publish: bool) {
    let base = BASES[q];
    let mut mem = GuestMem::new(&mut core.ram);
    let writable = if q == 0 { vq::VIRTQ_DESC_F_WRITE } else { 0 };
    mem.copy_in(base + 0x400, &[0x40; 8]).unwrap();
    if indirect {
        desc(
            &mut mem,
            base,
            base + 0x800,
            32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        desc(
            &mut mem,
            base + 0x800,
            base + 0x400,
            4,
            writable | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        desc(&mut mem, base + 0x810, base + 0x404, 4, writable, 0);
    } else {
        desc(&mut mem, base, base + 0x400, 8, writable, 0);
    }
    mem.write_obj_unaligned::<u16>(base + 0x104, 0).unwrap();
    if publish {
        mem.write_obj_unaligned::<u16>(base + 0x102, 1).unwrap();
    }
}

fn reinitialize(core: &mut Composition) {
    // RAM belongs to the driver. Status zero discards device state;
    // the driver's following reinitialization initializes fresh rings.
    core.ram.fill(0);
    setup(core.dev.proof_device(), true, true);
    for q in 0..2 {
        enable(
            core.dev.proof_device(),
            q as u16,
            SIZE,
            BASES[q],
            (2 - q) as u16,
        );
    }
    iow(core.dev.proof_device(), pci::REG_DEVICE_STATUS, 1, 15);
    core.dev.push_rx(&[0xa6; 16]).unwrap();
    table(&mut GuestMem::new(&mut core.ram));
}

#[derive(Clone)]
struct Reset {
    core: Composition,
    epoch: u8,
    configured: bool,
    phase: [u8; 2],
    canceled: u8,
}
impl Reset {
    fn key(&self) -> String {
        format!(
            "{}/{:?}",
            self.core.key(),
            (self.epoch, self.configured, self.phase, self.canceled)
        )
    }
    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        let mut edges = Vec::new();
        if !self.configured {
            let mut n = self.clone();
            reinitialize(&mut n.core);
            n.configured = true;
            let mut violation = None;
            for q in 0..2 {
                let engine = n.core.dev.transport().queue_engine(q).unwrap();
                if engine.last_avail() != 0
                    || engine.used_published() != 0
                    || engine.used_at_last_irq_eval() != 0
                {
                    violation = Some("reset epoch did not restart at zero".into());
                }
            }
            edges.push((
                "driver reinitializes fresh rings and vectors".into(),
                n,
                violation,
                Counts::default(),
            ));
            return edges;
        }
        for q in 0..2 {
            if self.phase[q] < 2 || self.phase[q] == 3 {
                let mut n = self.clone();
                let phase = n.phase[q];
                let mut violation = None;
                match phase {
                    0 => post_one(&mut n.core, q, self.core.indirect, false),
                    1 => GuestMem::new(&mut n.core.ram)
                        .write_obj_unaligned::<u16>(BASES[q] + 0x102, 1)
                        .unwrap(),
                    3 => {
                        let mut mem = GuestMem::new(&mut n.core.ram);
                        let e = n.core.dev.transport().queue_engine(q as u16).unwrap();
                        if e.used_ring(&mem, 0).unwrap() != (0, if q == 0 { 8 } else { 0 }) {
                            violation = Some("post-reset lost or phantom completion".into());
                        }
                        if q == 0 {
                            let mut received = [0; 8];
                            mem.copy_out(BASES[q] + 0x400, &mut received).unwrap();
                            let expected = if n.epoch == 0 { 0xa5 } else { 0xa6 };
                            if received != [expected; 8] {
                                violation = Some("old RX payload leaked across reset epoch".into());
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                n.phase[q] += 1;
                edges.push((
                    format!("driver epoch={} q={q} phase={phase}", n.epoch),
                    n,
                    violation,
                    Counts::default(),
                ));
            }
            for cpu in 0..2 {
                let mut n = self.clone();
                let mut mem = GuestMem::new(&mut n.core.ram);
                let step = n.core.dev.doorbell(
                    &mut mem,
                    NOTIFY + q as u64 * 4096,
                    &mut n.core.sink,
                    &mut [None; 4],
                );
                let mut tally = Counts::default();
                let mut violation = None;
                match step {
                    Err(error) => {
                        violation = Some(format!("valid reset-epoch chain rejected: {error:?}"))
                    }
                    Ok(step) => {
                        let pending = self.phase[q] == 2;
                        if step.chain.is_some() != pending {
                            violation = Some("post-reset leaked/lost/double completion".into());
                        }
                        if pending {
                            n.phase[q] = 3;
                            tally.completions = 1;
                            if step.irq.is_some() {
                                tally.fires = 1;
                            } else {
                                tally.suppressed = 1;
                            }
                        } else if step.irq.is_some() {
                            violation = Some("empty reset epoch fired an IRQ".into());
                        }
                        let e = n.core.dev.transport().queue_engine(q as u16).unwrap();
                        let expected = u16::from(n.phase[q] >= 3);
                        if e.used_published() != expected || e.used_idx(&mem).unwrap() != expected {
                            violation = Some("reset epoch used cursor mismatch".into());
                        }
                    }
                }
                edges.push((
                    format!("cpu{cpu} notify epoch={} q={q}", n.epoch),
                    n,
                    violation,
                    tally,
                ));
            }
        }
        if self.epoch == 0 && self.phase.contains(&2) {
            let mut n = self.clone();
            n.canceled = n.phase.iter().filter(|p| **p == 2).count() as u8;
            n.core
                .dev
                .io_write(IO + pci::REG_DEVICE_STATUS as u16, 1, 0)
                .unwrap();
            n.epoch = 1;
            n.configured = false;
            n.phase = [0; 2];
            let transport = n.core.dev.transport();
            let mut violation = None;
            if transport.device_status() != 0
                || transport.isr() != 0
                || transport.features_accepted() != 0
                || (0..2).any(|q| {
                    transport.queue_engine(q).is_some()
                        || transport.queue(q).map(|slot| slot.msix_vector())
                            != Some(pci::MSIX_VECTOR_NONE)
                })
            {
                violation =
                    Some("reset did not discard engines/features/ISR/vector bindings".into());
            }
            edges.push((
                "status-zero reset with published in-flight work".into(),
                n,
                violation,
                Counts {
                    resets: 1,
                    ..Counts::default()
                },
            ));
        }
        edges
    }
}
fn resets() -> Counts {
    let mut total = Counts::default();
    for indirect in [false, true] {
        let name = format!("reset indirect={indirect}");
        let start = Reset {
            core: Composition::new(0, indirect, true),
            epoch: 0,
            configured: true,
            phase: [0; 2],
            canceled: 0,
        };
        // The scheduler may finish both old-epoch requests before choosing a
        // reset. That legal no-reset execution is terminal too. Requiring an
        // epoch change here misclassifies a completed execution as stuck; all
        // reset-specific safety checks remain in the reset/reinit edges.
        let counts = graph(&name, start, Reset::key, Reset::edges, |m| {
            m.phase == [4; 2]
        });
        counts.print(&name);
        total.add(&counts);
    }
    total.print("reset aggregate");
    total
}

#[derive(Clone)]
struct Rejection {
    core: Composition,
    kind: u8,
    phase: u8,
}
impl Rejection {
    fn key(&self) -> String {
        format!("{}/{}/{}", self.core.key(), self.kind, self.phase)
    }
    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        if self.phase == 8 {
            return Vec::new();
        }
        let mut result = Vec::new();
        for cpu in 0..2 {
            let mut n = self.clone();
            let mut violation = None;
            let mut tally = Counts::default();
            match self.phase {
                0 => {
                    post_one(&mut n.core, 1, false, true);
                    let mut mem = GuestMem::new(&mut n.core.ram);
                    let base = BASES[1];
                    match self.kind {
                        0 => desc(&mut mem, base, base + 0x400, 8, vq::VIRTQ_DESC_F_NEXT, 0),
                        1 => desc(&mut mem, base, base + 0x400, 8, 0x8, 0),
                        2 => desc(&mut mem, base, RAM_LEN as u64 - 4, 8, 0, 0),
                        3 => {
                            desc(
                                &mut mem,
                                base,
                                base + 0x800,
                                16,
                                vq::VIRTQ_DESC_F_INDIRECT,
                                0,
                            );
                            desc(
                                &mut mem,
                                base + 0x800,
                                base + 0x900,
                                16,
                                vq::VIRTQ_DESC_F_INDIRECT,
                                0,
                            );
                        }
                        4 => desc(&mut mem, base, base + 0x400, 8, vq::VIRTQ_DESC_F_NEXT, SIZE),
                        _ => unreachable!(),
                    }
                }
                1 | 3 | 6 | 7 => {
                    let mut mem = GuestMem::new(&mut n.core.ram);
                    let step = n.core.dev.doorbell(
                        &mut mem,
                        NOTIFY + 4096,
                        &mut n.core.sink,
                        &mut [None; 4],
                    );
                    let e = n.core.dev.transport().queue_engine(1).unwrap();
                    match self.phase {
                        1 | 3 => {
                            tally.rejects = 1;
                            if step.is_ok()
                                || !n.core.dev.transport().needs_reset()
                                || e.used_published() != 0
                                || e.last_avail() != 0
                                || e.used_idx(&mem).unwrap() != 0
                                || !n.core.sink.0.is_empty()
                            {
                                violation = Some(format!(
                                    "malformed/latched queue serviced phase={} result={step:?}",
                                    self.phase
                                ));
                            }
                        }
                        6 => match step {
                            Ok(step)
                                if step.chain.is_some()
                                    && e.used_published() == 1
                                    && e.used_ring(&mem, 0).unwrap() == (0, 0)
                                    && n.core.sink.0 == [0x40; 8] =>
                            {
                                tally.completions = 1;
                                if step.irq.is_some() {
                                    tally.fires = 1;
                                } else {
                                    tally.suppressed = 1;
                                }
                            }
                            other => {
                                violation =
                                    Some(format!("reset could not recover rejection: {other:?}"))
                            }
                        },
                        7 => {
                            if !matches!(step,Ok(step) if step.chain.is_none() && step.irq.is_none())
                                || e.used_published() != 1
                            {
                                violation = Some("recovered descriptor double-completed".into());
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                2 => post_one(&mut n.core, 1, false, true),
                4 => {
                    n.core
                        .dev
                        .io_write(IO + pci::REG_DEVICE_STATUS as u16, 1, 0)
                        .unwrap();
                    tally.resets = 1;
                }
                5 => {
                    reinitialize(&mut n.core);
                    post_one(&mut n.core, 1, false, true);
                }
                _ => unreachable!(),
            }
            n.phase += 1;
            result.push((
                format!("cpu{cpu} malformed kind={} phase={}", self.kind, self.phase),
                n,
                violation,
                tally,
            ));
        }
        result
    }
}
fn rejection() -> Counts {
    let mut total = Counts::default();
    for kind in 0..5 {
        let name = format!("rejection kind={kind}");
        let counts = graph(
            &name,
            Rejection {
                core: Composition::new(0, false, true),
                kind,
                phase: 0,
            },
            Rejection::key,
            Rejection::edges,
            |m| m.phase == 8,
        );
        counts.print(&name);
        total.add(&counts);
    }
    total.print("rejection aggregate");
    total
}

#[derive(Clone)]
struct Leg {
    actions: Vec<u8>,
    sent: u8,
    polls: u8,
}
impl Leg {
    fn key(&self) -> String {
        format!(
            "{:?}/{}/{}",
            leg_projection::trace(&self.actions),
            self.sent,
            self.polls
        )
    }
    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        let mut actions = Vec::new();
        for q in 0..2 {
            if self.sent & (1 << q) == 0 {
                actions.push(q);
            }
        }
        if self.polls < 32 {
            actions.push(2);
        }
        actions.push(3);
        actions.push(4);
        let mut edges = Vec::new();
        for action in actions {
            let mut n = self.clone();
            n.actions.push(action);
            if action < 2 {
                n.sent |= 1 << action;
            }
            if action == 2 {
                n.polls += 1;
            }
            let (seen, injected, replayed, _, delivered) = leg_projection::trace(&n.actions);
            let expected = n.sent.count_ones();
            let violation = if seen != expected || injected != u64::from(expected) || replayed != 0
            {
                Some(format!(
                    "sticky ISR replayed MSI without a new completion: seen={seen} expected={expected} reposts={replayed}"
                ))
            } else if delivered.iter().any(|v| ![0x50, 0x51].contains(v))
                || delivered.iter().filter(|v| **v == 0x50).count() > usize::from(n.sent & 1 != 0)
                || delivered.iter().filter(|v| **v == 0x51).count() > usize::from(n.sent & 2 != 0)
            {
                Some(format!(
                    "LAPIC duplicate/wrong-vector delivery: {delivered:?}"
                ))
            } else {
                None
            };
            edges.push((
                format!("leg action={action} (0/1 new MSI,2 park poll,3 ISR read,4 LAPIC consume)"),
                n,
                violation,
                Counts {
                    fires: u64::from(action < 2),
                    ..Counts::default()
                },
            ));
        }
        edges
    }
}
fn leg() -> Counts {
    let counts = graph(
        "vcpu MSI leg",
        Leg {
            actions: Vec::new(),
            sent: 0,
            polls: 0,
        },
        Leg::key,
        Leg::edges,
        |m| m.sent == 3 && m.polls == 32 && leg_projection::trace(&m.actions).4.len() == 2,
    );
    counts.print("vcpu MSI leg");
    counts
}

#[derive(Clone)]
struct Routing {
    core: Composition,
    vectors: [u16; 2],
    enabled: bool,
    mem_decode: bool,
    function_mask: bool,
    masks: u8,
    done: [bool; 2],
}
impl Routing {
    fn key(&self) -> String {
        format!(
            "{}/{:?}",
            self.core.key(),
            (
                self.vectors,
                self.enabled,
                self.mem_decode,
                self.function_mask,
                self.masks,
                self.done
            )
        )
    }
    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        let mut edges = Vec::new();
        for q in 0..2 {
            for cpu in 0..2 {
                let mut n = self.clone();
                let mut mem = GuestMem::new(&mut n.core.ram);
                let sibling = format!("{:?}", n.core.dev.transport().queue_engine((q ^ 1) as u16));
                // Polling is independent of notify/MEM decode. This is the
                // production service reached from the VMM's queue polls.
                let step = if q == 0 {
                    n.core.dev.service_rx(&mut mem, &mut [None; 4])
                } else {
                    n.core
                        .dev
                        .service_tx(&mut mem, &mut n.core.sink, &mut [None; 4])
                };
                let mut violation = None;
                let mut tally = Counts::default();
                match step {
                    Err(error) => {
                        violation = Some(format!("routing service refused valid chain: {error:?}"))
                    }
                    Ok(step) => {
                        let vector = self.vectors[q];
                        let expected = if self.done[q] {
                            None
                        } else if vector == pci::MSIX_VECTOR_NONE {
                            Some(InjectDecision::Unmapped)
                        } else if !self.enabled || !self.mem_decode {
                            Some(InjectDecision::Disabled)
                        } else if self.function_mask || self.masks & (1 << vector) != 0 {
                            Some(InjectDecision::Masked)
                        } else {
                            Some(InjectDecision::Inject {
                                addr: 0xfee00000,
                                data: 0x50 + u32::from(vector),
                            })
                        };
                        if step.chain.is_some() == self.done[q] || step.irq != expected {
                            violation = Some(format!(
                                "MSI-X isolation/disposition q={q} bound={vector} expected={expected:?} actual={step:?}"
                            ));
                        }
                        if step.chain.is_some() {
                            n.done[q] = true;
                            tally.completions = 1;
                        }
                        if matches!(step.irq, Some(InjectDecision::Inject { .. })) {
                            tally.fires = 1;
                        }
                        let expected_pba = (0..2)
                            .filter(|qid| n.done[*qid])
                            .map(|qid| self.vectors[qid])
                            .filter(|v| *v != pci::MSIX_VECTOR_NONE)
                            .filter(|v| {
                                self.enabled
                                    && self.mem_decode
                                    && (self.function_mask || self.masks & (1 << v) != 0)
                            })
                            .fold(0u64, |bits, v| bits | (1 << v));
                        let pba = mem
                            .read_obj_unaligned::<u64>(n.core.dev.transport().msix_pba_gpa())
                            .unwrap();
                        if pba != expected_pba {
                            violation = Some(format!(
                                "cross-vector PBA actual={pba:x} expected={expected_pba:x}"
                            ));
                        }
                    }
                }
                if sibling != format!("{:?}", n.core.dev.transport().queue_engine((q ^ 1) as u16)) {
                    violation = Some("completion altered sibling queue engine".into());
                }
                edges.push((format!("cpu{cpu} poll q={q}"), n, violation, tally));
            }
        }
        edges
    }
}
fn routing() -> Counts {
    let mut total = Counts::default();
    let mut roots = 0;
    for v0 in [0, 1, 2, pci::MSIX_VECTOR_NONE] {
        for v1 in [0, 1, 2, pci::MSIX_VECTOR_NONE] {
            for enabled in [false, true] {
                for mem_decode in [false, true] {
                    for function_mask in [false, true] {
                        for masks in 0..8 {
                            let mut core = Composition::new(0, false, true);
                            let vectors = [v0, v1];
                            // Vector assignment belongs to queue setup, before
                            // enable. Reset and perform the actual setup path.
                            core.dev
                                .io_write(IO + pci::REG_DEVICE_STATUS as u16, 1, 0)
                                .unwrap();
                            setup(core.dev.proof_device(), true, true);
                            for q in 0..2 {
                                enable(
                                    core.dev.proof_device(),
                                    q as u16,
                                    SIZE,
                                    BASES[q],
                                    vectors[q],
                                );
                                post_one(&mut core, q, false, true);
                                let layout = core
                                    .dev
                                    .transport()
                                    .queue_engine(q as u16)
                                    .unwrap()
                                    .layout();
                                GuestMem::new(&mut core.ram)
                                    .write_obj_unaligned::<u16>(layout.used_event_gpa(), 0)
                                    .unwrap();
                            }
                            iow(core.dev.proof_device(), pci::REG_DEVICE_STATUS, 1, 15);
                            core.dev.push_rx(&[0xa5; 16]).unwrap();
                            core.dev
                                .proof_device()
                                .cfg_write(
                                    pci::CAP_MSIX_OFF as u16 + 2,
                                    2,
                                    if enabled { 0x8000 } else { 0 }
                                        | if function_mask { 0x4000 } else { 0 },
                                )
                                .unwrap();
                            core.dev
                                .proof_device()
                                .cfg_write(
                                    pci::CFG_COMMAND as u16,
                                    2,
                                    u32::from(
                                        pci::PCI_COMMAND_IO
                                            | if mem_decode {
                                                pci::PCI_COMMAND_MEM | pci::PCI_COMMAND_BUS_MASTER
                                            } else {
                                                0
                                            },
                                    ),
                                )
                                .unwrap();
                            for vector in 0..3u64 {
                                GuestMem::new(&mut core.ram)
                                    .write_obj_unaligned::<u32>(
                                        MSIX + vector * 16 + 12,
                                        u32::from(masks & (1 << vector) != 0),
                                    )
                                    .unwrap();
                            }
                            let start = Routing {
                                core,
                                vectors,
                                enabled,
                                mem_decode,
                                function_mask,
                                masks,
                                done: [false; 2],
                            };
                            let counts =
                                graph("routing matrix", start, Routing::key, Routing::edges, |m| {
                                    m.done == [true; 2]
                                });
                            total.add(&counts);
                            roots += 1;
                        }
                    }
                }
            }
        }
    }
    println!(
        "routing matrix roots: {roots}; vectors 0/1/2/NONE; MEM/MSI-X/function/entry masks exhaustive"
    );
    total.print("routing aggregate");
    total
}

fn contracts() {
    let core = Composition::new(0, false, true);
    let mut cases = 0;
    for rel in -1i64..=12291 {
        let gpa = NOTIFY.wrapping_add_signed(rel);
        let expected = if rel >= 0 && rel < 8192 && rel % 4096 < 4 {
            Some((rel / 4096) as u16)
        } else {
            None
        };
        assert_eq!(
            core.dev.transport().notify_decode(gpa).ok(),
            expected,
            "notify address {gpa:x}"
        );
        cases += 1;
    }
    println!("notify decode: {cases} cases; 0 queue/address mismatches");
    let mut arithmetic = 0u64;
    for old in [0u16, 1, 65534, 65535] {
        for delta in [0u16, 1, 2, 3, 32767, 32768] {
            for distance in 0..=u16::MAX {
                // Independent integer ring-distance oracle. No production formula
                // is copied into the model; all event residues are enumerated.
                let event = old.wrapping_add(distance);
                let new = old.wrapping_add(delta);
                assert_eq!(
                    vq::vring_need_event(event, new, old),
                    u32::from(distance) < u32::from(delta)
                );
                arithmetic += 1;
            }
        }
    }
    println!(
        "EVENT_IDX arithmetic: {arithmetic} cases; 0 crossing mismatches; all 65536 event residues"
    );
    println!(
        "driver avail_event direction: bound; continuously polled device, driver notification suppression not part of composition"
    );
    fn absent<const N: usize>(dev: &mut VirtioPciDevice<'_, N>, forbidden: u64) {
        assert_eq!(dev.features_offered() & forbidden, 0);
        dev.cfg_write(pci::CFG_BAR0 as u16, 4, u32::from(IO))
            .unwrap();
        dev.cfg_write(pci::CFG_COMMAND as u16, 2, u32::from(pci::PCI_COMMAND_IO))
            .unwrap();
        iow(dev, pci::REG_DEVICE_STATUS, 1, 1);
        iow(dev, pci::REG_DEVICE_STATUS, 1, 3);
        let requested = dev.features_offered() | forbidden;
        iow(dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 0);
        iow(dev, pci::REG_DRIVER_FEATURE, 4, requested as u32);
        iow(dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 1);
        iow(dev, pci::REG_DRIVER_FEATURE, 4, (requested >> 32) as u32);
        assert_eq!(
            dev.io_write(IO + pci::REG_DEVICE_STATUS as u16, 1, 11),
            Err(pci::VirtioPciError::FeaturesRejected)
        );
        assert_eq!(dev.features_accepted(), 0);
        assert_eq!(dev.device_status() & pci::STATUS_FEATURES_OK, 0);
    }
    const BLK: BlkDeviceCfg = BlkDeviceCfg::new(2);
    const NET: NetDeviceCfg = NetDeviceCfg::new([2, 0, 0, 0, 0, 1], 1);
    const RNG: RngDeviceCfg = RngDeviceCfg::new();
    let mut refusals = 0;
    for forbidden in [1u64 << 40, pci::VIRTIO_F_RING_PACKED] {
        absent(
            VirtioBlk::new(&BLK, 4, RAM_LEN as u64).proof_device(),
            forbidden,
        );
        absent(
            VirtioNet::new(&NET, 4, RAM_LEN as u64).proof_device(),
            forbidden,
        );
        absent(
            VirtioRng::new(&RNG, 4, RAM_LEN as u64).proof_device(),
            forbidden,
        );
        absent(
            VirtioConsole::new(cfg(), 4, RAM_LEN as u64).proof_device(),
            forbidden,
        );
        refusals += 4;
    }
    println!(
        "feature absence: {refusals} actual negotiations refused; RING_RESET and RING_PACKED never offered by all four devices"
    );
    let mut ram = vec![0; RAM_LEN];
    let mut mem = GuestMem::new(&mut ram);
    let layout = QueueLayout::compute(2, 0x1000, 0x1100, 0x1200, mem.len()).unwrap();
    let mut e = SplitQueue::new(
        layout,
        QueueFeatures {
            indirect: false,
            event_idx: false,
        },
    );
    desc(&mut mem, 0x1000, 0x1800, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
    desc(&mut mem, 0x1800, 0x1400, 8, 0, 0);
    mem.write_obj_unaligned::<u16>(0x1104, 0).unwrap();
    mem.write_obj_unaligned::<u16>(0x1102, 1).unwrap();
    assert!(matches!(
        e.pop_avail(&mem, &mut [None; 4]),
        Err(vq::VirtqError::IndirectNotNegotiated { .. })
    ));
    assert_eq!(e.last_avail(), 0);
    assert_eq!(e.used_published(), 0);
    assert_eq!(e.used_idx(&mem).unwrap(), 0);
    println!("indirect unnegotiated: refused; avail/used cursors unchanged");
}

fn memory_key(mem: &GuestMem) -> Vec<(usize, u8)> {
    let mut bytes = vec![0; mem.len() as usize];
    mem.copy_out(0, &mut bytes).unwrap();
    sparse(&bytes)
}

fn wrap_cycle() {
    let mut ram = vec![0; 0x2000];
    let mut mem = GuestMem::new(&mut ram);
    let layout = QueueLayout::compute(2, 0, 0x100, 0x200, mem.len()).unwrap();
    let mut engine = SplitQueue::new(
        layout,
        QueueFeatures {
            indirect: false,
            event_idx: true,
        },
    );
    desc(&mut mem, 0, 0x400, 8, 0, 0);
    mem.write_obj_unaligned::<u16>(0x104, 0).unwrap();
    mem.write_obj_unaligned::<u16>(0x106, 0).unwrap();
    for _ in 0..2 {
        let index = engine.last_avail();
        mem.write_obj_unaligned::<u16>(0x102, index.wrapping_add(1))
            .unwrap();
        let chain = engine.pop_avail(&mem, &mut [None; 2]).unwrap().unwrap();
        engine.complete(&mut mem, &chain, 8).unwrap();
        mem.write_obj_unaligned::<u16>(layout.used_event_gpa(), index.wrapping_add(32768))
            .unwrap();
        engine.note_irq_eval();
    }
    let root = format!("{engine:?}/{:?}", memory_key(&mem));
    let mut evaluations = 0;
    for logical in 0..65536u32 {
        let old = engine.used_published();
        mem.write_obj_unaligned::<u16>(0x102, old.wrapping_add(1))
            .unwrap();
        let chain = engine.pop_avail(&mem, &mut [None; 2]).unwrap().unwrap();
        assert_eq!(
            engine.complete(&mut mem, &chain, 8).unwrap(),
            old.wrapping_add(1)
        );
        assert_eq!(engine.used_idx(&mem).unwrap(), (logical + 3) as u16);
        assert_eq!(engine.used_ring(&mem, old).unwrap(), (0, 8));
        for distance in [0u16, 1, 2, 65535, 32767, 32768] {
            mem.write_obj_unaligned::<u16>(layout.used_event_gpa(), old.wrapping_add(distance))
                .unwrap();
            assert_eq!(engine.needs_irq(&mem).unwrap(), distance == 0);
            evaluations += 1;
        }
        engine.note_irq_eval();
        assert!(!engine.needs_irq(&mem).unwrap());
    }
    assert_eq!(
        root,
        format!("{engine:?}/{:?}", memory_key(&mem)),
        "wrap cycle must close on full queue/RAM state"
    );
    println!(
        "used-index wrap cycle: 65536 states; 65536 completion transitions; 0 violations; {evaluations} event decisions; exact full-state closure"
    );
}

#[derive(Clone, Default, Debug)]
struct Backend {
    rng_bytes: usize,
    reads: usize,
    // Coverage is per sector; multiplicity is diagnostic, not payload size.
    sector_reads: BTreeMap<u64, usize>,
    short_sector_read: bool,
    tx: Vec<u8>,
}
impl RngBackend for Backend {
    fn fill(&mut self, dst: &mut [u8]) -> usize {
        dst.fill(0xb6);
        self.rng_bytes += dst.len();
        dst.len()
    }
}
impl NetBackend for Backend {
    fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.tx.extend_from_slice(bytes);
        Ok(())
    }
    fn rx_len(&self) -> usize {
        0
    }
    fn rx_fill(&mut self, _: &mut [u8]) -> usize {
        0
    }
}
impl BlkBackend for Backend {
    fn capacity(&self) -> u64 {
        2
    }
    fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()> {
        dst.fill(0xc7);
        self.reads += dst.len();
        *self.sector_reads.entry(sector).or_default() += 1;
        self.short_sector_read |= dst.len() != 512;
        Ok(())
    }
    fn write(&mut self, _: u64, _: &[u8]) -> Result<(), ()> {
        Err(())
    }
    fn flush(&mut self) -> Result<(), ()> {
        Ok(())
    }
    fn serial(&self) -> &[u8] {
        b"proof"
    }
}
#[derive(Clone, Debug)]
enum Endpoint {
    Blk(VirtioBlk<'static>),
    Net(VirtioNet<'static>),
    Rng(VirtioRng<'static>),
}
impl Endpoint {
    fn new(kind: u8, event: bool, indirect: bool) -> Self {
        static BLK: BlkDeviceCfg = BlkDeviceCfg::new(2);
        static NET: NetDeviceCfg = NetDeviceCfg::new([2, 0, 0, 0, 0, 1], 1);
        static RNG: RngDeviceCfg = RngDeviceCfg::new();
        let mut result = match kind {
            0 => Self::Blk(VirtioBlk::new(&BLK, 4, RAM_LEN as u64)),
            1 => Self::Net(VirtioNet::new(&NET, 4, RAM_LEN as u64)),
            2 => Self::Rng(VirtioRng::new(&RNG, 4, RAM_LEN as u64)),
            _ => unreachable!(),
        };
        macro_rules! configure {
            ($dev:expr,$nq:expr) => {{
                setup($dev.proof_device(), event, indirect);
                for q in 0..$nq {
                    enable($dev.proof_device(), q, 4, BASES[q as usize], q);
                }
                iow($dev.proof_device(), pci::REG_DEVICE_STATUS, 1, 15);
            }};
        }
        match &mut result {
            Self::Blk(d) => configure!(d, 1),
            Self::Net(d) => configure!(d, 2),
            Self::Rng(d) => configure!(d, 1),
        };
        result
    }
    fn qid(&self) -> u16 {
        u16::from(matches!(self, Self::Net(_)))
    }
    fn engine(&self) -> &SplitQueue {
        match self {
            Self::Blk(d) => d.transport().queue_engine(0).unwrap(),
            Self::Net(d) => d.transport().queue_engine(1).unwrap(),
            Self::Rng(d) => d.transport().queue_engine(0).unwrap(),
        }
    }
    fn offered(&self) -> u64 {
        match self {
            Self::Blk(d) => d.transport().features_offered(),
            Self::Net(d) => d.transport().features_offered(),
            Self::Rng(d) => d.transport().features_offered(),
        }
    }
    fn needs_reset(&self) -> bool {
        match self {
            Self::Blk(d) => d.transport().needs_reset(),
            Self::Net(d) => d.transport().needs_reset(),
            Self::Rng(d) => d.transport().needs_reset(),
        }
    }
    fn run(
        &mut self,
        mem: &mut GuestMem,
        backend: &mut Backend,
    ) -> Result<(bool, Option<InjectDecision>), String> {
        let mut scratch = [None; 8];
        let gpa = NOTIFY + u64::from(self.qid()) * 4096;
        match self {
            Self::Blk(d) => d
                .doorbell(mem, gpa, backend, &mut scratch)
                .map(|s| (s.chain.is_some(), s.irq))
                .map_err(|e| format!("{e:?}")),
            Self::Net(d) => d
                .doorbell(mem, gpa, backend, &mut scratch)
                .map(|s| (s.chain.is_some(), s.irq))
                .map_err(|e| format!("{e:?}")),
            Self::Rng(d) => d
                .doorbell(mem, gpa, backend, &mut scratch)
                .map(|s| (s.chain.is_some(), s.irq))
                .map_err(|e| format!("{e:?}")),
        }
    }
    fn prepare(&self, mem: &mut GuestMem, indirect: bool, index: u16) {
        let base = BASES[self.qid() as usize];
        let write = vq::VIRTQ_DESC_F_WRITE;
        let payload = match self {
            Self::Blk(_) => {
                mem.copy_in(base + 0x400, &[0; 16]).unwrap();
                // Poison each new request's output so a stale payload cannot
                // satisfy the per-request sector-coverage oracle.
                mem.copy_in(base + 0x500, &[0; 512]).unwrap();
                mem.write_obj_unaligned::<u8>(base + 0x750, 0xff).unwrap();
                vec![
                    (base + 0x400, 16, 0),
                    (base + 0x500, 256, write),
                    (base + 0x600, 256, write),
                    (base + 0x750, 1, write),
                ]
            }
            Self::Net(_) => {
                mem.copy_in(base + 0x400, &[0; 12]).unwrap();
                mem.copy_in(base + 0x410, &[0xd8; 4]).unwrap();
                vec![
                    (base + 0x400, 12, 0),
                    (base + 0x410, 1, 0),
                    (base + 0x411, 1, 0),
                    (base + 0x412, 2, 0),
                ]
            }
            Self::Rng(_) => vec![
                (base + 0x400, 2, write),
                (base + 0x402, 2, write),
                (base + 0x404, 2, write),
                (base + 0x406, 2, write),
            ],
        };
        let table = if indirect { base + 0x800 } else { base };
        if indirect {
            desc(mem, base, table, 64, vq::VIRTQ_DESC_F_INDIRECT, 0);
        }
        for (i, (addr, len, flags)) in payload.into_iter().enumerate() {
            desc(
                mem,
                table + i as u64 * 16,
                addr,
                len,
                flags | if i < 3 { vq::VIRTQ_DESC_F_NEXT } else { 0 },
                (i + 1) as u16,
            );
        }
        mem.write_obj_unaligned::<u16>(base + 0x104 + u64::from((index - 1) % 4) * 2, 0)
            .unwrap();
        mem.write_obj_unaligned::<u16>(base + 0x102, index).unwrap();
    }
    fn validate(&self, mem: &GuestMem, backend: &Backend, count: usize) -> bool {
        let base = BASES[self.qid() as usize];
        match self {
            Self::Blk(_) => {
                backend.sector_reads.len() == 1
                    && backend.sector_reads.get(&0).is_some_and(|reads| *reads > 0)
                    && !backend.short_sector_read
                    && mem.read_obj_unaligned::<u8>(base + 0x750).unwrap() == 0
                    && (0..512u64)
                        .all(|i| mem.read_obj_unaligned::<u8>(base + 0x500 + i).unwrap() == 0xc7)
            }
            Self::Net(_) => backend.tx == vec![0xd8; count * 4],
            Self::Rng(_) => {
                backend.rng_bytes == count * 8
                    && (0..8u64)
                        .all(|i| mem.read_obj_unaligned::<u8>(base + 0x400 + i).unwrap() == 0xb6)
            }
        }
    }
}
#[derive(Clone)]
struct Device {
    dev: Endpoint,
    ram: Vec<u8>,
    backend: Backend,
    indirect: bool,
    malformed: bool,
    phase: u8,
}
impl Device {
    fn new(kind: u8, indirect: bool, malformed: bool) -> Self {
        let dev = Endpoint::new(kind, true, true);
        let mut ram = vec![0; RAM_LEN];
        let mut mem = GuestMem::new(&mut ram);
        table(&mut mem);
        mem.write_obj_unaligned::<u16>(dev.engine().layout().used_event_gpa(), 1)
            .unwrap();
        Self {
            dev,
            ram,
            backend: Backend::default(),
            indirect,
            malformed,
            phase: 0,
        }
    }
    fn key(&self) -> String {
        format!(
            "{:?}/{:?}/{:?}",
            self.dev,
            sparse(&self.ram),
            (&self.backend, self.indirect, self.malformed, self.phase)
        )
    }
    fn edges(&self) -> Vec<(String, Self, Option<String>, Counts)> {
        if self.phase == 6 {
            return Vec::new();
        }
        let mut edges = Vec::new();
        for cpu in 0..2 {
            let mut n = self.clone();
            let mut mem = GuestMem::new(&mut n.ram);
            let mut tally = Counts::default();
            let mut violation = None;
            match self.phase {
                0 | 3 => {
                    n.backend.sector_reads.clear();
                    let index = if self.malformed || self.phase == 0 {
                        1
                    } else {
                        2
                    };
                    n.dev.prepare(&mut mem, self.indirect, index);
                    if self.malformed && self.phase == 0 {
                        let base = BASES[n.dev.qid() as usize];
                        mem.write_obj_unaligned::<u16>(base + 12, 0x8).unwrap();
                    }
                }
                1 | 4 => {
                    let step = n.dev.run(&mut mem, &mut n.backend);
                    if self.malformed {
                        tally.rejects = 1;
                        if step.is_ok()
                            || !n.dev.needs_reset()
                            || n.dev.engine().used_published() != 0
                            || n.dev.engine().last_avail() != 0
                            || n.dev.engine().used_idx(&mem).unwrap() != 0
                            || n.backend.rng_bytes != 0
                            || n.backend.reads != 0
                            || !n.backend.tx.is_empty()
                        {
                            violation =
                                Some(format!("latched malformed endpoint serviced: {step:?}"));
                        }
                    } else {
                        let expected = if self.phase == 1 {
                            None
                        } else {
                            Some(InjectDecision::Inject {
                                addr: 0xfee00000,
                                data: 0x50 + u32::from(n.dev.qid()),
                            })
                        };
                        if step != Ok((true, expected)) {
                            violation = Some(format!(
                                "endpoint completion expected={expected:?} actual={step:?}"
                            ));
                        }
                        tally.completions = 1;
                        if self.phase == 1 {
                            tally.suppressed = 1;
                        } else {
                            tally.fires = 1;
                        }
                    }
                }
                2 | 5 => {
                    if !self.malformed {
                        let count = if self.phase == 2 { 1 } else { 2 };
                        let e = n.dev.engine();
                        let len = match n.dev {
                            Endpoint::Blk(_) => 513,
                            Endpoint::Net(_) => 0,
                            Endpoint::Rng(_) => 8,
                        };
                        if e.used_published() != count as u16
                            || e.used_idx(&mem).unwrap() != count as u16
                            || e.used_ring(&mem, count as u16 - 1).unwrap() != (0, len)
                            || !n.dev.validate(&mem, &n.backend, count)
                        {
                            violation = Some("endpoint payload/index conservation".into());
                        }
                    }
                }
                _ => unreachable!(),
            }
            n.phase += 1;
            edges.push((
                format!(
                    "cpu{cpu} endpoint phase={} malformed={}",
                    self.phase, self.malformed
                ),
                n,
                violation,
                tally,
            ));
        }
        edges
    }
}
fn devices() -> Counts {
    let mut total = Counts::default();
    for kind in 0..3 {
        for indirect in [false, true] {
            for malformed in [false, true] {
                let name = format!("device kind={kind} indirect={indirect} malformed={malformed}");
                let counts = graph(
                    &name,
                    Device::new(kind, indirect, malformed),
                    Device::key,
                    Device::edges,
                    |m| m.phase == 6,
                );
                counts.print(&name);
                total.add(&counts);
            }
        }
    }
    total.print("devices aggregate");
    total
}

fn main() {
    let scenario = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let mut result = Counts::default();
    match scenario.as_str() {
        "composition" => {
            result.add(&composition());
        }
        "reset" => {
            result.add(&resets());
        }
        "rejection" => {
            result.add(&rejection());
        }
        "leg" => {
            result.add(&leg());
        }
        "routing" => {
            result.add(&routing());
        }
        "contracts" => {
            contracts();
        }
        "wrap" => {
            wrap_cycle();
        }
        "devices" => {
            result.add(&devices());
        }
        "all" => {
            result.add(&composition());
            result.add(&resets());
            result.add(&rejection());
            result.add(&leg());
            result.add(&routing());
            contracts();
            wrap_cycle();
            result.add(&devices());
        }
        other => panic!("unknown scenario {other}"),
    }
    if result.violations != 0 || result.progress_failures != 0 {
        std::process::exit(2);
    }
}
