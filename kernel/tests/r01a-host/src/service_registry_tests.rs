//! Restart-safe service registration regressions (Lane 3, Wave 5).
//!
//! Every test walks the production name -> endpoint table in
//! `registry/src/table.rs` (mounted as `crate::service_table`): the same
//! replace-on-re-register logic the `registry` service binary runs. The
//! register/lookup wire protocol is unchanged; only stale-duplicate
//! retention is gone.

use crate::service_table::ServiceTable;

fn key(name: &str) -> [u64; 4] {
    let mut bytes = [0u8; 32];
    let src = name.as_bytes();
    let len = core::cmp::min(src.len(), 32);
    bytes[..len].copy_from_slice(&src[..len]);
    let mut words = [0u64; 4];
    for (i, chunk) in bytes.chunks_exact(8).enumerate() {
        let mut buf = [0u8; 8];
        buf.copy_from_slice(chunk);
        words[i] = u64::from_le_bytes(buf);
    }
    words
}

/// register -> lookup -> re-register -> lookup returns the NEW endpoint,
/// with no duplicate retained (Wave-1 blocker #3).
#[test]
fn reregister_replaces_stale_endpoint() {
    let mut table = ServiceTable::<8>::new();
    assert_eq!(table.len(), 0);
    assert!(table.register(key("echo"), 11));
    assert_eq!(table.lookup(&key("echo")), Some(11));
    assert_eq!(table.len(), 1);

    // Restarted service registers the same name with a fresh endpoint.
    assert!(table.register(key("echo"), 22));
    assert_eq!(table.len(), 1);
    assert_eq!(table.lookup(&key("echo")), Some(22));
}

/// Lookup of a never-registered name still misses (NOT_FOUND path intact).
#[test]
fn lookup_missing_still_errors() {
    let mut table = ServiceTable::<8>::new();
    assert!(table.register(key("echo"), 11));
    assert_eq!(table.lookup(&key("nope")), None);
    assert_eq!(table.lookup(&key("")), None);
}

/// Distinct names coexist without disturbing each other.
#[test]
fn distinct_names_coexist() {
    let mut table = ServiceTable::<8>::new();
    assert!(table.register(key("alpha"), 1));
    assert!(table.register(key("beta"), 2));
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("alpha")), Some(1));
    assert_eq!(table.lookup(&key("beta")), Some(2));
    // Re-registering one name leaves the other binding live.
    assert!(table.register(key("alpha"), 3));
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("alpha")), Some(3));
    assert_eq!(table.lookup(&key("beta")), Some(2));
}

/// Ordering: successive re-registrations resolve to the last writer.
/// The server loop is single-threaded, so message order is the total
/// order — the registry keeps no concurrency primitive.
#[test]
fn successive_reregisters_last_wins() {
    let mut table = ServiceTable::<8>::new();
    for ep in [101u64, 102, 103, 104, 105] {
        assert!(table.register(key("svc"), ep));
    }
    assert_eq!(table.len(), 1);
    assert_eq!(table.lookup(&key("svc")), Some(105));
}

/// A full table still rejects a NEW name but accepts a replace of a
/// known name (restart must succeed even at capacity).
#[test]
fn full_table_rejects_new_but_replaces_known() {
    let mut table = ServiceTable::<2>::new();
    assert!(table.register(key("a"), 1));
    assert!(table.register(key("b"), 2));
    assert!(!table.register(key("c"), 3));
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("c")), None);

    assert!(table.register(key("a"), 9));
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("a")), Some(9));
    assert_eq!(table.lookup(&key("b")), Some(2));
}
