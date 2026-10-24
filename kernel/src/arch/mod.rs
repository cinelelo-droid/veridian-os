//! # Architecture Abstraction Layer
//!
//! This module selects the correct architecture-specific implementation
//! based on the compilation target.

#[cfg(target_arch = "x86_64")]
pub mod x86_64;

#[cfg(target_arch = "x86_64")]
pub type CurrentArch = x86_64::ArchImpl;

pub type Context = <CurrentArch as ArchLayer>::Context;
pub type TimerImpl = <CurrentArch as ArchLayer>::Timer;
pub type IntCtrl = <CurrentArch as ArchLayer>::IntCtrl;

pub trait CpuContext {
    type FpuState: Send + Sync;

    fn zero() -> Self;
    fn new_kernel_thread(stack_top: u64, entry: u64) -> Self;
    fn new_user_thread(stack_top: u64, entry: u64, user_stack_top: u64, rdi: u64, rsi: u64)
    -> Self;
    fn new_user_thread_with_state(
        stack_top: u64,
        entry: u64,
        user_stack_top: u64,
        user_rflags: u64,
        user_rax: u64,
        user_rdi: u64,
        user_rsi: u64,
    ) -> Self;

    /// Switches context from `old` to `new`.
    ///
    /// # Safety
    /// Pointers must be valid and appropriately aligned.
    unsafe fn switch_to(old: *mut Self, new: *const Self);

    fn init_fpu();
    fn fpu_save(state: &mut Self::FpuState);
    fn fpu_restore(state: &Self::FpuState);
    fn clear_ts();
}

pub trait Timer {
    fn init(frequency: u32);
    fn ack();
    fn set_oneshot(micros: u64);
    /// SEC-15: the largest µs delay `set_oneshot` can actually program —
    /// hardware clamps beyond this. Callers that record the programmed
    /// delay for tick accounting must clamp to this bound so recorded and
    /// real elapsed agree. `u64::MAX` = effectively unbounded.
    fn oneshot_max_micros() -> u64 {
        u64::MAX
    }
    /// R3: µs still left on THIS core's armed one-shot (0 once it has
    /// fired or while masked), rounded UP so tick accounting can only
    /// under-count elapsed time. `None` = the timer cannot be read back;
    /// the scheduler then falls back to whole-delay accounting per tick.
    fn oneshot_remaining_micros() -> Option<u64> {
        None
    }
}

pub trait InterruptController {
    fn init();
    fn enable();
    fn disable();
    fn send_ipi(target_cpu: usize, vector: u8);
}

pub trait ArchLayer {
    type Context: CpuContext;
    type Timer: Timer;
    type IntCtrl: InterruptController;

    fn init_bsp();
    fn init_ap(cpu_id: usize);
    fn halt() -> !;
}
