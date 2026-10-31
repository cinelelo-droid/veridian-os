// No std needed here, handled by lib.rs

use crate::error::KvCacheError;

#[path = "ring3_static_buffers_smoke.rs"]
pub mod ring3_static_buffers_smoke;

/// Entry point that the VeridianOS Ring 3 Runtime will eventually call.
/// This acts as a proxy to run the static buffer smoke test, validating
/// that the cache logic can run end-to-end within a completely isolated
/// environment.
pub fn veridianos_ring3_kv_cache_smoke_entry() -> Result<(), KvCacheError> {
    ring3_static_buffers_smoke::run_ring3_smoke_test()
}
