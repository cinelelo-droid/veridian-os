//! # Capability — Core Access Control Primitive
//!
//! A capability is a token that grants specific rights to a kernel object.
//! Inspired by the seL4 microkernel's capability model.

use core::fmt;

/// Capability Pointer — an integer index used by userspace to reference capabilities.
/// Resolved by walking the CNode radix tree.
#[allow(dead_code)]
pub type CPtr = u64;

/// Sentinel for "capability is not attached to a CDT node yet".
pub const CDT_NODE_NONE: u32 = u32::MAX;

/// Access rights that can be held on a capability.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CapRights(u32);

impl CapRights {
    #[allow(dead_code)]
    pub const NONE: Self = Self(0);
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const EXECUTE: Self = Self(1 << 2);
    pub const GRANT: Self = Self(1 << 3);
    pub const REVOKE: Self = Self(1 << 4);

    /// Full rights (all bits set).
    pub const ALL: Self = Self(0x1F);

    /// Read + Write (common data access pattern).
    pub const RW: Self = Self(Self::READ.0 | Self::WRITE.0);

    /// Read + Write + Grant (for delegation).
    #[allow(dead_code)]
    pub const RWG: Self = Self(Self::READ.0 | Self::WRITE.0 | Self::GRANT.0);

    /// The legal-rights mask for Vm-family capabilities (R0.5 §1.4 +
    /// `shared/src/r05_vm_policy.rs`): `READ|WRITE|GRANT|REVOKE`.
    /// `EXECUTE` is never legal on `Vm`/`Vcpu`/`GuestMemory` caps — these
    /// are not executable objects.
    pub const VM_FAMILY: Self =
        Self(Self::READ.0 | Self::WRITE.0 | Self::GRANT.0 | Self::REVOKE.0);

    /// The legal-rights mask for R0.6 `DmaDomain` (A16-D-4):
    /// `READ|WRITE|GRANT|REVOKE`. `EXECUTE` is rejected at the insert funnel.
    pub const DMA_DOMAIN_FAMILY: Self =
        Self(Self::READ.0 | Self::WRITE.0 | Self::GRANT.0 | Self::REVOKE.0);

    #[allow(dead_code)]
    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Mask (reduce) rights. The result has only the rights present in both.
    #[inline]
    pub const fn mask(self, mask: Self) -> Self {
        Self(self.0 & mask.0)
    }

    #[allow(dead_code)]
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Create a CapRights from raw bits.
    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }
}

impl core::ops::BitOr for CapRights {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl core::ops::BitAnd for CapRights {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl fmt::Debug for CapRights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        let mut flag = |name: &str, has: bool| -> fmt::Result {
            if has {
                if !first {
                    write!(f, "|")?;
                }
                write!(f, "{}", name)?;
                first = false;
            }
            Ok(())
        };
        flag("R", self.contains(Self::READ))?;
        flag("W", self.contains(Self::WRITE))?;
        flag("X", self.contains(Self::EXECUTE))?;
        flag("G", self.contains(Self::GRANT))?;
        flag("V", self.contains(Self::REVOKE))?;
        if first {
            write!(f, "NONE")?;
        }
        Ok(())
    }
}

/// Type tag for the object a capability references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CapType {
    /// Null / empty slot.
    Null = 0,
    /// Untyped memory region.
    Untyped = 1,
    /// Thread Control Block.
    Tcb = 2,
    /// Capability Node (capability table).
    CNode = 3,
    /// Synchronous IPC endpoint.
    Endpoint = 4,
    /// Asynchronous notification.
    Notification = 5,
    /// Virtual address space (page table root).
    VSpace = 6,
    /// Physical memory frame.
    Frame = 7,
    /// Direct CPU I/O Port capability.
    IoPort = 8,
    /// Hardware Interrupt capability.
    Interrupt = 9,
    /// Policy manager capability.
    Policy = 10,
    /// Memory-mapped I/O capability.
    IoMem = 11,
    /// Zero-Copy IPC Shared/Transferred Frame.
    SharedFrame = 12,
    /// VirtIO Device capability bound to Broker-authorized DmaDomain.
    ///
    /// Phase 14 / R0.5 §1.4 (named decision A1-D1): this is also the
    /// device-family grant type that carries virtualization authority —
    /// a `VirtioDevice` cap whose `object_ref` carries
    /// `crate::vm::VM_AUTHORITY_TAG` names a kernel-registered
    /// virtualization-authority object, never a device index. All
    /// `SYS_VIRTIO_*` paths bound-check `object_ref` against the device
    /// table and reject tagged refs.
    VirtioDevice = 13,
    /// Virtual machine object (R0.5 §1.1). Created only by
    /// `SYS_VM_CREATE` under a virtualization-authority grant.
    Vm = 14,
    /// Virtual CPU object (R0.5 §1.2). Created only by
    /// `SYS_VCPU_CREATE` from a `Vm` cap holding `WRITE`.
    Vcpu = 15,
    /// Guest-memory object (R0.5 §1.3). Its cap is produced only by
    /// `SYS_VM_DERIVE_GMEM` as a CDT child of the `Vm` cap.
    GuestMemory = 16,
    /// R0.6 DMA-domain object. Created by `SYS_DMA_DOMAIN_CREATE` under a
    /// `VirtioDevice`-family grant or a `Vm` cap with `WRITE` (§2.3).
    /// Mappings are `Frame`-backed and perms-aware (A16-D-5).
    DmaDomain = 17,
}

impl CapType {
    /// Vm-family types (R0.5): `Vm`, `Vcpu`, `GuestMemory`. Their legal
    /// rights set is `READ|WRITE|GRANT|REVOKE` — `EXECUTE` is never legal
    /// (policy note `shared/src/r05_vm_policy.rs`).
    #[inline]
    pub const fn is_vm_family(self) -> bool {
        matches!(self, Self::Vm | Self::Vcpu | Self::GuestMemory)
    }

    /// R0.6 `DmaDomain` cap (A16-D-1). Its legal rights set is
    /// `READ|WRITE|GRANT|REVOKE` — `EXECUTE` is never legal.
    #[inline]
    pub const fn is_dma_domain(self) -> bool {
        matches!(self, Self::DmaDomain)
    }
}

impl fmt::Display for CapType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => write!(f, "Null"),
            Self::Untyped => write!(f, "Untyped"),
            Self::Tcb => write!(f, "TCB"),
            Self::CNode => write!(f, "CNode"),
            Self::Endpoint => write!(f, "Endpoint"),
            Self::Notification => write!(f, "Notification"),
            Self::VSpace => write!(f, "VSpace"),
            Self::Frame => write!(f, "Frame"),
            Self::IoPort => write!(f, "IoPort"),
            Self::Interrupt => write!(f, "Interrupt"),
            Self::Policy => write!(f, "Policy"),
            Self::IoMem => write!(f, "IoMem"),
            Self::SharedFrame => write!(f, "SharedFrame"),
            Self::VirtioDevice => write!(f, "VirtioDevice"),
            Self::Vm => write!(f, "Vm"),
            Self::Vcpu => write!(f, "Vcpu"),
            Self::GuestMemory => write!(f, "GuestMemory"),
            Self::DmaDomain => write!(f, "DmaDomain"),
        }
    }
}

/// A capability — a typed, rights-restricted reference to a kernel object.
///
/// Capabilities are the only way userspace can reference kernel objects.
/// Each capability records:
/// - What type of object it refers to
/// - What rights the holder has
/// - An optional badge (set by Mint, used for IPC identification)
/// - A CDT node ID (for tracking delegation chains)
#[derive(Clone)]
pub struct Capability {
    /// Type of the referenced object.
    pub cap_type: CapType,
    /// Access rights.
    pub rights: CapRights,
    /// IPC badge — an unforgeable token set by the minting process.
    /// Used by servers to identify clients.
    pub badge: u64,
    /// Object-specific data (physical address, object index, etc.).
    pub object_ref: u64,
    /// CDT node ID — position in the Capability Derivation Tree.
    pub cdt_node: u32,
}

impl Capability {
    /// Create a new capability.
    pub fn new(cap_type: CapType, rights: CapRights, object_ref: u64) -> Self {
        Self {
            cap_type,
            rights,
            badge: 0,
            object_ref,
            cdt_node: CDT_NODE_NONE,
        }
    }

    /// Create a null (empty) capability.
    #[allow(dead_code)]
    pub const fn null() -> Self {
        Self {
            cap_type: CapType::Null,
            rights: CapRights::NONE,
            badge: 0,
            object_ref: 0,
            cdt_node: CDT_NODE_NONE,
        }
    }

    /// Check if this is a null capability.
    #[inline]
    pub fn is_null(&self) -> bool {
        self.cap_type == CapType::Null
    }

    /// Mint a derived capability with reduced rights and a badge.
    ///
    /// The new capability has rights = self.rights ∩ new_rights.
    /// The badge is set to identify the client in IPC.
    /// Returns None if the source doesn't have GRANT right.
    pub fn mint(&self, new_rights: CapRights, badge: u64) -> Option<Self> {
        if !self.rights.contains(CapRights::GRANT) {
            return None;
        }
        let mut object_ref = self.object_ref;
        let mut final_badge = badge;

        if self.cap_type == CapType::IoPort || self.cap_type == CapType::Interrupt {
            if badge != 0 {
                let parent_start = (self.object_ref & 0xFFFF) as u16;
                let parent_end = ((self.object_ref >> 16) & 0xFFFF) as u16;
                let child_start = (badge & 0xFFFF) as u16;
                let child_end = ((badge >> 16) & 0xFFFF) as u16;

                // The child sub-range must be non-empty/in-order
                // (child_start <= child_end) AND fully contained in the
                // parent range. Without the ordering check, an inverted
                // badge (start > end) would mint an invalid range cap.
                if child_start <= child_end
                    && child_start >= parent_start
                    && child_end <= parent_end
                {
                    object_ref = badge;
                    final_badge = 0;
                } else {
                    return None;
                }
            }
        }

        Some(Self {
            cap_type: self.cap_type,
            rights: self.rights.mask(new_rights),
            badge: final_badge,
            object_ref,
            cdt_node: CDT_NODE_NONE,
        })
    }

    /// Check if the capability has a specific right.
    #[inline]
    pub fn has_right(&self, right: CapRights) -> bool {
        self.rights.contains(right)
    }
}

impl fmt::Debug for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_null() {
            write!(f, "Cap(Null)")
        } else {
            write!(
                f,
                "Cap({}, rights={:?}, badge={:#x}, obj={:#x})",
                self.cap_type, self.rights, self.badge, self.object_ref
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: build an IoPort capability covering `[start, end]` (encoded as
    /// `(end << 16) | start` in `object_ref`, matching mint()'s decoding).
    fn ioport(start: u16, end: u16, rights: CapRights) -> Capability {
        Capability::new(
            CapType::IoPort,
            rights,
            ((end as u64) << 16) | (start as u64),
        )
    }

    /// Finding #2: mint() must reject an inverted sub-range badge
    /// (`child_start > child_end`). Without the `child_start <= child_end`
    /// guard, a user-controlled badge yields an inverted-range IoPort cap.
    #[test]
    fn mint_rejects_inverted_ioport_subrange() {
        let parent = ioport(0x0000, 0xFFFF, CapRights::ALL);
        // Inverted sub-range: start=0x100, end=0x0010 — both inside the
        // parent range, so the current (buggy) check passes.
        let inverted_badge = ((0x0010u64) << 16) | 0x0100u64;
        let child = parent.mint(CapRights::READ, inverted_badge);
        assert!(
            child.is_none(),
            "mint must reject an inverted (start>end) IoPort sub-range"
        );
    }

    /// Sanity: a valid, properly-ordered sub-range is still accepted.
    #[test]
    fn mint_accepts_valid_ioport_subrange() {
        let parent = ioport(0x0000, 0xFFFF, CapRights::ALL);
        let valid_badge = ((0x0100u64) << 16) | 0x0010u64; // [0x10, 0x100]
        let child = parent
            .mint(CapRights::READ, valid_badge)
            .expect("valid in-order sub-range must mint");
        // For IoPort, a non-zero badge becomes the new object_ref and the
        // badge field is cleared.
        assert_eq!(child.object_ref, valid_badge);
        assert_eq!(child.badge, 0);
    }

    /// Sanity: mint without GRANT is rejected (covers the primary guard).
    #[test]
    fn mint_without_grant_is_rejected() {
        let parent = Capability::new(CapType::Endpoint, CapRights::RW, 0x42);
        assert!(parent.mint(CapRights::READ, 0).is_none());
    }
}
