//! Guest APIC bus. This state is private to one VM, never the row-56 shadow.
//! Callers serialize it under the VM's bus lock; no sibling vCPU latch is taken.

pub const MAX_APICS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pending {
    pub irr: [u64; 4],
    pub isr: [u64; 4],
    pub nmi: bool,
}

impl Pending {
    pub const fn new() -> Self {
        Self {
            irr: [0; 4],
            isr: [0; 4],
            nmi: false,
        }
    }

    fn set(bits: &mut [u64; 4], vector: u8) {
        bits[usize::from(vector) / 64] |= 1 << (vector % 64);
    }

    fn highest(bits: &[u64; 4]) -> Option<u8> {
        for word in (0..4).rev() {
            if bits[word] != 0 {
                return Some((word * 64 + 63 - bits[word].leading_zeros() as usize) as u8);
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Local {
    pub pending: Pending,
    pub icr_high: u32,
    pub ldr: u32,
    pub dfr: u32,
    pub tpr: u8,
    pub enabled: bool,
    pub waiting: bool,
    pub halted: bool,
    pub timer_lvt: u32,
    pub deadline: u64,
    pub timer_initial: u64,
    pub timer_current: u64,
    pub timer_divide: u32,
}

impl Local {
    pub const fn new() -> Self {
        Self {
            pending: Pending::new(),
            icr_high: 0,
            ldr: 0,
            dfr: u32::MAX,
            tpr: 0,
            enabled: false,
            waiting: false,
            halted: false,
            timer_lvt: 1 << 16,
            deadline: 0,
            timer_initial: 0,
            timer_current: 0,
            timer_divide: 0,
        }
    }

    pub fn ppr(&self) -> u8 {
        self.tpr
            .max(Pending::highest(&self.pending.isr).unwrap_or(0) & 0xf0)
    }

    /// Deadline time is the guest's unoffset TSC. A masked expiration
    /// discards the event; neither an LVT edit nor a sibling can retarget it.
    pub fn tick_deadline(&mut self, now: u64) {
        let mode = (self.timer_lvt >> 17) & 3;
        let expired = if mode == 2 {
            if self.deadline == 0 || now < self.deadline {
                return;
            }
            self.deadline = 0;
            true
        } else {
            if mode == 3 || self.timer_current == 0 || self.timer_initial == 0 {
                return;
            }
            let bits = self.timer_divide & 0xb;
            let divisor = match bits {
                0 => 2,
                1 => 4,
                2 => 8,
                3 => 16,
                8 => 32,
                9 => 64,
                10 => 128,
                _ => 1,
            };
            // Same named virtual service clock as the existing LAPIC model.
            let debit = 2_500_000 / divisor;
            if self.timer_current > debit {
                self.timer_current -= debit;
                false
            } else {
                self.timer_current = if mode == 1 {
                    self.timer_initial - (debit - self.timer_current) % self.timer_initial
                } else {
                    0
                };
                true
            }
        };
        let vector = self.timer_lvt as u8;
        if expired && self.enabled && self.timer_lvt & (1 << 16) == 0 && vector >= 16 {
            Pending::set(&mut self.pending.irr, vector);
        }
    }

    pub fn peek(&self, flags: u64, interruptibility: u64) -> Option<Event> {
        if self.waiting {
            return None;
        }
        if self.pending.nmi && interruptibility & (2 | 8) == 0 {
            return Some(Event::Nmi);
        }
        if !self.enabled || flags & 0x200 == 0 || interruptibility & 3 != 0 {
            return None;
        }
        let vector = Pending::highest(&self.pending.irr)?;
        if vector & 0xf0 <= self.ppr() & 0xf0 {
            return None;
        }
        Some(Event::Fixed(vector))
    }

    /// Claim before entry. A same-vector ICR during entry can now set IRR again.
    pub fn take(&mut self, flags: u64, interruptibility: u64) -> Option<Event> {
        let event = self.peek(flags, interruptibility)?;
        match event {
            Event::Nmi => self.pending.nmi = false,
            Event::Fixed(vector) => {
                self.pending.irr[usize::from(vector) / 64] &= !(1 << (vector % 64));
            }
        }
        Some(event)
    }

    /// An instruction-level or guest-state entry failure has accepted no event.
    pub fn failed(&mut self, event: Event) {
        match event {
            Event::Nmi => self.pending.nmi = true,
            Event::Fixed(vector) => Pending::set(&mut self.pending.irr, vector),
        }
    }

    pub fn accepted(&mut self, event: Event) {
        if let Event::Fixed(vector) = event {
            Pending::set(&mut self.pending.isr, vector);
        }
    }

    /// Retire the highest in-service vector. The returned vector is
    /// the one the EOI dropped (F-IRQ-6) -- the IOAPIC remote-IRR
    /// clear and level retrigger at the VMM ride its identity.
    pub fn eoi(&mut self) -> Option<u8> {
        let vector = Pending::highest(&self.pending.isr)?;
        self.pending.isr[usize::from(vector) / 64] &= !(1 << (vector % 64));
        Some(vector)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Fixed(u8),
    Nmi,
}

impl Event {
    pub fn encoding(self) -> u64 {
        (1 << 31)
            | match self {
                Self::Fixed(vector) => u64::from(vector),
                Self::Nmi => 0x202,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Delivered(u16),
    Init(u16),
    InitDeassert,
    Sipi(u16, u8),
    Unresolved,
    Unsupported,
    Illegal,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Bus {
    pub populated: u16,
    pub local: [Local; MAX_APICS],
}

impl Bus {
    pub const fn new() -> Self {
        Self {
            populated: 0,
            local: [Local::new(); MAX_APICS],
        }
    }

    pub fn reset_target(&mut self, target: usize) {
        self.local[target] = Local::new();
        self.local[target].waiting = true;
    }

    pub fn release_target(&mut self, target: usize) {
        self.local[target].waiting = false;
    }

    /// Physical APIC IDs equal the owning VM's table slots. xAPIC 0xff is
    /// physical broadcast; x2APIC uses 0xffffffff. Logical flat xAPIC and
    /// x2APIC cluster membership are decoded per recipient, never per sender.
    pub fn targets(&self, sender: usize, value: u64, x2: bool, populated: u16) -> Option<u16> {
        if sender >= MAX_APICS {
            return None;
        }
        let low = value as u32;
        match (low >> 18) & 3 {
            1 => return Some(populated & (1 << sender)),
            2 => return Some(populated),
            3 => return Some(populated & !(1 << sender)),
            _ => {}
        }
        let destination = if x2 {
            (value >> 32) as u32
        } else {
            (value >> 56) as u32
        };
        if low & (1 << 11) == 0 {
            let broadcast = if x2 { u32::MAX } else { 0xff };
            return Some(if destination == broadcast {
                populated
            } else if destination < MAX_APICS as u32 {
                populated & (1 << destination)
            } else {
                0
            });
        }
        let mut targets = 0;
        for target in 0..MAX_APICS {
            if populated & (1 << target) == 0 {
                continue;
            }
            let local = &self.local[target];
            let hit = if x2 {
                let ldr = ((target as u32 >> 4) << 16) | (1 << (target & 15));
                destination >> 16 == ldr >> 16 && destination & ldr & 0xffff != 0
            } else {
                if local.dfr >> 28 != 0xf {
                    return None;
                }
                destination & (local.ldr >> 24) != 0
            };
            if hit {
                targets |= 1 << target;
            }
        }
        Some(targets)
    }

    /// Every ICR-low write is a send, including repeated identical operands.
    /// No fixed/NMI send writes a startup fence or any VM broadcast shadow.
    pub fn send(&mut self, sender: usize, value: u64, x2: bool, populated: u16) -> Disposition {
        let low = value as u32;
        let mode = (low >> 8) & 7;
        let vector = low as u8;
        if mode == 3 || ((mode == 0 || mode == 1) && vector < 16) {
            return Disposition::Illegal;
        }
        if mode == 5 && low & (1 << 15) != 0 && low & (1 << 14) == 0 {
            return Disposition::InitDeassert;
        }
        let Some(mut targets) = self.targets(sender, value, x2, populated) else {
            return Disposition::Unresolved;
        };
        match mode {
            5 => return Disposition::Init(targets),
            6 => return Disposition::Sipi(targets, vector),
            0 | 1 | 4 => {}
            _ => return Disposition::Unsupported,
        }
        if mode == 1 && targets != 0 {
            let winner = (0..MAX_APICS)
                .filter(|t| targets & (1 << t) != 0)
                .min_by_key(|t| (self.local[*t].ppr(), *t))
                .unwrap();
            targets = 1 << winner;
        }
        for target in 0..MAX_APICS {
            if targets & (1 << target) == 0 {
                continue;
            }
            match mode {
                4 => self.local[target].pending.nmi = true,
                _ => Pending::set(&mut self.local[target].pending.irr, vector),
            }
        }
        Disposition::Delivered(targets)
    }
}
