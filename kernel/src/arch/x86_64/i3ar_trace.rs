//! R0.2B-I.3A-R bounded post-INIT deadline trace (diagnostic only).
//!
//! Static, no-heap, no I/O delay, no synchronization role in the protocol.
//! Enabled only with `r02b-i3ar-deadline-trace`.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Enough for serial attempts of up to three APs with dense stage/event traffic.
pub const I3AR_TRACE_CAPACITY: usize = 256;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum I3arTraceEvent {
    ClockSelected = 1,
    AttemptPublished = 2,
    InitSent = 3,
    Sipi1Sent = 4,
    Sipi2Sent = 5,
    WaitEntered = 6,
    DeadlineCreated = 7,
    StageObserved = 8,
    DeadlineExpired = 9,
    FinalAcquireStarted = 10,
    FinalAcquireObserved = 11,
    TerminalPublicationStarted = 12,
    TerminalPublished = 13,
    NextApSuppressed = 14,
    TrampolineEntered = 15,
    RustEntered = 16,
    PerCpuInitialized = 17,
    SchedulerReady = 18,
    OnlineAttempted = 19,
    OnlineCasAccepted = 20,
    OnlineCasRejected = 21,
    ReadyMaskUpdated = 22,
    OnlineMaskUpdated = 23,
    SchedulerAdmission = 24,
    TlbOnlineRegistration = 25,
    LateTransitionRejected = 26,
    TraceOverflow = 27,
}

impl I3arTraceEvent {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ClockSelected => "ClockSelected",
            Self::AttemptPublished => "AttemptPublished",
            Self::InitSent => "InitSent",
            Self::Sipi1Sent => "Sipi1Sent",
            Self::Sipi2Sent => "Sipi2Sent",
            Self::WaitEntered => "WaitEntered",
            Self::DeadlineCreated => "DeadlineCreated",
            Self::StageObserved => "StageObserved",
            Self::DeadlineExpired => "DeadlineExpired",
            Self::FinalAcquireStarted => "FinalAcquireStarted",
            Self::FinalAcquireObserved => "FinalAcquireObserved",
            Self::TerminalPublicationStarted => "TerminalPublicationStarted",
            Self::TerminalPublished => "TerminalPublished",
            Self::NextApSuppressed => "NextApSuppressed",
            Self::TrampolineEntered => "TrampolineEntered",
            Self::RustEntered => "RustEntered",
            Self::PerCpuInitialized => "PerCpuInitialized",
            Self::SchedulerReady => "SchedulerReady",
            Self::OnlineAttempted => "OnlineAttempted",
            Self::OnlineCasAccepted => "OnlineCasAccepted",
            Self::OnlineCasRejected => "OnlineCasRejected",
            Self::ReadyMaskUpdated => "ReadyMaskUpdated",
            Self::OnlineMaskUpdated => "OnlineMaskUpdated",
            Self::SchedulerAdmission => "SchedulerAdmission",
            Self::TlbOnlineRegistration => "TlbOnlineRegistration",
            Self::LateTransitionRejected => "LateTransitionRejected",
            Self::TraceOverflow => "TraceOverflow",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct I3arTraceRecord {
    pub sequence: u32,
    pub logical_id: u8,
    pub apic_id: u8,
    pub epoch: u64,
    pub event: u8,
    pub stage: u8,
    pub tsc: u64,
    pub aux: u64,
    pub published: bool,
}

impl I3arTraceRecord {
    pub const EMPTY: Self = Self {
        sequence: 0,
        logical_id: 0,
        apic_id: 0,
        epoch: 0,
        event: 0,
        stage: 0,
        tsc: 0,
        aux: 0,
        published: false,
    };
}

static TRACE_NEXT: AtomicU32 = AtomicU32::new(0);
static TRACE_OVERFLOW: AtomicBool = AtomicBool::new(false);
static mut TRACE_BUF: [I3arTraceRecord; I3AR_TRACE_CAPACITY] =
    [I3arTraceRecord::EMPTY; I3AR_TRACE_CAPACITY];

/// Pure checked conversion of duration micros → ticks at frequency_hz.
pub fn ticks_for_duration_us(frequency_hz: u64, duration_us: u64) -> Option<u64> {
    if frequency_hz == 0 || duration_us == 0 {
        return None;
    }
    frequency_hz
        .checked_mul(duration_us)?
        .checked_div(1_000_000)
        .filter(|t| *t != 0)
}

/// Pure deadline end from start + ticks.
pub fn deadline_end_tsc(start_tsc: u64, ticks: u64) -> Option<u64> {
    start_tsc.checked_add(ticks)
}

/// Pure expiry: now >= end.
pub const fn expired_at(now_tsc: u64, end_tsc: u64) -> bool {
    now_tsc >= end_tsc
}

/// Record one event. Never blocks. Never wraps; overflow is sticky.
#[inline]
pub fn record(
    logical_id: u8,
    apic_id: u32,
    epoch: u64,
    event: I3arTraceEvent,
    stage: u8,
    tsc: u64,
    aux: u64,
) {
    let idx = TRACE_NEXT.fetch_add(1, Ordering::AcqRel);
    if (idx as usize) >= I3AR_TRACE_CAPACITY {
        TRACE_OVERFLOW.store(true, Ordering::Release);
        return;
    }
    let sequence = idx.wrapping_add(1);
    let apic_u8 = if apic_id > u8::MAX as u32 {
        0xff
    } else {
        apic_id as u8
    };
    // SAFETY: unique index from atomic; single writer per slot.
    unsafe {
        let slot = &mut TRACE_BUF[idx as usize];
        slot.sequence = sequence;
        slot.logical_id = logical_id;
        slot.apic_id = apic_u8;
        slot.epoch = epoch;
        slot.event = event as u8;
        slot.stage = stage;
        slot.tsc = tsc;
        slot.aux = aux;
        // Publish last so dump never reads partial record as valid.
        core::sync::atomic::compiler_fence(Ordering::Release);
        slot.published = true;
    }
}

pub fn overflowed() -> bool {
    TRACE_OVERFLOW.load(Ordering::Acquire)
}

/// Dump published records in order via serial. Call only after Success or terminal.
pub fn dump_serial() {
    let claimed = TRACE_NEXT.load(Ordering::Acquire);
    let n = core::cmp::min(claimed as usize, I3AR_TRACE_CAPACITY);
    crate::serial_println!(
        "[R02BI3AR] trace dump begin count={} overflow={}",
        n,
        overflowed()
    );
    for i in 0..n {
        // SAFETY: only dump after protocol terminal/success; writers finished.
        let rec = unsafe { TRACE_BUF[i] };
        if !rec.published {
            continue;
        }
        let name = match rec.event {
            x if x == I3arTraceEvent::ClockSelected as u8 => "ClockSelected",
            x if x == I3arTraceEvent::AttemptPublished as u8 => "AttemptPublished",
            x if x == I3arTraceEvent::InitSent as u8 => "InitSent",
            x if x == I3arTraceEvent::Sipi1Sent as u8 => "Sipi1Sent",
            x if x == I3arTraceEvent::Sipi2Sent as u8 => "Sipi2Sent",
            x if x == I3arTraceEvent::WaitEntered as u8 => "WaitEntered",
            x if x == I3arTraceEvent::DeadlineCreated as u8 => "DeadlineCreated",
            x if x == I3arTraceEvent::StageObserved as u8 => "StageObserved",
            x if x == I3arTraceEvent::DeadlineExpired as u8 => "DeadlineExpired",
            x if x == I3arTraceEvent::FinalAcquireStarted as u8 => "FinalAcquireStarted",
            x if x == I3arTraceEvent::FinalAcquireObserved as u8 => "FinalAcquireObserved",
            x if x == I3arTraceEvent::TerminalPublicationStarted as u8 => {
                "TerminalPublicationStarted"
            }
            x if x == I3arTraceEvent::TerminalPublished as u8 => "TerminalPublished",
            x if x == I3arTraceEvent::NextApSuppressed as u8 => "NextApSuppressed",
            x if x == I3arTraceEvent::TrampolineEntered as u8 => "TrampolineEntered",
            x if x == I3arTraceEvent::RustEntered as u8 => "RustEntered",
            x if x == I3arTraceEvent::PerCpuInitialized as u8 => "PerCpuInitialized",
            x if x == I3arTraceEvent::SchedulerReady as u8 => "SchedulerReady",
            x if x == I3arTraceEvent::OnlineAttempted as u8 => "OnlineAttempted",
            x if x == I3arTraceEvent::OnlineCasAccepted as u8 => "OnlineCasAccepted",
            x if x == I3arTraceEvent::OnlineCasRejected as u8 => "OnlineCasRejected",
            x if x == I3arTraceEvent::ReadyMaskUpdated as u8 => "ReadyMaskUpdated",
            x if x == I3arTraceEvent::OnlineMaskUpdated as u8 => "OnlineMaskUpdated",
            x if x == I3arTraceEvent::SchedulerAdmission as u8 => "SchedulerAdmission",
            x if x == I3arTraceEvent::TlbOnlineRegistration as u8 => "TlbOnlineRegistration",
            x if x == I3arTraceEvent::LateTransitionRejected as u8 => "LateTransitionRejected",
            x if x == I3arTraceEvent::TraceOverflow as u8 => "TraceOverflow",
            _ => "Unknown",
        };
        crate::serial_println!(
            "[R02BI3AR] seq={} event={} logical={} apic={} epoch={} stage={} tsc={} aux={}",
            rec.sequence,
            name,
            rec.logical_id,
            rec.apic_id,
            rec.epoch,
            rec.stage,
            rec.tsc,
            rec.aux
        );
    }
    crate::serial_println!("[R02BI3AR] trace dump end");
}
