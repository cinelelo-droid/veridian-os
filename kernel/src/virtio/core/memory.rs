//! Guest memory abstraction (minimal, transport-neutral).

use core::sync::atomic::{AtomicU64, Ordering};

use crate::virtio::core::access::MemoryAccess;
use crate::virtio::core::address::GuestAddress;
use crate::virtio::core::error::MemoryError;

/// Host-local allocator for guest address-space domain identifiers (VIO-4R4).
///
/// Domain IDs identify a **guest address space**, not a Rust object. Trusted
/// adapters (or a future VMM memory manager) allocate or assign IDs. Two handles
/// for the same guest map must share one ID; independent maps must not.
///
/// This allocator is process-local and non-wrapping. It does not touch guest
/// physical memory and uses no `unsafe`.
static NEXT_MEMORY_DOMAIN_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque identifier for a guest address-space domain (VIO-4R4).
///
/// # Trusted-adapter boundary
///
/// Only the VMM / adapter that owns the guest map may mint or share domain IDs.
/// The VirtIO core treats a matching [`MemoryDomainId`] as proof that two
/// handles refer to the same address space. Pointer identity of Rust objects is
/// **not** used.
///
/// There is no public arbitrary constructor. Use [`MemoryDomainId::allocate`]
/// for host-side test/mock maps, or have the memory manager inject an ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct MemoryDomainId(u64);

impl MemoryDomainId {
    /// Allocate a fresh non-wrapping domain id (host-side / adapter use).
    pub fn allocate() -> core::result::Result<Self, MemoryDomainExhausted> {
        loop {
            let cur = NEXT_MEMORY_DOMAIN_ID.load(Ordering::Relaxed);
            if cur == u64::MAX {
                return Err(MemoryDomainExhausted);
            }
            match NEXT_MEMORY_DOMAIN_ID.compare_exchange_weak(
                cur,
                cur + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(Self(cur)),
                Err(_) => continue,
            }
        }
    }

    /// Raw value for diagnostics only (not a capability).
    #[inline]
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Domain id space exhausted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryDomainExhausted;

/// Minimal guest-memory surface for the VirtIO core.
///
/// Design notes (ADR-0007):
/// - Byte-oriented API; no raw pointers in the public surface.
/// - Callers should `validate_range` before multi-step interpret-and-act sequences
///   when they need a stable failure mode; implementations may still re-check.
/// - Fragmented maps are allowed; the trait does not require a linear GPAHVA.
/// - Generic multi-byte [`Self::read_bytes`]/[`Self::write_bytes`] are **not**
///   the commit mechanism for virtqueue control fields (see [`QueueControlMemory`]).
/// - [`Self::domain_id`] identifies the guest address space (VIO-4R4). Clones and
///   alternate handles of the same space must return the same id.
///
/// Mutability: `write_bytes` takes `&mut self` so simple mocks need no interior
/// mutability. Concurrent backends can wrap shared state and use a thin
/// exclusive facade.
pub trait GuestMemory {
    /// Guest address-space domain this handle belongs to (VIO-4R4).
    ///
    /// Must be stable for the lifetime of the map. Handles for the same guest
    /// space return equal ids even when they are distinct Rust objects.
    fn domain_id(&self) -> MemoryDomainId;

    /// Validate that `[address, address+length)` is mapped for `access`.
    ///
    /// Empty length must succeed if `address` is within an allowed region or
    /// equals a region's exclusive end (implementation-defined for empty at end);
    /// the sandbox mock will accept empty ranges at any address that does not
    /// overflow.
    fn validate_range(
        &self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> Result<(), MemoryError>;

    /// Read exactly `output.len()` bytes starting at `address`.
    ///
    /// No coherent multi-byte field guarantee; used for descriptors and payloads.
    fn read_bytes(&self, address: GuestAddress, output: &mut [u8]) -> Result<(), MemoryError>;

    /// Write exactly `input.len()` bytes starting at `address`.
    ///
    /// May tear or leave partial bytes on `Err`. **Must not** be used for
    /// `avail.idx` / `used.idx` / event/flag control fields (VIO-4R2).
    fn write_bytes(&mut self, address: GuestAddress, input: &[u8]) -> Result<(), MemoryError>;
}

/// Coherent little-endian 16-bit control-field access for virtqueue rings (VIO-4R2).
///
/// # `load_le16_control`
///
/// - Returns a coherent `u16` (never a mix of two values).
/// - On `Err`, no partial value is returned.
/// - Address should be 2-byte aligned for control fields.
///
/// # `store_le16_control`
///
/// - `Ok` means the entire value is guest-visible.
/// - `Err` guarantees the guest-visible value is **unchanged** (no torn write).
/// - Never leaves only one byte of a `u16` published.
///
/// Real adapters map these to appropriately coherent/atomic backend operations
/// plus the barriers from [`crate::virtio::core::notify::QueueMemoryOrdering`]. The core never
/// emits architecture-specific fences.
pub trait QueueControlMemory: GuestMemory {
    /// Coherent load of a little-endian `u16` control field.
    fn load_le16_control(&self, address: GuestAddress) -> Result<u16, MemoryError>;

    /// All-or-nothing store of a little-endian `u16` control field.
    fn store_le16_control(&mut self, address: GuestAddress, value: u16) -> Result<(), MemoryError>;
}
