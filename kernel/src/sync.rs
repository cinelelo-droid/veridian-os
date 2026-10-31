//! IRQ-safe mutual exclusion primitives.
//!
//! A plain `spin::Mutex` deadlocks when an interrupt handler interrupts the
//! lock holder on the SAME cpu: the handler spins on `.lock()` while the
//! holder cannot run until the ISR returns.  This was the observed SMP4
//! wedge — APs flood a busy CPU with preemption/pull IPIs, one lands inside
//! a queue-locked window, and the CPU freezes with the lock permanently
//! contended.
//!
//! [`IrqMutex`] masks interrupts around every acquisition, which removes
//! the interleaving entirely: a lock can only ever be held while IF=0 on
//! the holding cpu, so no interrupt can observe a same-CPU holder.  All
//! remaining contention is remote-CPU holders that release normally.

use spin::{Mutex, MutexGuard};

/// A `spin::Mutex` whose guard restores the interrupted IF on drop.
///
/// The inner lock is released BEFORE interrupts are unmasked — the reverse
/// order would leave a lock-held/IF=1 window that reintroduces the very
/// same-CPU ISR deadlock this type exists to prevent.
pub struct IrqMutexGuard<'a, T> {
    guard: Option<MutexGuard<'a, T>>,
    irq_was_enabled: bool,
}

/// Interrupt-masking spinlock. Drop-in replacement for `spin::Mutex`.
pub struct IrqMutex<T> {
    inner: Mutex<T>,
}

#[inline]
fn irqs_enabled() -> bool {
    let rflags: u64;
    unsafe {
        core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
    }
    (rflags & (1 << 9)) != 0
}

#[inline]
fn cli() {
    unsafe {
        core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
    }
}

#[inline]
fn sti() {
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
    }
}

impl<T> IrqMutex<T> {
    pub const fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
        }
    }

    /// Acquire the lock with interrupts masked for the hold duration.
    pub fn lock(&self) -> IrqMutexGuard<'_, T> {
        let irq_was_enabled = irqs_enabled();
        if irq_was_enabled {
            cli();
        }
        IrqMutexGuard {
            guard: Some(self.inner.lock()),
            irq_was_enabled,
        }
    }

    /// Non-blocking acquisition. Contention here can only be a remote CPU —
    /// an ISR that interrupted a same-CPU holder is impossible because the
    /// holder ran with IF=0.
    pub fn try_lock(&self) -> Option<IrqMutexGuard<'_, T>> {
        let irq_was_enabled = irqs_enabled();
        if irq_was_enabled {
            cli();
        }
        match self.inner.try_lock() {
            Some(guard) => Some(IrqMutexGuard {
                guard: Some(guard),
                irq_was_enabled,
            }),
            None => {
                if irq_was_enabled {
                    sti();
                }
                None
            }
        }
    }
}

impl<T> Drop for IrqMutexGuard<'_, T> {
    fn drop(&mut self) {
        drop(self.guard.take());
        if self.irq_was_enabled {
            sti();
        }
    }
}

impl<T> core::ops::Deref for IrqMutexGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.guard
            .as_deref()
            .expect("IrqMutexGuard deref on dropped guard")
    }
}

impl<T> core::ops::DerefMut for IrqMutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.guard
            .as_deref_mut()
            .expect("IrqMutexGuard deref_mut on dropped guard")
    }
}
