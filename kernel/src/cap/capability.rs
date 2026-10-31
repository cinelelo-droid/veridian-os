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

/// R-19-1 (§1.3): sentinel generation for capabilities that do not name a
/// registry slot (`IoPort`, `Interrupt`, `Policy`, `SharedFrame`,
/// `VirtioDevice`, `VSpace`, `Authority`, `Null`). Allocation never
/// assigns `0`, so a `0` stamp can never collide with a live instance.
pub const GEN_NONE: u32 = 0;

/// R-19-1 (§1.3): a handle returned by `CapabilitySpace::alloc_*` — the
/// 1-based table index plus the generation the slot was allocated at.
/// `for_object` consumes it so a registry-backed `Capability` is always
/// stamped with the exact instance it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectHandle {
    /// 1-based registry index (`object_ref` on the resulting capability).
    pub id: u64,
    /// Registry-slot generation stamped at allocation time.
    pub generation: u32,
}

impl ObjectHandle {
    /// F-20-2: "no owner" stamp for metadata fields that cannot name a
    /// live registry slot.  `id: 0` is not a valid registry index and
    /// `generation: 0` (`GEN_NONE`) never matches a live slot, so a
    /// `slot_matches_handle` check against `NONE` always fails closed.
    pub const NONE: Self = Self {
        id: 0,
        generation: GEN_NONE,
    };
}

/// R-19-1 (§1.3): which registry table a `CapType` resolves to. `Frame` and
/// `IoMem` share the `frames` table — the identity triple is `(table,
/// index, generation)`, and both tags map to `TableId::Frame`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TableId {
    /// `cnodes` table.
    CNode,
    /// `untypeds` table.
    Untyped,
    /// `endpoints` table.
    Endpoint,
    /// `notifications` table.
    Notification,
    /// `tcbs` table.
    Tcb,
    /// `frames` table (shared by `Frame` and `IoMem`).
    Frame,
    /// `vms` table.
    Vm,
    /// `vcpus` table.
    Vcpu,
    /// `gmems` table.
    Gmem,
    /// `dma_domains` table.
    DmaDomain,
    /// `shared_frames` table (A-D1-1).
    SharedFrame,
}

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

    /// The legal-rights mask for A-D1-1 `SharedFrame`:
    /// `READ|WRITE|GRANT|REVOKE`. `EXECUTE` is never legal — a delegated
    /// GPA-scoped window is data, not an executable object; the insert
    /// funnel and the map door both refuse it.
    pub const SHARED_FRAME_FAMILY: Self =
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
    /// A-D1-1 (R0_14 D-1 / ADR-0002): GPA-scoped delegated window over a
    /// `GuestMemory` — a registry-backed object created only by
    /// `SYS_SHAREDFRAME_DERIVE` as a CDT child of a GRANT-held gmem cap,
    /// giving a holder install/uninstall authority over a bounded
    /// guest-physical span without holding the whole guest's memory cap.
    SharedFrame = 12,
    /// VirtIO Device capability bound to Broker-authorized DmaDomain.
    ///
    /// R0.8 §6 / R0_E1 §4 row 13 (Phase 24.5b): a pure **device handle** —
    /// identity + generation, authorizing the `SYS_VIRTIO_*` device verbs
    /// and serving as the `SYS_DMA_ATTACH_DEVICE`/`DETACH` device
    /// argument. The retired `VM_AUTHORITY_TAG` overload (a tagged
    /// `VirtioDevice` cap carrying virtualization authority) no longer
    /// exists; virtualization authority is the `Authority` type below.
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
    /// R0.8 §6 authority object (R0_E1 §4 row 18): a kernel-issued grant
    /// of a non-device capability class — `object_ref` packs the u8 grant
    /// class (1=`VM_HOSTING`, 2=`DEVICE_DMA`, 3=`BROKER_FACING`).
    ///
    /// Structural properties (contract §6, enforced in `cap/space.rs`):
    /// issued ONLY by `SYS_DEVICE_CLAIM` (Phase 24.3), non-retypeable
    /// (`validate_retype_request` has no arm), non-delegable over every
    /// channel (COPY/MINT/MOVE and IPC transfer reject unconditionally),
    /// mint-once per claim per class, generation-exact via the claim
    /// generation recorded in the CDT-anchored install set. Fixed `R|W`
    /// rights at issuance — never `GRANT`, which is what makes the
    /// unconditional delegation rejection indistinguishable from a
    /// missing-rights rejection at the syscall boundary.
    Authority = 18,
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

    /// R0.8 §6 `Authority` cap: the legal-rights set is exactly `R|W` —
    /// fixed at issuance (R0_E1 §4 row 18). `GRANT` is never legal, which
    /// is what makes the cap structurally non-delegable; the insert
    /// funnel rejects any wider stamp.
    #[inline]
    pub const fn is_authority(self) -> bool {
        matches!(self, Self::Authority)
    }

    /// A-D1-1 `SharedFrame` cap. Its legal rights set is
    /// `READ|WRITE|GRANT|REVOKE` — `EXECUTE` is never legal (refused at
    /// the insert funnel and at `SYS_SHAREDFRAME_MAP`).
    #[inline]
    pub const fn is_shared_frame(self) -> bool {
        matches!(self, Self::SharedFrame)
    }

    /// A-19-4 (§3.8): the legal-rights mask for the first capability of a
    /// newly created object of this type. Vm-family and `DmaDomain` caps
    /// are `R|W|G|V` (`EXECUTE` is never legal — the insert funnel
    /// enforces it); `Authority` is exactly `R|W` (R0.8 §6); every other
    /// retyped object gets the full mask.
    #[inline]
    pub const fn family_mask(self) -> CapRights {
        if self.is_vm_family() {
            CapRights::VM_FAMILY
        } else if self.is_dma_domain() {
            CapRights::DMA_DOMAIN_FAMILY
        } else if self.is_shared_frame() {
            CapRights::SHARED_FRAME_FAMILY
        } else if self.is_authority() {
            CapRights::RW
        } else {
            CapRights::ALL
        }
    }

    /// R-19-1 (§1.3): the registry table this `CapType` names, or `None`
    /// for non-registry types that pack a range/address/authority ref into
    /// `object_ref`.
    #[inline]
    pub const fn registry_table(self) -> Option<TableId> {
        match self {
            Self::Untyped => Some(TableId::Untyped),
            Self::Tcb => Some(TableId::Tcb),
            Self::CNode => Some(TableId::CNode),
            Self::Endpoint => Some(TableId::Endpoint),
            Self::Notification => Some(TableId::Notification),
            Self::Frame | Self::IoMem => Some(TableId::Frame),
            Self::Vm => Some(TableId::Vm),
            Self::Vcpu => Some(TableId::Vcpu),
            Self::GuestMemory => Some(TableId::Gmem),
            Self::DmaDomain => Some(TableId::DmaDomain),
            Self::SharedFrame => Some(TableId::SharedFrame),
            _ => None,
        }
    }
}

/// A-19-4 (§3.8, F-5): rights on the first capability of a newly created
/// object, derived from the authority capability that produced it.
///
/// `READ`, `WRITE` and `GRANT` are intersected with the authority's
/// rights; `REVOKE` is always granted when legal for the family (without
/// it the creator could never destroy what it created); `EXECUTE` comes
/// from the family mask alone and is deliberately not intersected —
/// `EXECUTE` on `Untyped` has no defined meaning (PLAN-PHASE19 ruling 3).
pub const fn created_cap_rights(child: CapType, authority: CapRights) -> CapRights {
    const INTERSECTED: CapRights =
        CapRights(CapRights::READ.0 | CapRights::WRITE.0 | CapRights::GRANT.0);
    let family = child.family_mask();
    let inherited = CapRights(family.0 & (authority.0 | !INTERSECTED.0));
    CapRights(inherited.0 | (family.0 & CapRights::REVOKE.0))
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
            Self::Authority => write!(f, "Authority"),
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
/// - A registry-object handle (`object_ref`, `object_gen`)
/// - A CDT node ID and generation (`cdt_node`, `cdt_gen`)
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
    /// R-19-1: generation of the registry slot named by `object_ref`;
    /// `GEN_NONE` for non-registry types.
    pub object_gen: u32,
    /// CDT node ID — position in the Capability Derivation Tree.
    pub cdt_node: u32,
    /// R-19-1: generation of the CDT edge this cap was minted on;
    /// `GEN_NONE` while the node is not yet allocated.
    pub cdt_gen: u32,
}

impl Capability {
    /// Create a capability for a *non-registry* type (`IoPort`,
    /// `Interrupt`, `Policy`, `VirtioDevice`, `VSpace`,
    /// `Null`). For registry objects use `for_object`.
    pub fn new(cap_type: CapType, rights: CapRights, object_ref: u64) -> Self {
        Self {
            cap_type,
            rights,
            badge: 0,
            object_ref,
            object_gen: GEN_NONE,
            cdt_node: CDT_NODE_NONE,
            cdt_gen: GEN_NONE,
        }
    }

    /// R-19-1 (§1.3): create a capability for a registry object. The
    /// `ObjectHandle` carries both the index and the generation, so the
    /// stamp cannot be forgotten.
    pub fn for_object(cap_type: CapType, rights: CapRights, handle: ObjectHandle) -> Self {
        Self {
            cap_type,
            rights,
            badge: 0,
            object_ref: handle.id,
            object_gen: handle.generation,
            cdt_node: CDT_NODE_NONE,
            cdt_gen: GEN_NONE,
        }
    }

    /// REV-01: the exact registry identity this capability names
    /// (`object_ref` + `object_gen`) — the use-side resolver key.
    pub const fn object_handle(&self) -> ObjectHandle {
        ObjectHandle {
            id: self.object_ref,
            generation: self.object_gen,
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
            object_gen: GEN_NONE,
            cdt_node: CDT_NODE_NONE,
            cdt_gen: GEN_NONE,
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
    /// R0.8 §6: `Authority` is unconditionally non-delegable — rejected
    /// before the rights check so no rights mask can ever mint one.
    pub fn mint(&self, new_rights: CapRights, badge: u64) -> Option<Self> {
        if self.cap_type == CapType::Authority {
            return None;
        }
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
                    if self.cap_type == CapType::Interrupt {
                        // 36.5 (A-36-3): the authored config lives in
                        // `object_ref`'s upper dword — the badge
                        // rewrites only the range it describes
                        // (bits 0..32). Masking the badge there both
                        // preserves a claim-minted authored record on
                        // delegation and removes a forge path (upper
                        // bits could otherwise smuggle a fake record).
                        object_ref = (badge & !INTERRUPT_AUTHORED_MASK)
                            | (self.object_ref & INTERRUPT_AUTHORED_MASK);
                    } else {
                        // F-CNODE-1-8: an IoPort's `object_ref` encodes a
                        // single dword (start|end) — mask the badge to the
                        // encoded dword so upper badge bits can't smuggle a
                        // fake record the way the Interrupt arm guards.
                        object_ref = badge & 0xFFFF_FFFF;
                    }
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
            object_gen: self.object_gen,
            cdt_node: CDT_NODE_NONE,
            cdt_gen: GEN_NONE,
        })
    }

    /// Check if the capability has a specific right.
    #[inline]
    pub fn has_right(&self, right: CapRights) -> bool {
        self.rights.contains(right)
    }

    /// R0.8 §5: the IRQ line this Interrupt cap names when its range is
    /// exactly one line — `Some(line)` for `start == end`, `None` for a
    /// multi-line range. `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK` fail closed
    /// on `None` (the range encoding is `(end << 16) | start`, matching
    /// mint()'s sub-range decoding).
    pub const fn interrupt_singleton_line(&self) -> Option<u16> {
        let start = (self.object_ref & 0xFFFF) as u16;
        let end = ((self.object_ref >> 16) & 0xFFFF) as u16;
        if start == end { Some(start) } else { None }
    }

    /// 36.5 / A-36-3: stamp the authored INTx redirection record into
    /// `object_ref`'s upper dword (claim-minted `Interrupt` singletons
    /// only — the kernel stamps it; a user badge can never set it, the
    /// sub-range path in [`Self::mint`] masks badge bits ≥ 32). The
    /// authored config therefore rides this cap's record through copy
    /// and mint. No-op on a non-`Interrupt` cap.
    #[must_use]
    pub fn with_interrupt_authored(mut self, authored: InterruptAuthored) -> Self {
        if matches!(self.cap_type, CapType::Interrupt) {
            let encoded = IRQ_AUTH_PRESENT
                | u64::from(authored.level as u8) << 1
                | u64::from(authored.active_low as u8) << 2
                | u64::from(authored.dest) << 8;
            self.object_ref =
                (self.object_ref & !INTERRUPT_AUTHORED_MASK) | (encoded << 32);
        }
        self
    }

    /// The authored INTx redirection record this `Interrupt` cap
    /// carries, if the claim mint stamped one (`A-36-3`). `None` on a
    /// non-`Interrupt` cap, on the bare `0xFF0000` range cap, and on
    /// any cap minted for a line with no authored record — the bind
    /// door programs the fixed edge/high/physical-0 shape in those
    /// cases.
    #[must_use]
    pub const fn interrupt_authored(&self) -> Option<InterruptAuthored> {
        if !matches!(self.cap_type, CapType::Interrupt) {
            return None;
        }
        let encoded = (self.object_ref >> 32) as u32;
        if encoded & 1 == 0 {
            return None;
        }
        Some(InterruptAuthored {
            dest: (encoded >> 8) as u8,
            level: encoded & 2 != 0,
            active_low: encoded & 4 != 0,
        })
    }
}

/// 36.5 / A-36-3: the decoded authored INTx redirection record — the
/// three fields an MADT interrupt-source override (or the conforming
/// default) fixes for one line: physical destination, trigger mode,
/// polarity. Encode/decode is kernel-side; userland never constructs
/// the authored dword.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterruptAuthored {
    /// Physical destination APIC id (RTE hi bits 31:24).
    pub dest: u8,
    /// `true` = level-triggered (RTE lo bit 15); `false` = edge.
    pub level: bool,
    /// `true` = active-low polarity (RTE lo bit 13); `false` = high.
    pub active_low: bool,
}

/// The `object_ref` upper dword — the Interrupt cap's authored-record
/// field. Kept clear of the `(end << 16) | start` range encoding the
/// low dword carries.
const INTERRUPT_AUTHORED_MASK: u64 = 0xFFFF_FFFF_0000_0000;
/// Authored-record-present bit inside that dword (bit 0 of
/// `object_ref >> 32`); level at bit 1, active-low at bit 2, physical
/// destination APIC id at bits 15:8.
const IRQ_AUTH_PRESENT: u64 = 0x1;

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

// §1.11: the generation additions must not grow `Capability` beyond 40
// bytes. `Option` uses the `CapType` niche for `None`, so the bound is on
// the padded struct itself. This is a compile-time tripwire, not a test.
const _: () = assert!(core::mem::size_of::<Option<Capability>>() <= 40);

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
