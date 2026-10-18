//! # Capability System
//!
//! seL4-inspired capability-based access control for the VeridianOS microkernel.
//!
//! ## Components
//!
//! - [`capability`] — Core `Capability` struct with `CapRights` and `CapType`
//! - [`cnode`] — `CNode` capability table with radix-tree lookup
//! - [`cdt`] — Capability Derivation Tree for delegation tracking + cascade revocation
//! - [`untyped`] — `UntypedMemory` for physical memory management via Retype

pub mod capability;
pub mod cdt;
pub mod cnode;
pub mod space;
pub mod transfer_policy;
pub mod untyped;

/// Feature-gated deterministic failures used solely by the R0.1B.3 runtime
/// IPC atomicity fixture.
#[cfg(feature = "r01b-runtime-ipc")]
pub(crate) mod ipc_test;

use crate::mm::address::PhysAddr;

/// Initialize the capability system.
pub fn init() {
    crate::serial_println!("[CAP] Initializing capability system...");

    // Initialize the CDT with initial capacity
    {
        let mut cdt = cdt::CDT.lock();
        cdt.init(cdt::MAX_CDT_NODES);
    }

    crate::serial_println!("[CAP] CDT initialized ({} slots)", cdt::MAX_CDT_NODES);
}

/// Run self-tests for the capability subsystem.
pub fn self_test() {
    crate::serial_println!("[CAP] Running self-tests...");

    test_cnode();
    test_rights();
    test_cdt();
    test_untyped();

    crate::serial_println!("[CAP] All self-tests passed ✓");
}

/// Test CNode insert/lookup/remove operations.
fn test_cnode() {
    use capability::{CapRights, CapType, Capability};
    use cnode::CNode;

    let mut cn = CNode::new(4, 0, 0).expect("failed to create test CNode"); // 16 slots, no guard
    assert_eq!(cn.num_slots(), 16);

    // Insert
    let cap = Capability::new(CapType::Frame, CapRights::RW, 0x1000);
    assert!(cn.insert(3, cap).is_none()); // slot was empty

    // Lookup
    let found = cn.get(3).unwrap();
    assert_eq!(found.cap_type, CapType::Frame);
    assert_eq!(found.object_ref, 0x1000);
    assert!(found.has_right(CapRights::READ));
    assert!(found.has_right(CapRights::WRITE));

    // Empty slot
    assert!(cn.get(5).is_none());

    // Remove
    let removed = cn.remove(3).unwrap();
    assert_eq!(removed.cap_type, CapType::Frame);
    assert!(cn.get(3).is_none());

    crate::serial_println!("[CAP]   ✓ CNode: insert/lookup/remove OK (16 slots)");
}

/// Test capability rights enforcement and minting.
fn test_rights() {
    use capability::{CapRights, CapType, Capability};

    // Create cap with full rights + GRANT
    let root = Capability::new(CapType::Endpoint, CapRights::ALL, 0x42);

    // Mint with reduced rights
    let child = root.mint(CapRights::RW, 0xBEEF).unwrap();
    assert!(child.has_right(CapRights::READ));
    assert!(child.has_right(CapRights::WRITE));
    assert!(!child.has_right(CapRights::GRANT)); // Masked out
    assert!(!child.has_right(CapRights::EXECUTE));
    assert_eq!(child.badge, 0xBEEF);

    // Child without GRANT can't mint
    assert!(child.mint(CapRights::READ, 0).is_none());

    // Rights masking
    let rights = CapRights::ALL;
    let masked = rights.mask(CapRights::READ);
    assert!(masked.contains(CapRights::READ));
    assert!(!masked.contains(CapRights::WRITE));

    crate::serial_println!("[CAP]   ✓ Rights enforcement: mint + mask OK");
}

/// Test Capability Derivation Tree delegation and cascade revocation.
fn test_cdt() {
    use cdt::{CDT, principal_key};

    let mut cdt = CDT.lock();

    // Lane-09: the self-test charges the bootstrap CSpace principal.
    let owner = principal_key(1, 1);

    // Create a chain: A → B → C
    let (a, a_gen) = cdt.create_root(owner).unwrap();
    let (b, b_gen) = cdt.derive(a, owner).unwrap();
    let (c, c_gen) = cdt.derive(b, owner).unwrap();

    assert!(cdt.is_valid_at(a, a_gen));
    assert!(cdt.is_valid_at(b, b_gen));
    assert!(cdt.is_valid_at(c, c_gen));
    assert_eq!(cdt.depth(a), 0);
    assert_eq!(cdt.depth(b), 1);
    assert_eq!(cdt.depth(c), 2);

    let count_before = cdt.count();

    // Revoke B → should cascade to C, but A stays valid
    cdt.revoke(b);
    assert!(cdt.is_valid_at(a, a_gen)); // A still valid (parent)
    assert!(!cdt.is_valid_at(b, b_gen)); // B revoked
    assert!(!cdt.is_valid_at(c, c_gen)); // C cascade-revoked

    assert_eq!(cdt.count(), count_before - 2); // B and C freed

    // Clean up A
    cdt.revoke(a);
    assert!(!cdt.is_valid_at(a, a_gen));

    crate::serial_println!("[CAP]   ✓ CDT: delegation chain + cascade revocation OK");
}

/// Test Untyped Memory retype operations.
fn test_untyped() {
    use capability::CapType;
    use untyped::UntypedMemory;

    // Create a 1 MiB untyped region at physical address 0x10_0000
    let mut ut = UntypedMemory::new(PhysAddr::new(0x10_0000), 20); // 2^20 = 1 MiB
    assert_eq!(ut.size(), 1024 * 1024);
    assert_eq!(ut.free_space(), 1024 * 1024);

    // Retype: carve out 4 × 4 KiB Frame objects
    let result = ut.retype(CapType::Frame, 12, 4).unwrap(); // 2^12 = 4 KiB
    assert_eq!(result.phys_base.as_u64(), 0x10_0000);
    assert_eq!(result.object_size, 4096);
    assert_eq!(result.count, 4);
    assert_eq!(ut.free_space(), 1024 * 1024 - 4 * 4096);

    // Retype: carve out 1 × 64 KiB CNode
    let result2 = ut.retype(CapType::CNode, 16, 1).unwrap(); // 2^16 = 64 KiB
    assert_eq!(result2.object_size, 65536);
    // Watermark should be aligned to 64 KiB boundary
    assert!(result2.phys_base.as_u64() & 0xFFFF == 0);

    // Retype error: too large
    let too_big = ut.retype(CapType::Frame, 20, 1); // 1 MiB — won't fit
    assert!(too_big.is_err());

    // Reset (simulating full revoke)
    ut.reset();
    assert_eq!(ut.free_space(), 1024 * 1024);

    crate::serial_println!("[CAP]   ✓ Untyped: retype + watermark + reset OK");
}
