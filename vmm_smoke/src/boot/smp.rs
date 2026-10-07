use super::consumer;

pub const AP_SLOT: u64 = 9;
pub const AP_ID: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Absent,
    WaitSipi,
    Active,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    ColdInit,
    Start(u8),
    SelectiveResetDecision,
    TargetedInterruptDecision,
    UnresolvedDestination,
}

pub struct Startup {
    pub phase: Phase,
    pub icr: u64,
    pub init: u64,
    pub deassert: u64,
    pub sipi: u64,
    pub dropped: u64,
    pub remote: u64,
    pub vector: u8,
}

impl Startup {
    pub const fn new() -> Self {
        Self {
            phase: Phase::Absent,
            icr: 0,
            init: 0,
            deassert: 0,
            sipi: 0,
            dropped: 0,
            remote: 0,
            vector: 0,
        }
    }

    pub fn accept(&mut self, value: u64, x2: bool, blocked: bool) -> Action {
        self.icr += 1;
        let lo = value as u32;
        let mode = (lo >> 8) & 7;
        let shorthand = (lo >> 18) & 3;
        let target = match shorthand {
            0 if lo & (1 << 11) != 0 => return Action::UnresolvedDestination,
            0 => {
                let hi = (value >> 32) as u32;
                (if x2 { hi } else { hi >> 24 }) == AP_ID
            }
            1 => false,
            2 | 3 => true,
            _ => false,
        };
        if !target {
            self.remote += 1;
            return Action::None;
        }
        match mode {
            5 => {
                if lo & (1 << 15) != 0 && lo & (1 << 14) == 0 {
                    self.deassert += 1;
                    return Action::None;
                }
                self.init += 1;
                if self.phase == Phase::Absent && shorthand != 2 {
                    self.phase = Phase::WaitSipi;
                    Action::ColdInit
                } else {
                    self.phase = Phase::Stopped;
                    Action::SelectiveResetDecision
                }
            }
            6 => {
                self.sipi += 1;
                if self.phase == Phase::WaitSipi && !blocked {
                    self.vector = lo as u8;
                    self.phase = Phase::Active;
                    Action::Start(self.vector)
                } else {
                    self.dropped += 1;
                    Action::None
                }
            }
            0 | 1 | 4 | 7 if self.phase != Phase::Absent => {
                self.phase = Phase::Stopped;
                Action::TargetedInterruptDecision
            }
            _ => Action::None,
        }
    }

    pub fn init_committed(&mut self) {
        self.phase = Phase::WaitSipi;
    }
}

pub fn cpuid(id: u32, leaf: u32, sub: u32) -> (u64, u64, u64, u64) {
    let (a, mut b, c, mut d) = consumer::cpuid_result(leaf, sub);
    match leaf {
        1 => {
            b = (b & !0xffff_0000) | (2 << 16) | (u64::from(id) << 24);
            d |= 1 << 28;
            (a, b, c, d)
        }
        4 if sub == 0 => (a | (1 << 26), b, c, d),
        0xb => match sub {
            0 => (0, 1, 1 << 8, u64::from(id)),
            1 => (1, 2, (2 << 8) | 1, u64::from(id)),
            // ECX[7:0] is the level number; reserved bits and level
            // type remain zero for every terminal subleaf (F-ENUM-7).
            _ => (0, 0, u64::from(sub & 0xff), u64::from(id)),
        },
        _ => (a, b, c, d),
    }
}
