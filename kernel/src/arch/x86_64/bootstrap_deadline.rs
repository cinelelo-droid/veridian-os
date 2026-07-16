//! R0.2B-I.3A pre-interrupt bootstrap deadlines.
//!
//! The serial BSP is the sole clock observer.  APs only publish I.2 states;
//! consequently no inter-CPU TSC synchronization claim is needed.

pub const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuidLeaf {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
}

pub trait CpuidSource {
    fn leaf(&self, leaf: u32) -> Option<CpuidLeaf>;
}

pub struct HardwareCpuid;

impl CpuidSource for HardwareCpuid {
    fn leaf(&self, leaf: u32) -> Option<CpuidLeaf> {
        // CPUID is architectural and usable before STI.  Callers first bound
        // optional leaves through leaf 0 / 0x8000_0000.
        #[allow(unused_unsafe)]
        let max = unsafe {
            if leaf & 0x8000_0000 == 0 {
                core::arch::x86_64::__cpuid(0).eax
            } else {
                core::arch::x86_64::__cpuid(0x8000_0000).eax
            }
        };
        if leaf > max {
            return None;
        }
        #[allow(unused_unsafe)]
        let value = unsafe { core::arch::x86_64::__cpuid_count(leaf, 0) };
        Some(CpuidLeaf {
            eax: value.eax,
            ebx: value.ebx,
            ecx: value.ecx,
            edx: value.edx,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapInstant(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapDuration {
    micros: u64,
}

impl BootstrapDuration {
    pub const fn from_micros(micros: u64) -> Self {
        Self { micros }
    }

    pub const fn micros(self) -> u64 {
        self.micros
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootstrapDeadline {
    pub start: BootstrapInstant,
    pub end: BootstrapInstant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TscClock {
    frequency_hz: u64,
}

impl TscClock {
    pub const fn frequency_hz(self) -> u64 {
        self.frequency_hz
    }

    fn ticks_for(self, duration: BootstrapDuration) -> Result<u64, ClockError> {
        if duration.micros == 0 {
            return Ok(0);
        }
        let ticks = self
            .frequency_hz
            .checked_mul(duration.micros)
            .ok_or(ClockError::ConversionOverflow)?
            / MICROS_PER_SECOND;
        if ticks == 0 {
            return Err(ClockError::DurationTooShort);
        }
        Ok(ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootstrapClock {
    InvariantTsc(TscClock),
}

impl BootstrapClock {
    pub fn detect_hardware() -> Result<Self, ClockError> {
        Self::detect(&HardwareCpuid)
    }

    pub fn detect(source: &impl CpuidSource) -> Result<Self, ClockError> {
        let basic = source.leaf(0).ok_or(ClockError::MissingTsc)?;
        let tsc = source.leaf(1).ok_or(ClockError::MissingTsc)?;
        if tsc.edx & (1 << 4) == 0 {
            return Err(ClockError::MissingTsc);
        }
        let extended = source
            .leaf(0x8000_0000)
            .ok_or(ClockError::MissingInvariantTsc)?;
        if extended.eax < 0x8000_0007
            || source
                .leaf(0x8000_0007)
                .ok_or(ClockError::MissingInvariantTsc)?
                .edx
                & (1 << 8)
                == 0
        {
            return Err(ClockError::MissingInvariantTsc);
        }

        let leaf15 = if basic.eax >= 0x15 {
            source.leaf(0x15).map(frequency_from_leaf15).transpose()?
        } else {
            None
        };
        let leaf16 = if basic.eax >= 0x16 {
            source.leaf(0x16).map(frequency_from_leaf16).transpose()?
        } else {
            None
        };
        let frequency_hz = match (leaf15, leaf16) {
            (Some(a), Some(b)) if a != b => return Err(ClockError::InconsistentFrequency),
            (Some(hz), _) | (_, Some(hz)) if hz != 0 => hz,
            _ => return Err(ClockError::MissingFrequency),
        };
        Ok(Self::InvariantTsc(TscClock { frequency_hz }))
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::InvariantTsc(_) => "invariant-tsc",
        }
    }

    pub fn frequency_hz(self) -> u64 {
        match self {
            Self::InvariantTsc(clock) => clock.frequency_hz(),
        }
    }

    pub fn now(self) -> BootstrapInstant {
        BootstrapInstant(read_ordered_tsc())
    }

    pub fn deadline_after(
        self,
        duration: BootstrapDuration,
    ) -> Result<BootstrapDeadline, ClockError> {
        self.deadline_from(self.now(), duration)
    }

    pub fn deadline_from(
        self,
        start: BootstrapInstant,
        duration: BootstrapDuration,
    ) -> Result<BootstrapDeadline, ClockError> {
        let ticks = match self {
            Self::InvariantTsc(clock) => clock.ticks_for(duration)?,
        };
        let end = start
            .0
            .checked_add(ticks)
            .ok_or(ClockError::DeadlineOverflow)?;
        Ok(BootstrapDeadline {
            start,
            end: BootstrapInstant(end),
        })
    }

    pub fn expired(self, deadline: BootstrapDeadline) -> bool {
        Self::expired_at(deadline, self.now())
    }

    pub const fn expired_at(deadline: BootstrapDeadline, now: BootstrapInstant) -> bool {
        now.0 >= deadline.end.0
    }
}

fn frequency_from_leaf15(leaf: CpuidLeaf) -> Result<u64, ClockError> {
    if leaf.eax == 0 {
        return Err(ClockError::ZeroDenominator);
    }
    if leaf.ebx == 0 || leaf.ecx == 0 {
        return Err(ClockError::InvalidFrequency);
    }
    let frequency = u64::from(leaf.ecx)
        .checked_mul(u64::from(leaf.ebx))
        .ok_or(ClockError::ConversionOverflow)
        .map(|value| value / u64::from(leaf.eax))?;
    if frequency == 0 {
        return Err(ClockError::InvalidFrequency);
    }
    Ok(frequency)
}

fn frequency_from_leaf16(leaf: CpuidLeaf) -> Result<u64, ClockError> {
    if leaf.eax == 0 {
        return Err(ClockError::InvalidFrequency);
    }
    u64::from(leaf.eax)
        .checked_mul(MICROS_PER_SECOND)
        .ok_or(ClockError::ConversionOverflow)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockError {
    MissingTsc,
    MissingInvariantTsc,
    MissingFrequency,
    ZeroDenominator,
    InvalidFrequency,
    InconsistentFrequency,
    DurationTooShort,
    ConversionOverflow,
    DeadlineOverflow,
}

#[inline]
fn read_ordered_tsc() -> u64 {
    let low: u32;
    let high: u32;
    // LFENCE orders prior loads before RDTSC and prevents following loads
    // from passing it on the supported x86 profile.
    unsafe {
        core::arch::asm!(
            "lfence",
            "rdtsc",
            out("eax") low,
            out("edx") high,
            options(nomem, nostack, preserves_flags)
        );
    }
    (u64::from(high) << 32) | u64::from(low)
}
