//! Restart-safe service-name -> endpoint table.
//!
//! Pure `core` logic with no syscalls, no allocator and no link-section
//! constraints, shared by the `registry` service binary and its host
//! regression tests (mounted by path from `kernel/tests/r01a-host`).
//!
//! The single-threaded server loop processes one IPC at a time, so every
//! `register` call is a total-order linearization point: the last
//! registration of a name wins. Re-registering an existing name REPLACES
//! the stored endpoint in place — no duplicate entry is retained — so a
//! restarted service can never leave a stale endpoint behind for `lookup`
//! to return. The register/lookup wire protocol is unchanged.

/// Service-name key exactly as transmitted on the wire: four
/// little-endian words covering the 32 name bytes.
pub type ServiceKey = [u64; 4];

/// Fixed-capacity name -> endpoint map. `N` mirrors the owning server's
/// slot budget (registry.elf: 32; init test payload: 16).
#[derive(Clone, Copy)]
pub struct ServiceTable<const N: usize> {
    entries: [(ServiceKey, u64); N],
    count: usize,
}

impl<const N: usize> ServiceTable<N> {
    /// Empty table; usable in `const`/`static` contexts.
    pub const fn new() -> Self {
        Self {
            entries: [([0u64; 4], 0u64); N],
            count: 0,
        }
    }

    /// Register `key -> endpoint`.
    ///
    /// If `key` is already present its endpoint is replaced in place and
    /// no entry is appended, so a restarted service leaves no stale
    /// endpoint behind. Otherwise the binding is appended.
    ///
    /// Returns `false` (and changes nothing) only when the table is full
    /// and `key` is new — the existing `REGISTRY_FULL` wire status.
    pub fn register(&mut self, key: ServiceKey, endpoint: u64) -> bool {
        for i in 0..self.count {
            if self.entries[i].0 == key {
                self.entries[i].1 = endpoint;
                return true;
            }
        }
        if self.count >= N {
            return false;
        }
        self.entries[self.count] = (key, endpoint);
        self.count += 1;
        true
    }

    /// Return the live endpoint for `key`, or `None` when unregistered —
    /// the existing `NOT_FOUND` wire status.
    pub fn lookup(&self, key: &ServiceKey) -> Option<u64> {
        for i in 0..self.count {
            if self.entries[i].0 == *key {
                return Some(self.entries[i].1);
            }
        }
        None
    }

    /// Number of distinct names retained. Re-registration never grows this.
    /// (Introspection for the host regression tests; the service loop
    /// itself needs no count, hence the non-test allowance.)
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> usize {
        self.count
    }

}
