//! # IrqMutex — interrupt-safe spin mutex
//!
//! Lane-04 residual-wedge root cause: kernel statics used plain
//! `spin::Mutex` while interrupt handlers acquire the SAME locks in hard
//! IRQ context — `timer_tick` runs the scheduler + the periodic
//! `trigger_hardware_interrupt(1)` notification signal, both of which take
//! `CAP_SPACE`, `BOUND_INTERRUPTS`, `THREADS[...]`, `CORE_QUEUES[...]` and
//! (through diagnostics) `SERIAL`. A userspace thread holding any of
//! those locks mid-syscall with IF=1 could be preempted by a tick whose
//! handler then spins on the held lock forever — the CPU never returns,
//! serial output freezes mid-print, and no diagnostic can run. That is
//! the exact post-256KiB signature: mid-print stop, no exception, no
//! panic, no `[L04-DIAG]`.
//!
//! `IrqMutex` is a drop-in `spin::Mutex` replacement whose `lock()` and
//! `try_lock()` mask local interrupts BEFORE contending and restore the
//! previous IF state on guard drop (classic irqsave discipline). An IRQ
//! therefore can never interrupt a hold on this CPU — the deferred
//! interrupt fires only after the guard releases, sees a free lock, and
//! proceeds. Cross-CPU contention still spins (correct: the remote
//! holder runs and releases).
//!
//! Contract: a guard must not be held across a voluntary context switch
//! (block/yield inside the critical section parks a held lock — nothing
//! can save that; the existing call sites already keep holds bounded to
//! queue mutation with the park outside). Nested holds restore IF to the
//! saved value, so a hold inside an already-masked region stays masked
//! until the outer guard drops.

use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};

/// Interrupt-safe spin mutex. Use exactly like `spin::Mutex`.
pub struct IrqMutex<T: ?Sized> {
    inner: spin::Mutex<T>,
}

/// RAII guard: releases the spinlock, then restores the pre-acquisition
/// interrupt flag. The order is deliberate — restoring IF while still
/// holding would let a pending IRQ grab the lock a nanosecond early and
/// contend against the tail of this section (bounded, but pointless);
/// releasing first keeps the handoff clean.
pub struct IrqMutexGuard<'a, T: ?Sized> {
    guard: ManuallyDrop<spin::MutexGuard<'a, T>>,
    was_enabled: bool,
}

impl<T> IrqMutex<T> {
    /// Create a new mutex (const — usable in statics).
    pub const fn new(value: T) -> Self {
        Self {
            inner: spin::Mutex::new(value),
        }
    }
}

impl<T: ?Sized> IrqMutex<T> {
    /// Spin until the lock is held, then return with local interrupts
    /// masked; the guard restores the previous IF state on drop.
    ///
    /// LANE-06: the WAIT phase is interruptible on purpose. Masking IF
    /// only needs to cover the HOLD, not the contention: the irqsave
    /// contract exists so an IRQ handler on this CPU can never spin on a
    /// lock its own interrupted context holds — while *waiting*, this
    /// CPU holds nothing, so an IRQ (timer, TLB-IPI, notify) can run
    /// freely. The old mask-before-spin form turned every contended wait
    /// into an IF=0 parked CPU: a TLB shootdown IPI targeting a
    /// coordinator/edit-lock waiter could never be serviced, so the
    /// initiator's ACK window expired deterministically under concurrent
    /// map/unmap load (live `-smp 4` evidence:
    /// `TimedOut { target_mask: 14, acknowledged_mask: 10 }` rolling back
    /// `SYS_FRAME_MAP` on the spawn path). The same parked-CPU window
    /// also masked the tick, which is what made long lock waits visible
    /// as multi-second dispatch/console stalls. `cli` is issued per
    /// attempt so the guard is only ever entered with IF=0; on a miss IF
    /// is restored and the CPU keeps servicing interrupts while it
    /// re-polls.
    pub fn lock(&self) -> IrqMutexGuard<'_, T> {
        loop {
            let was_enabled = crate::arch::x86_64::interrupts::interrupts_enabled();
            if was_enabled {
                unsafe {
                    core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
                }
            }
            if let Some(guard) = self.inner.try_lock() {
                return IrqMutexGuard {
                    guard: ManuallyDrop::new(guard),
                    was_enabled,
                };
            }
            if was_enabled {
                unsafe {
                    core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
                }
            }
            core::hint::spin_loop();
        }
    }

    /// Non-blocking acquire under the same irqsave discipline: a failed
    /// attempt restores IF before returning `None`.
    pub fn try_lock(&self) -> Option<IrqMutexGuard<'_, T>> {
        let was_enabled = crate::arch::x86_64::interrupts::interrupts_enabled();
        if was_enabled {
            unsafe {
                core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
            }
        }
        match self.inner.try_lock() {
            Some(g) => Some(IrqMutexGuard {
                guard: ManuallyDrop::new(g),
                was_enabled,
            }),
            None => {
                if was_enabled {
                    unsafe {
                        core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
                    }
                }
                None
            }
        }
    }

    /// Whether the lock is currently held (diagnostics only — the answer
    /// is stale before the caller can act on it).
    pub fn is_locked(&self) -> bool {
        self.inner.is_locked()
    }
}

impl<T: ?Sized> Deref for IrqMutexGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T: ?Sized> DerefMut for IrqMutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

impl<T: ?Sized> Drop for IrqMutexGuard<'_, T> {
    fn drop(&mut self) {
        // Release the spinlock while IRQs are still masked, then restore.
        unsafe { ManuallyDrop::drop(&mut self.guard) };
        if self.was_enabled {
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
            }
        }
    }
}
