//! Restart-safe, owner-checked service-name -> endpoint table.
//!
//! Pure `core` logic with no syscalls, no allocator and no link-section
//! constraints, shared by the `registry` service binary and its host
//! regression tests (mounted by path from `kernel/tests/r01a-host`).
//!
//! The single-threaded server loop processes one IPC at a time, so every
//! `register` call is a total-order linearization point. Re-registering
//! an existing name REPLACES the stored endpoint in place — no duplicate
//! entry is retained — so a restarted service can never leave a stale
//! endpoint behind for `lookup` to return. Since wave47 (lane7 badge/
//! identity sweep) replacement is owner-checked: the registering
//! client's unforgeable endpoint badge is recorded as the name owner,
//! and only that same badge may re-register the name. Previously every
//! registry client shared badge 0 and any client could replace any
//! binding, redirecting lookups to an attacker endpoint
//! (impersonation). The register/lookup wire protocol is unchanged;
//! a foreign re-registration is refused with the NOT_OWNER status.

/// Service-name key exactly as transmitted on the wire: four
/// little-endian words covering the 32 name bytes.
pub type ServiceKey = [u64; 4];

/// Fixed-capacity name -> endpoint map. `N` mirrors the owning server's
/// slot budget (registry.elf: 32; init test payload: 16).
/// Outcome of a `register` call, mapped to wire statuses by the server
/// loop (Ok=0, Full=REGISTRY_FULL, NotOwner=NOT_OWNER).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegisterOutcome {
    Ok,
    Full,
    NotOwner,
}

#[derive(Clone, Copy)]
pub struct ServiceTable<const N: usize> {
    /// (name, endpoint cptr, owner badge) per live binding.
    entries: [(ServiceKey, u64, u64); N],
    count: usize,
}

impl<const N: usize> ServiceTable<N> {
    /// Empty table; usable in `const`/`static` contexts.
    pub const fn new() -> Self {
        Self {
            entries: [([0u64; 4], 0u64, 0u64); N],
            count: 0,
        }
    }

    /// Register `key -> endpoint` for the client presenting `owner`
    /// (its unforgeable registry-endpoint badge).
    ///
    /// If `key` is already present AND owned by the same badge, its
    /// endpoint is replaced in place and no entry is appended, so a
    /// restarted service leaves no stale endpoint behind. A present
    /// name owned by a DIFFERENT badge is refused `NotOwner` and
    /// changes nothing — one client cannot hijack another's name.
    /// Otherwise the binding is appended with `owner` recorded.
    /// `Full` (and no change) only when the table is full and `key`
    /// is new — the existing `REGISTRY_FULL` wire status. Ownership
    /// is checked before capacity, so a foreign re-registration at a
    /// full table still reports `NotOwner`, never `Full`.
    pub fn register(&mut self, key: ServiceKey, endpoint: u64, owner: u64) -> RegisterOutcome {
        for i in 0..self.count {
            if self.entries[i].0 == key {
                if self.entries[i].2 != owner {
                    return RegisterOutcome::NotOwner;
                }
                self.entries[i].1 = endpoint;
                return RegisterOutcome::Ok;
            }
        }
        if self.count >= N {
            return RegisterOutcome::Full;
        }
        self.entries[self.count] = (key, endpoint, owner);
        self.count += 1;
        RegisterOutcome::Ok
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
