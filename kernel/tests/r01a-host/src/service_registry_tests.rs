//! Restart-safe service registration regressions (Lane 3, Wave 5).
//!
//! Every test walks the production name -> endpoint table in
//! `registry/src/table.rs` (mounted as `crate::service_table`): the same
//! replace-on-re-register logic the `registry` service binary runs. The
//! register/lookup wire protocol is unchanged; only stale-duplicate
//! retention is gone.

use crate::service_table::{RegisterOutcome, ServiceTable};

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
    assert_eq!(table.register(key("echo"), 11, 2), RegisterOutcome::Ok);
    assert_eq!(table.lookup(&key("echo")), Some(11));
    assert_eq!(table.len(), 1);

    // Restarted service registers the same name with a fresh endpoint.
    assert_eq!(table.register(key("echo"), 22, 2), RegisterOutcome::Ok);
    assert_eq!(table.len(), 1);
    assert_eq!(table.lookup(&key("echo")), Some(22));
}

/// Lookup of a never-registered name still misses (NOT_FOUND path intact).
#[test]
fn lookup_missing_still_errors() {
    let mut table = ServiceTable::<8>::new();
    assert_eq!(table.register(key("echo"), 11, 2), RegisterOutcome::Ok);
    assert_eq!(table.lookup(&key("nope")), None);
    assert_eq!(table.lookup(&key("")), None);
}

/// Distinct names coexist without disturbing each other.
#[test]
fn distinct_names_coexist() {
    let mut table = ServiceTable::<8>::new();
    assert_eq!(table.register(key("alpha"), 1, 2), RegisterOutcome::Ok);
    assert_eq!(table.register(key("beta"), 2, 2), RegisterOutcome::Ok);
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("alpha")), Some(1));
    assert_eq!(table.lookup(&key("beta")), Some(2));
    // Re-registering one name leaves the other binding live.
    assert_eq!(table.register(key("alpha"), 3, 2), RegisterOutcome::Ok);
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
        assert_eq!(table.register(key("svc"), ep, 2), RegisterOutcome::Ok);
    }
    assert_eq!(table.len(), 1);
    assert_eq!(table.lookup(&key("svc")), Some(105));
}

/// A full table still rejects a NEW name but accepts a replace of a
/// known name (restart must succeed even at capacity).
#[test]
fn full_table_rejects_new_but_replaces_known() {
    let mut table = ServiceTable::<2>::new();
    assert_eq!(table.register(key("a"), 1, 2), RegisterOutcome::Ok);
    assert_eq!(table.register(key("b"), 2, 2), RegisterOutcome::Ok);
    assert_eq!(table.register(key("c"), 3, 2), RegisterOutcome::Full);
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("c")), None);

    assert_eq!(table.register(key("a"), 9, 2), RegisterOutcome::Ok);
    assert_eq!(table.len(), 2);
    assert_eq!(table.lookup(&key("a")), Some(9));
    assert_eq!(table.lookup(&key("b")), Some(2));
}

/// Wave47 lane7 badge/identity: a foreign badge cannot re-register
/// (hijack) another client's name; the owner still can (restart), a
/// foreign client can register its own new name, and ownership is
/// reported before capacity at a full table.
#[test]
fn foreign_badge_cannot_hijack_registered_name() {
    let mut table = ServiceTable::<2>::new();
    // llm (badge 2) registers; vision (badge 3) tries to hijack.
    assert_eq!(table.register(key("llm_agent"), 11, 2), RegisterOutcome::Ok);
    assert_eq!(
        table.register(key("llm_agent"), 99, 3),
        RegisterOutcome::NotOwner
    );
    assert_eq!(table.lookup(&key("llm_agent")), Some(11));
    assert_eq!(table.len(), 1);
    // Badge 0 (never minted to a client) is foreign too.
    assert_eq!(
        table.register(key("llm_agent"), 98, 0),
        RegisterOutcome::NotOwner
    );
    // Owner restart replaces; foreign new name is fine.
    assert_eq!(table.register(key("llm_agent"), 12, 2), RegisterOutcome::Ok);
    assert_eq!(table.lookup(&key("llm_agent")), Some(12));
    assert_eq!(table.register(key("vision"), 21, 3), RegisterOutcome::Ok);
    // Full table: foreign hijack reports NotOwner, not Full; owner
    // replace still succeeds at capacity.
    assert_eq!(
        table.register(key("llm_agent"), 97, 3),
        RegisterOutcome::NotOwner
    );
    assert_eq!(table.register(key("llm_agent"), 13, 2), RegisterOutcome::Ok);
    assert_eq!(table.lookup(&key("llm_agent")), Some(13));
}
