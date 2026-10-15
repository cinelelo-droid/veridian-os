//! Stamped jobs/results. Copy-only leases never survive service IPC.
use crate::file_preview::Data;
use crate::files::{Root, Snapshot};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    List(Root),
    Read(Root, [u8; 32]),
}
#[derive(Clone, Copy)]
pub enum Content {
    Listing(Snapshot),
    Preview(Data),
}
#[derive(Clone, Copy)]
pub struct Completion {
    pub token: usize,
    pub content: Content,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;
struct State {
    token: usize,
    job: Job,
    result: Option<Completion>,
}
pub struct Exchange {
    held: AtomicBool,
    state: UnsafeCell<State>,
}
// SAFETY: all state accesses use the same Acquire/Release copy-only lease.
unsafe impl Sync for Exchange {}
impl Exchange {
    pub const fn new() -> Self {
        Self {
            held: AtomicBool::new(false),
            state: UnsafeCell::new(State {
                token: 0,
                job: Job::List(Root::Disk),
                result: None,
            }),
        }
    }
    fn with<T>(&self, operation: impl FnOnce(&mut State) -> T) -> Result<T, Busy> {
        if self.held.swap(true, Ordering::Acquire) {
            return Err(Busy);
        }
        // SAFETY: the lease excludes every other access; no reference escapes.
        let value = operation(unsafe { &mut *self.state.get() });
        self.held.store(false, Ordering::Release);
        Ok(value)
    }
    pub fn request(&self, job: Job) -> Result<usize, Busy> {
        self.with(|state| {
            state.token = state.token.wrapping_add(1).max(1);
            state.job = job;
            state.token
        })
    }
    pub fn pending(&self, done: usize) -> Result<Option<(usize, Job)>, Busy> {
        self.with(|state| {
            if state.token == 0 || state.token == done {
                None
            } else {
                Some((state.token, state.job))
            }
        })
    }
    pub fn publish(&self, value: Completion) -> bool {
        self.with(|state| state.result = Some(value)).is_ok()
    }
    pub fn take(&self) -> Option<Completion> {
        self.with(|state| state.result.take()).ok().flatten()
    }
}
pub static EXCHANGE: Exchange = Exchange::new();
