//! Latest-request worker mailbox; no lock is retained across service IPC.
use crate::files::{Root, Snapshot};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Copy)]
pub struct Completion {
    pub token: usize,
    pub snapshot: Snapshot,
}
pub struct Exchange {
    requested: AtomicUsize,
    held: AtomicBool,
    result: UnsafeCell<Option<Completion>>,
}
// SAFETY: result accesses use one Acquire/Release lease and copy all data.
unsafe impl Sync for Exchange {}
impl Exchange {
    pub const fn new() -> Self {
        Self {
            requested: AtomicUsize::new(0),
            held: AtomicBool::new(false),
            result: UnsafeCell::new(None),
        }
    }
    pub fn request(&self, root: Root) -> usize {
        let mut current = self.requested.load(Ordering::Relaxed);
        loop {
            let token = (current.wrapping_add(2) & !1).max(2) | usize::from(root == Root::Ram);
            match self.requested.compare_exchange_weak(
                current,
                token,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return token,
                Err(new) => current = new,
            }
        }
    }
    pub fn pending(&self, done: usize) -> Option<(usize, Root)> {
        let token = self.requested.load(Ordering::Acquire);
        if token == 0 || token == done {
            None
        } else {
            Some((
                token,
                if token & 1 == 0 {
                    Root::Disk
                } else {
                    Root::Ram
                },
            ))
        }
    }
    pub fn publish(&self, value: Completion) -> bool {
        if self.held.swap(true, Ordering::Acquire) {
            return false;
        }
        // SAFETY: the lease excludes every other result access. A newer result
        // may replace a stale unread result; matching tokens guard the UI.
        unsafe { self.result.get().write(Some(value)) };
        self.held.store(false, Ordering::Release);
        true
    }
    pub fn take(&self) -> Option<Completion> {
        if self.held.swap(true, Ordering::Acquire) {
            return None;
        }
        // SAFETY: same exclusive lease, released before any rendering or IPC.
        let result = unsafe { (&mut *self.result.get()).take() };
        self.held.store(false, Ordering::Release);
        result
    }
}
pub static EXCHANGE: Exchange = Exchange::new();
