//! Standalone production-executed BFS for EXT-VIRTIO-QUEUE-CORRECTNESS stop (b).
//! This refutes the requested avail_event -> completion-interrupt implication.
//! It does not substitute a corrected invariant or claim the other products.
//!
//! Compile from the repository with rustc --edition=2021 -O this-file -o OUTPUT.
//! Production files are imported verbatim; no transition bodies are rewritten.
#![allow(dead_code)]

#[path = "../../vmm_smoke/src/virtio/guestmem.rs"]
mod guestmem;
#[path = "../../vmm_smoke/src/virtio/pci.rs"]
mod pci;
#[path = "../../vmm_smoke/src/virtio/queue.rs"]
mod queue;

use guestmem::GuestMem;
use pci::{InjectDecision, VirtioPciDevice};
use std::collections::{HashSet, VecDeque};

const RAM_LEN: usize = 0x10000;
const IO: u16 = 0xc000;
const NOTIFY: u64 = 0x8000_0000;
const DESC: u64 = 0x1000;
const AVAIL: u64 = 0x2000;
const USED: u64 = 0x3000;
const PAYLOAD: u64 = 0x4000;
const MSIX: u64 = 0x8000;
const QSIZE: u16 = 8;

#[derive(Clone, Copy, Debug)]
enum Action {
    DriverSetsUsedEvent1,
    DeviceSetsAvailEvent1,
    DriverWritesDescriptor,
    DriverPublishesAvail,
    NotifyCpu0,
    NotifyCpu1,
}

const ACTIONS: [Action; 6] = [
    Action::DriverSetsUsedEvent1,
    Action::DeviceSetsAvailEvent1,
    Action::DriverWritesDescriptor,
    Action::DriverPublishesAvail,
    Action::NotifyCpu0,
    Action::NotifyCpu1,
];

struct Machine {
    dev: VirtioPciDevice<'static, 2>,
    ram: Vec<u8>,
    used_event_changed: bool,
    avail_event_changed: bool,
    descriptor_written: bool,
    avail_published: bool,
    injections: u8,
}

#[derive(Debug)]
struct Observation {
    old_used: u16,
    new_used: u16,
    used_event: u16,
    avail_event: u16,
    irq: Option<InjectDecision>,
}

impl Observation {
    fn violates_requested_invariant(&self) -> bool {
        // One-entry transitions: crossing an event means writing that slot.
        // Part B.3 requires an interrupt when the *avail_event* slot is used.
        self.old_used == self.avail_event && self.irq.is_none()
    }

    fn violates_spec_direction(&self) -> bool {
        // Split-ring spec: a completion at slot used_event requires an IRQ.
        // This independent oracle does not call production vring_need_event.
        (self.old_used == self.used_event) != self.irq.is_some()
    }
}

fn iow(dev: &mut VirtioPciDevice<'static, 2>, reg: usize, size: u8, value: u32) {
    dev.io_write(IO + reg as u16, size, value).unwrap();
}

impl Machine {
    fn new() -> Self {
        let mut dev = VirtioPciDevice::new(0x1041, 0x020000, &[], 0, QSIZE, RAM_LEN as u64);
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
            u32::from(pci::PCI_COMMAND_IO | pci::PCI_COMMAND_MEM),
        )
        .unwrap();
        dev.cfg_write(pci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        iow(&mut dev, pci::REG_DEVICE_STATUS, 1, 1);
        iow(&mut dev, pci::REG_DEVICE_STATUS, 1, 3);
        iow(&mut dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 0);
        iow(
            &mut dev,
            pci::REG_DRIVER_FEATURE,
            4,
            pci::VIRTIO_F_EVENT_IDX as u32,
        );
        iow(&mut dev, pci::REG_DRIVER_FEATURE_SELECT, 4, 1);
        iow(&mut dev, pci::REG_DRIVER_FEATURE, 4, 1);
        iow(&mut dev, pci::REG_DEVICE_STATUS, 1, 11);
        assert!(dev.features_ok());
        assert_eq!(
            dev.features_accepted(),
            pci::VIRTIO_F_VERSION_1 | pci::VIRTIO_F_EVENT_IDX
        );
        iow(&mut dev, pci::REG_QUEUE_SELECT, 2, 0);
        iow(&mut dev, pci::REG_QUEUE_SIZE, 2, u32::from(QSIZE));
        iow(&mut dev, pci::REG_QUEUE_MSIX_VECTOR, 2, 1);
        for (reg, addr) in [
            (pci::REG_QUEUE_DESC, DESC),
            (pci::REG_QUEUE_AVAIL, AVAIL),
            (pci::REG_QUEUE_USED, USED),
        ] {
            iow(&mut dev, reg, 4, addr as u32);
            iow(&mut dev, reg + 4, 4, (addr >> 32) as u32);
        }
        iow(&mut dev, pci::REG_QUEUE_ENABLE, 2, 1);
        iow(&mut dev, pci::REG_DEVICE_STATUS, 1, 15);
        let mut ram = vec![0; RAM_LEN];
        let mut mem = GuestMem::new(&mut ram);
        for vector in 0..3u64 {
            mem.write_obj_unaligned::<u64>(MSIX + vector * 16, 0xfee0_0000)
                .unwrap();
            mem.write_obj_unaligned::<u32>(MSIX + vector * 16 + 8, 0x50 + vector as u32)
                .unwrap();
            mem.write_obj_unaligned::<u32>(MSIX + vector * 16 + 12, 0)
                .unwrap();
        }
        Self {
            dev,
            ram,
            used_event_changed: false,
            avail_event_changed: false,
            descriptor_written: false,
            avail_published: false,
            injections: 0,
        }
    }

    fn apply(&mut self, action: Action) -> Option<Option<Observation>> {
        let mut mem = GuestMem::new(&mut self.ram);
        let layout = self.dev.queue_engine(0).unwrap().layout();
        match action {
            Action::DriverSetsUsedEvent1 if !self.used_event_changed => {
                mem.write_obj_unaligned::<u16>(layout.used_event_gpa(), 1)
                    .unwrap();
                self.used_event_changed = true;
            }
            Action::DeviceSetsAvailEvent1 if !self.avail_event_changed => {
                self.dev
                    .queue_engine(0)
                    .unwrap()
                    .set_avail_event(&mut mem, 1)
                    .unwrap();
                self.avail_event_changed = true;
            }
            Action::DriverWritesDescriptor if !self.descriptor_written => {
                mem.copy_in(
                    DESC,
                    &queue::encode_desc(PAYLOAD, 16, queue::VIRTQ_DESC_F_WRITE, 0),
                )
                .unwrap();
                self.descriptor_written = true;
            }
            Action::DriverPublishesAvail if self.descriptor_written && !self.avail_published => {
                mem.write_obj_unaligned::<u16>(AVAIL + 4, 0).unwrap();
                mem.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();
                self.avail_published = true;
            }
            Action::NotifyCpu0 | Action::NotifyCpu1 => {
                // Both exit streams reach the same serialized VMM machine.
                // Early/repeated notifies poll an empty ring; they cannot invent work.
                let old_used = self.dev.queue_engine(0).unwrap().used_published();
                let result = self
                    .dev
                    .service_doorbell(&mem, NOTIFY, &mut [None; 8])
                    .unwrap();
                assert_eq!(result.qid, 0);
                if let Some(chain) = result.chain {
                    let used_event = mem
                        .read_obj_unaligned::<u16>(layout.used_event_gpa())
                        .unwrap();
                    let avail_event = mem
                        .read_obj_unaligned::<u16>(layout.avail_event_gpa())
                        .unwrap();
                    // The writable bytes are filled before publishing their completion.
                    mem.copy_in(PAYLOAD, &[0x5a; 16]).unwrap();
                    let new_used = self
                        .dev
                        .queue_engine_mut(0)
                        .unwrap()
                        .complete(&mut mem, &chain, 16)
                        .unwrap();
                    let irq = self.dev.raise_queue_irq(&mut mem, 0).unwrap();
                    if let Some(decision) = irq {
                        assert_eq!(
                            decision,
                            InjectDecision::Inject {
                                addr: 0xfee0_0000,
                                data: 0x51
                            }
                        );
                        self.injections += 1;
                    }
                    assert_eq!(old_used, 0);
                    assert_eq!(new_used, 1);
                    assert_eq!(mem.read_obj_unaligned::<u16>(USED + 2).unwrap(), 1);
                    assert_eq!(mem.read_obj_unaligned::<u32>(USED + 4).unwrap(), 0);
                    assert_eq!(mem.read_obj_unaligned::<u32>(USED + 8).unwrap(), 16);
                    assert!(!self.dev.needs_reset());
                    return Some(Some(Observation {
                        old_used,
                        new_used,
                        used_event,
                        avail_event,
                        irq,
                    }));
                }
            }
            _ => return None,
        }
        Some(None)
    }

    fn key(&self) -> String {
        // No quotient drops production state: include full device Debug and
        // every RAM byte, plus protocol flags and observed interrupt count.
        format!(
            "{:?}/{:?}/{:?}",
            self.dev,
            self.ram,
            (
                self.used_event_changed,
                self.avail_event_changed,
                self.descriptor_written,
                self.avail_published,
                self.injections
            )
        )
    }
}

fn replay(path: &[Action]) -> Machine {
    let mut machine = Machine::new();
    for &action in path {
        assert!(machine.apply(action).is_some());
    }
    machine
}

fn main() {
    let initial = Machine::new();
    let mut seen = HashSet::from([initial.key()]);
    let mut todo = VecDeque::from([Vec::<Action>::new()]);
    let (mut edges, mut completions, mut requested_violations, mut spec_violations) = (0, 0, 0, 0);
    let mut first_witness = None;
    while let Some(path) = todo.pop_front() {
        for action in ACTIONS {
            let mut machine = replay(&path);
            let Some(observation) = machine.apply(action) else {
                continue;
            };
            edges += 1;
            let mut next_path = path.clone();
            next_path.push(action);
            if let Some(observation) = observation {
                completions += 1;
                if observation.violates_spec_direction() {
                    spec_violations += 1;
                }
                if observation.violates_requested_invariant() {
                    requested_violations += 1;
                    if first_witness.is_none() {
                        first_witness = Some((next_path.clone(), observation));
                    }
                }
            }
            if seen.insert(machine.key()) {
                assert!(
                    seen.len() <= 256,
                    "finite product exceeded its explicit bound"
                );
                todo.push_back(next_path);
            }
        }
    }
    assert!(
        requested_violations > 0,
        "the requested invariant was not refuted"
    );
    assert_eq!(
        spec_violations, 0,
        "production violated EVENT_IDX's field direction"
    );
    println!("event-direction BFS: {} states; {edges} transitions; {completions} completion edges; {requested_violations} requested-invariant violations; {spec_violations} spec-direction violations", seen.len());
    let (path, observation) = first_witness.unwrap();
    println!(
        "shortest witness ({} transitions after legal negotiation/queue enable):",
        path.len()
    );
    for (index, action) in path.iter().enumerate() {
        println!("  {}: {action:?}", index + 1);
    }
    println!("  completion observation: {observation:?}");
    println!("STOP (b): completion IRQ reads used_event; avail_event controls driver kicks. No production fix or replacement invariant applied.");
}
