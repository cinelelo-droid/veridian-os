//! Host-controlled VM-entry transaction model. The frozen vector-only door
//! does not expose this typed interface; hardware entry remains kernel-owned.
#![forbid(unsafe_code)]

pub const CPUS: usize = 2;
pub const CAPACITY: usize = 4;
const VALID: u32 = 1 << 31;
const ERROR: u32 = 1 << 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
    External = 0,
    Nmi = 2,
    Hardware = 3,
    SoftwareInterrupt = 4,
    PrivilegedSoftware = 5,
    SoftwareException = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub class: Class,
    pub vector: u8,
    pub error: Option<u32>,
    pub length: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Encoding {
    pub information: u32,
    pub error: u32,
    pub length: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Reserved,
    Vector,
    ErrorCode,
    Length,
    Cpu,
    Full,
    SerialExhausted,
    Busy,
    ReadFailed,
    NoEntry,
    UnsupportedNmiVectoring,
}

pub const fn carries_error(vector: u8) -> bool {
    matches!(vector, 8 | 10..=14 | 17 | 21)
}

impl Event {
    pub fn validate(self, protected: bool) -> Result<(), Refusal> {
        let vector_ok = match self.class {
            Class::External => self.vector >= 16,
            Class::Nmi => self.vector == 2,
            Class::Hardware => matches!(self.vector, 0..=14 | 16..=21) && self.vector != 2,
            Class::SoftwareInterrupt => true,
            Class::PrivilegedSoftware => self.vector == 1,
            Class::SoftwareException => matches!(self.vector, 3 | 4),
        };
        if !vector_ok {
            return Err(Refusal::Vector);
        }
        let needs_error = self.class == Class::Hardware && protected && carries_error(self.vector);
        if self.error.is_some() != needs_error
            || (self.vector == 8 && self.error.is_some_and(|e| e != 0))
            || self.error.is_some_and(|e| e > 0xffff)
        {
            return Err(Refusal::ErrorCode);
        }
        let software = matches!(
            self.class,
            Class::SoftwareInterrupt | Class::PrivilegedSoftware | Class::SoftwareException
        );
        if (software && !(1..=15).contains(&self.length)) || (!software && self.length != 0) {
            return Err(Refusal::Length);
        }
        Ok(())
    }

    pub fn encode(self, protected: bool) -> Result<Encoding, Refusal> {
        self.validate(protected)?;
        Ok(Encoding {
            information: VALID
                | (self.class as u32) << 8
                | self.vector as u32
                | if self.error.is_some() { ERROR } else { 0 },
            error: self.error.unwrap_or(0),
            length: self.length as u32,
        })
    }

    pub fn decode(word: Encoding, protected: bool) -> Result<Option<Self>, Refusal> {
        if word.information & VALID == 0 {
            return Ok(None); // Other fields are architecturally ignored.
        }
        if word.information & !(VALID | ERROR | 0x7ff) != 0 {
            return Err(Refusal::Reserved);
        }
        let class = match (word.information >> 8) & 7 {
            0 => Class::External,
            2 => Class::Nmi,
            3 => Class::Hardware,
            4 => Class::SoftwareInterrupt,
            5 => Class::PrivilegedSoftware,
            6 => Class::SoftwareException,
            _ => return Err(Refusal::Reserved),
        };
        let software = matches!(
            class,
            Class::SoftwareInterrupt | Class::PrivilegedSoftware | Class::SoftwareException
        );
        let length = if software {
            u8::try_from(word.length).map_err(|_| Refusal::Length)?
        } else {
            0 // VM-entry instruction length is ignored for these classes.
        };
        let event = Self {
            class,
            vector: word.information as u8,
            error: (word.information & ERROR != 0).then_some(word.error),
            length,
        };
        event.validate(protected)?;
        Ok(Some(event))
    }

    fn rank(self) -> u8 {
        match self.class {
            Class::Nmi => 1,
            Class::External => 2,
            _ => 0, // Synchronous faults/traps before asynchronous events.
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guest {
    pub flags: u64,
    pub shadow: u64,
    pub protected: bool,
    pub readable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Windows {
    pub interrupt: bool,
    pub nmi: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub serial: u64,
    pub cpu: usize,
    pub event: Event,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub token: Option<Token>,
    pub encoding: Encoding,
    pub windows: Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prepared {
    Kick,
    Entry(Entry),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered,
    EntryFailed,
    Vectoring,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pending: [[Option<Token>; CAPACITY]; CPUS],
    entry: [Option<Entry>; CPUS],
    replay: [Option<u64>; CPUS],
    kick: [bool; CPUS],
    nmi_active: [bool; CPUS],
    next_serial: u64,
    pub interrupt_window: bool,
    pub virtual_nmi_window: bool,
}

impl Model {
    pub const fn new(interrupt_window: bool, virtual_nmi_window: bool) -> Self {
        Self {
            pending: [[None; CAPACITY]; CPUS],
            entry: [None; CPUS],
            replay: [None; CPUS],
            kick: [false; CPUS],
            nmi_active: [false; CPUS],
            next_serial: 0,
            interrupt_window,
            virtual_nmi_window,
        }
    }

    pub fn pending(&self, cpu: usize) -> Option<&[Option<Token>; CAPACITY]> {
        self.pending.get(cpu)
    }

    pub fn active(&self, cpu: usize) -> Option<Entry> {
        self.entry.get(cpu).copied().flatten()
    }

    pub fn nmi_active(&self, cpu: usize) -> Option<bool> {
        self.nmi_active.get(cpu).copied()
    }

    pub fn kick_pending(&self, cpu: usize) -> Option<bool> {
        self.kick.get(cpu).copied()
    }

    pub fn stage(&mut self, cpu: usize, event: Event, protected: bool) -> Result<Token, Refusal> {
        event.validate(protected)?;
        let queue = self.pending.get_mut(cpu).ok_or(Refusal::Cpu)?;
        let slot = queue
            .iter_mut()
            .find(|s| s.is_none())
            .ok_or(Refusal::Full)?;
        let next = self
            .next_serial
            .checked_add(1)
            .ok_or(Refusal::SerialExhausted)?;
        let token = Token {
            serial: self.next_serial,
            cpu,
            event,
        };
        *slot = Some(token);
        self.next_serial = next;
        Ok(token)
    }

    pub fn kick(&mut self, cpu: usize) -> Result<(), Refusal> {
        *self.kick.get_mut(cpu).ok_or(Refusal::Cpu)? = true;
        Ok(())
    }

    pub fn iret(&mut self, cpu: usize) -> Result<(), Refusal> {
        *self.nmi_active.get_mut(cpu).ok_or(Refusal::Cpu)? = false;
        Ok(())
    }

    pub fn injectable(&self, cpu: usize, event: Event, guest: Guest) -> bool {
        if cpu >= CPUS || !guest.readable {
            return false;
        }
        match event.class {
            Class::External => guest.flags & 0x200 != 0 && guest.shadow & 3 == 0,
            // Keep the conservative VMX/KVM STI gate; some processors
            // reject NMI entry during STI blocking.
            Class::Nmi => guest.shadow & 0xb == 0 && !self.nmi_active[cpu],
            Class::Hardware | Class::PrivilegedSoftware if event.vector == 1 => {
                guest.shadow & 2 == 0
            }
            _ => true,
        }
    }

    pub fn prepare(&mut self, cpu: usize, guest: Guest) -> Result<Prepared, Refusal> {
        if cpu >= CPUS {
            return Err(Refusal::Cpu);
        }
        // Even a refused/busy entry consumes its wake request. Events are
        // held separately and are removed only after successful delivery.
        let kicked = core::mem::take(&mut self.kick[cpu]);
        if self.entry[cpu].is_some() {
            return Err(Refusal::Busy);
        }
        if kicked && self.pending[cpu].iter().all(Option::is_none) {
            return Ok(Prepared::Kick);
        }
        if !guest.readable {
            return Err(Refusal::ReadFailed);
        }
        let queue = &self.pending[cpu];
        let windows = Windows {
            interrupt: self.interrupt_window
                && queue.iter().flatten().any(|t| {
                    t.event.class == Class::External && !self.injectable(cpu, t.event, guest)
                }),
            nmi: self.virtual_nmi_window
                && queue
                    .iter()
                    .flatten()
                    .any(|t| t.event.class == Class::Nmi && !self.injectable(cpu, t.event, guest)),
        };
        let token = if let Some(serial) = self.replay[cpu] {
            queue
                .iter()
                .flatten()
                .find(|t| t.serial == serial)
                .filter(|t| self.injectable(cpu, t.event, guest))
                .copied()
        } else {
            queue
                .iter()
                .flatten()
                .filter(|t| self.injectable(cpu, t.event, guest))
                .min_by_key(|t| (t.event.rank(), t.serial))
                .copied()
        };
        let encoding = match token {
            Some(t) => t.event.encode(guest.protected)?,
            None => Encoding::default(),
        };
        let entry = Entry {
            token,
            encoding,
            windows,
        };
        self.entry[cpu] = Some(entry);
        Ok(Prepared::Entry(entry))
    }

    pub fn finish(&mut self, cpu: usize, outcome: Outcome) -> Result<Option<Token>, Refusal> {
        let entry = self
            .entry
            .get(cpu)
            .copied()
            .ok_or(Refusal::Cpu)?
            .ok_or(Refusal::NoEntry)?;
        if outcome == Outcome::Vectoring && entry.token.is_some_and(|t| t.event.class == Class::Nmi)
        {
            // NMI-unblocking-on-fault and nested-exception escalation need
            // guest delivery state. Refuse, keeping the entire armed entry.
            return Err(Refusal::UnsupportedNmiVectoring);
        }
        self.entry[cpu] = None;
        let Some(token) = entry.token else {
            return Ok(None);
        };
        if outcome == Outcome::Delivered {
            let slot = self.pending[cpu]
                .iter_mut()
                .find(|s| s.is_some_and(|t| t.serial == token.serial))
                .expect("armed token remains pending");
            *slot = None;
            self.replay[cpu] = None;
            if token.event.class == Class::Nmi {
                self.nmi_active[cpu] = true;
            }
            Ok(Some(token))
        } else {
            if outcome == Outcome::Vectoring {
                self.replay[cpu] = Some(token.serial);
            }
            Ok(None)
        }
    }
}
