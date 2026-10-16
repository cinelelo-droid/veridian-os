//! Shared nonblocking producer lease. The guard releases on every return path.
use core::sync::atomic::{AtomicBool, Ordering};
pub struct Lease<'a>(&'a AtomicBool);
pub fn acquire(flag: &AtomicBool) -> Option<Lease<'_>> {
    flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .ok()
        .map(|_| Lease(flag))
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
