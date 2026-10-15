//! Reusable latest-request mailbox, instantiated separately for each application.
//! Copy-only leases never cross IPC. Independent channels cannot cancel each other.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;
#[derive(Clone, Copy)]
pub struct Completion<C: Copy> {
    pub token: usize,
    pub content: C,
}
struct State<J: Copy, C: Copy> {
    token: usize,
    job: J,
    result: Option<Completion<C>>,
}
pub struct Exchange<J: Copy, C: Copy> {
    held: AtomicBool,
    state: UnsafeCell<State<J, C>>,
}
// SAFETY: every state access is serialized by the same copy-only lease.
unsafe impl<J: Copy + Send, C: Copy + Send> Sync for Exchange<J, C> {}
impl<J: Copy, C: Copy> Exchange<J, C> {
    pub const fn with_initial(job: J) -> Self {
        Self {
            held: AtomicBool::new(false),
            state: UnsafeCell::new(State {
                token: 0,
                job,
                result: None,
            }),
        }
    }
    fn with<T>(&self, operation: impl FnOnce(&mut State<J, C>) -> T) -> Result<T, Busy> {
        if self.held.swap(true, Ordering::Acquire) {
            return Err(Busy);
        }
        // SAFETY: exclusive lease, operation returns copied values, no references escape.
        let value = operation(unsafe { &mut *self.state.get() });
        self.held.store(false, Ordering::Release);
        Ok(value)
    }
    pub fn request(&self, job: J) -> Result<usize, Busy> {
        self.with(|s| {
            s.token = s.token.wrapping_add(1).max(1);
            s.job = job;
            s.token
        })
    }
    pub fn pending(&self, done: usize) -> Result<Option<(usize, J)>, Busy> {
        self.with(|s| {
            if s.token == 0 || s.token == done {
                None
            } else {
                Some((s.token, s.job))
            }
        })
    }
    pub fn publish(&self, value: Completion<C>) -> bool {
        self.with(|s| s.result = Some(value)).is_ok()
    }
    pub fn take(&self) -> Option<Completion<C>> {
        self.with(|s| s.result.take()).ok().flatten()
    }
}
