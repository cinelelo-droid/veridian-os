//! # Capability Space Manager
//!
//! Owns CNodes and capability-addressable kernel objects used by syscalls.
//!
//! Uses static pre-allocated arrays to achieve zero-dynamic-allocation.

use spin::Mutex;

use crate::ipc::endpoint::IpcEndpoint;
use crate::ipc::notification::Notification;
use crate::mm::address::PhysAddr;
use crate::sched::lifetime::TcbIdentity;

use super::capability::{CDT_NODE_NONE, CapRights, CapType, Capability};
use super::cdt::{CDT, MAX_CDT_NODES};
use super::cnode::CNode;
use super::transfer_policy::destination_cnode_allows_insert;
use super::untyped::UntypedMemory;

const ROOT_CNODE_RADIX_BITS: u8 = 12;
const ROOT_SELF_SLOT: usize = 0;
const ROOT_UNTYPED_SLOT: usize = 1;
const ROOT_IOPORT_SLOT: usize = 2;
const ROOT_INTERRUPT_SLOT: usize = 3;
const ROOT_FRAME_UNTYPED_SLOT: usize = 23;
const ROOT_POLICY_SLOT: usize = 30;
// 4 MiB pools: PMM fragmentation at INIT bootstrap time cannot guarantee an
// order-11 (8 MiB) buddy block, so orders stay at the buddy-safe maximum.
const BOOTSTRAP_UNTYPED_ORDER: usize = 10; // 4 MiB
const FRAME_UNTYPED_ORDER: usize = 10; // 4 MiB
const ENDPOINT_OBJECT_SIZE_BITS: u8 = 6; // 64 bytes logical object size
const NOTIFICATION_OBJECT_SIZE_BITS: u8 = 6; // 64 bytes logical object size
const TCB_OBJECT_SIZE_BITS: u8 = 11; // 2 KiB logical TCB object size
const FRAME_OBJECT_SIZE_BITS_4K: u8 = 12;
const MIN_CNODE_RADIX_BITS: u8 = 4;
const MAX_CNODE_RADIX_BITS: u8 = 12;
const MAX_CSPACE_WALK_DEPTH: usize = 8;
const MAX_MAPPINGS: usize = 4;

/// Bootstrap distribution profile for a new process root CSpace (ADR-0005).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RootCspaceProfile {
    /// Self CNode + one bootstrap Untyped. Enough for a process to retype
    /// its own objects; all further authority arrives by explicit
    /// mint/IPC grant.
    Minimal,
    /// System-manager grant: additionally the global authority mint
    /// sources (IoPort 0..65535, Interrupt 0..255, Policy), the frame
    /// Untyped, and the reserved/MMIO and framebuffer regions. Reserved
    /// for the kernel loader's directly-loaded system process (init).
    SystemManager,
}

const MAX_REGISTRY_CNODES: usize = 256;
const MAX_REGISTRY_UNTYPEDS: usize = 256;
const MAX_REGISTRY_ENDPOINTS: usize = 256;
const MAX_REGISTRY_NOTIFICATIONS: usize = 256;
const MAX_REGISTRY_TCBS: usize = 256;
const MAX_REGISTRY_FRAMES: usize = 12288;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameMapping {
    pub vspace_root: PhysAddr,
    pub user_vaddr: u64,
    pub map_flags: u64,
    pub mapper_cspace_root: u64,
}

#[derive(Clone)]
pub struct FrameObject {
    phys_base: PhysAddr,
    size_bits: u8,
    owner_cspace_root: u64,
    mappings: [Option<FrameMapping>; MAX_MAPPINGS],
}

impl FrameObject {
    pub(crate) fn phys_base(&self) -> PhysAddr {
        self.phys_base
    }

    pub(crate) fn size_bits(&self) -> u8 {
        self.size_bits
    }

    pub(crate) fn owner_cspace_root(&self) -> u64 {
        self.owner_cspace_root
    }

    pub(crate) fn mappings(&self) -> &[Option<FrameMapping>; MAX_MAPPINGS] {
        &self.mappings
    }

    /// True when a mapping-metadata slot is free. Frame-map
    /// admission must check this BEFORE installing the PTE
    /// (wave47 lane3): a mapping installed with no metadata slot
    /// is invisible to unmap/revoke/teardown and can never be
    /// reclaimed.
    pub(crate) fn has_free_mapping_slot(&self) -> bool {
        self.mappings.iter().any(|slot| slot.is_none())
    }

    /// Record a mapping; returns false (recording nothing) when
    /// the metadata table is full. Callers that already installed
    /// the PTE must roll it back on false — never drop silently.
    pub(crate) fn add_mapping(
        &mut self,
        vspace_root: PhysAddr,
        user_vaddr: u64,
        map_flags: u64,
        mapper_cspace_root: u64,
    ) -> bool {
        let mapping = FrameMapping {
            vspace_root,
            user_vaddr,
            map_flags,
            mapper_cspace_root,
        };
        for slot in self.mappings.iter_mut() {
            if slot.is_none() {
                *slot = Some(mapping);
                return true;
            }
        }
        false
    }

    pub(crate) fn remove_mapping_exact(&mut self, mapping: FrameMapping) -> bool {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if *m == mapping {
                    *slot = None;
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn update_mapping_flags(&mut self, mapping: FrameMapping, new_flags: u64) -> bool {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if *m == mapping {
                    m.map_flags = new_flags;
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TcbObject {
    _phys_base: PhysAddr,
    _size_bits: u8,
    priority: u8,
    bound_thread: Option<TcbIdentity>,
}

impl TcbObject {
    pub(crate) fn priority(&self) -> u8 {
        self.priority
    }

    pub(crate) fn set_priority(&mut self, priority: u8) {
        self.priority = priority;
    }

    pub(crate) fn bound_thread(&self) -> Option<TcbIdentity> {
        self.bound_thread
    }

    pub(crate) fn bind_thread(&mut self, identity: TcbIdentity) {
        self.bound_thread = Some(identity);
    }

    pub(crate) fn unbind_thread(&mut self) {
        self.bound_thread = None;
    }
}

/// Global capability-space/object registry.
pub static CAP_SPACE: Mutex<CapabilitySpace> = Mutex::new(CapabilitySpace::new());

pub struct CapabilitySpace {
    cnodes: [Option<CNode>; MAX_REGISTRY_CNODES],
    untypeds: [Option<UntypedMemory>; MAX_REGISTRY_UNTYPEDS],
    endpoints: [Option<IpcEndpoint>; MAX_REGISTRY_ENDPOINTS],
    notifications: [Option<Notification>; MAX_REGISTRY_NOTIFICATIONS],
    tcbs: [Option<TcbObject>; MAX_REGISTRY_TCBS],
    frames: [Option<FrameObject>; MAX_REGISTRY_FRAMES],
}

impl CapabilitySpace {
    pub const fn new() -> Self {
        Self {
            cnodes: [const { None }; MAX_REGISTRY_CNODES],
            untypeds: [const { None }; MAX_REGISTRY_UNTYPEDS],
            endpoints: [const { None }; MAX_REGISTRY_ENDPOINTS],
            notifications: [const { None }; MAX_REGISTRY_NOTIFICATIONS],
            tcbs: [const { None }; MAX_REGISTRY_TCBS],
            frames: [const { None }; MAX_REGISTRY_FRAMES],
        }
    }

    fn alloc_object<T>(table: &mut [Option<T>], value: T) -> Result<u64, &'static str> {
        for (i, slot) in table.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(value);
                return Ok((i + 1) as u64); // 1-based object IDs
            }
        }
        Err("capability space table full")
    }

    /// Undo a registry allocation whose capability was never
    /// published (retype refusal cleanup, wave47 lane3). Dropping
    /// a `CNode` entry also returns its slot block to the pool.
    fn free_retyped_object(&mut self, object_type: CapType, id: u64) {
        if id == 0 {
            return;
        }
        let index = (id - 1) as usize;
        match object_type {
            CapType::Endpoint => {
                if let Some(slot) = self.endpoints.get_mut(index) {
                    *slot = None;
                }
            }
            CapType::Notification => {
                if let Some(slot) = self.notifications.get_mut(index) {
                    *slot = None;
                }
            }
            CapType::CNode => {
                if let Some(slot) = self.cnodes.get_mut(index) {
                    *slot = None;
                }
            }
            CapType::Tcb => {
                if let Some(slot) = self.tcbs.get_mut(index) {
                    *slot = None;
                }
            }
            CapType::Frame | CapType::IoMem => {
                if let Some(slot) = self.frames.get_mut(index) {
                    *slot = None;
                }
            }
            _ => {}
        }
    }

    fn get_object<T>(table: &[Option<T>], id: u64) -> Option<&T> {
        if id == 0 {
            return None;
        }
        table.get((id - 1) as usize)?.as_ref()
    }

    fn get_object_mut<T>(table: &mut [Option<T>], id: u64) -> Option<&mut T> {
        if id == 0 {
            return None;
        }
        table.get_mut((id - 1) as usize)?.as_mut()
    }

    fn alloc_cnode(&mut self, cnode: CNode) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.cnodes, cnode)
    }

    fn alloc_untyped(&mut self, ut: UntypedMemory) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.untypeds, ut)
    }

    fn alloc_endpoint(&mut self, ep: IpcEndpoint) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.endpoints, ep)
    }

    fn alloc_notification(&mut self, notif: Notification) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.notifications, notif)
    }

    fn alloc_tcb(&mut self, tcb: TcbObject) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.tcbs, tcb)
    }

    fn alloc_frame(&mut self, frame: FrameObject) -> Result<u64, &'static str> {
        Self::alloc_object(&mut self.frames, frame)
    }

    pub(crate) fn cnode(&self, id: u64) -> Option<&CNode> {
        Self::get_object(&self.cnodes, id)
    }

    pub(crate) fn frame_owner_cspace_root(&self, id: u64) -> Option<u64> {
        Self::get_object(&self.frames, id).map(|frame| frame.owner_cspace_root())
    }

    pub(crate) fn cnode_mut(&mut self, id: u64) -> Option<&mut CNode> {
        Self::get_object_mut(&mut self.cnodes, id)
    }

    fn untyped(&self, id: u64) -> Option<&UntypedMemory> {
        Self::get_object(&self.untypeds, id)
    }

    fn untyped_mut(&mut self, id: u64) -> Option<&mut UntypedMemory> {
        Self::get_object_mut(&mut self.untypeds, id)
    }

    pub(crate) fn notification_mut(&mut self, id: u64) -> Option<&mut Notification> {
        Self::get_object_mut(&mut self.notifications, id)
    }

    pub(crate) fn endpoint_mut(&mut self, id: u64) -> Option<&mut IpcEndpoint> {
        Self::get_object_mut(&mut self.endpoints, id)
    }

    fn tcb_mut(&mut self, id: u64) -> Option<&mut TcbObject> {
        Self::get_object_mut(&mut self.tcbs, id)
    }

    fn frame_mut(&mut self, id: u64) -> Option<&mut FrameObject> {
        Self::get_object_mut(&mut self.frames, id)
    }

    fn ensure_root_cdt_node(cap: &mut Capability) -> Result<(), &'static str> {
        if cap.cdt_node != CDT_NODE_NONE {
            return Ok(());
        }
        let Some(root) = CDT.lock().create_root() else {
            return Err("failed to allocate CDT root node");
        };
        cap.cdt_node = root;
        Ok(())
    }

    fn derive_cdt_node(parent: u32) -> Result<u32, &'static str> {
        let mut cdt = CDT.lock();
        if !cdt.is_valid(parent) {
            return Err("source capability has invalid CDT node");
        }
        cdt.derive(parent).ok_or("failed to derive CDT node")
    }

    pub fn lookup_cap_in_cnode(
        &self,
        cnode_id: u64,
        cptr: u64,
    ) -> Result<Capability, &'static str> {
        let slot_index = cptr as usize;

        let cnode = self.cnode(cnode_id).ok_or("CNode object does not exist")?;

        if slot_index >= cnode.num_slots() {
            return Err("CPtr index out of bounds");
        }

        match cnode.get(slot_index) {
            Some(cap) => Ok(cap.clone()),
            None => {
                crate::serial_println!(
                    "[DEBUG] lookup_cap_in_cnode: cnode_id={}, slot_index={} is None",
                    cnode_id,
                    slot_index
                );
                Err("invalid capability pointer")
            }
        }
    }

    fn insert_cap_slot(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
    ) -> Result<(), &'static str> {
        let Some(cnode) = self.cnode_mut(cnode_id) else {
            return Err("invalid CNode object");
        };

        if slot >= cnode.num_slots() {
            return Err("destination slot out of range");
        }

        if cnode.get(slot).is_some() {
            return Err("destination slot already occupied");
        }

        Self::ensure_root_cdt_node(&mut cap)?;
        let replaced = cnode.insert(slot, cap);
        debug_assert!(replaced.is_none());
        Ok(())
    }

    fn destination_slot_is_empty(&self, cnode_id: u64, slot: usize) -> Result<(), &'static str> {
        let cnode = self
            .cnode(cnode_id)
            .ok_or("invalid destination CNode object")?;
        if slot >= cnode.num_slots() {
            return Err("destination slot out of range");
        }
        if !cnode.is_empty(slot) {
            return Err("destination slot already occupied");
        }
        Ok(())
    }

    fn cptr_extract(cptr: u64, bit_offset: u8, bit_count: u8) -> Option<u64> {
        if bit_count == 0 {
            return Some(0);
        }
        if bit_count > 64 {
            return None;
        }
        let end = bit_offset.checked_add(bit_count)?;
        if end > 64 {
            return None;
        }

        if bit_count == 64 {
            return (bit_offset == 0).then_some(cptr);
        }

        let mask = (1u64 << bit_count) - 1;
        Some((cptr >> bit_offset) & mask)
    }

    fn cptr_has_remaining_bits(cptr: u64, bit_offset: u8) -> bool {
        if bit_offset >= 64 {
            return false;
        }
        (cptr >> bit_offset) != 0
    }

    // Lane 7 sec13 (wave 15): this walk is quiet — no serial output on
    // any failure path, so it stays safe under the prospective EDIT
    // hold in `try_fastpath_lookup` (sec12 audit, condition 2). The
    // six debug prints formerly here were removed outright, matching
    // the sec11 validator-print removal: no gated-print mechanism
    // exists in this tree (the only `cfg!(debug_assertions)` prints
    // are commented out in the scheduler), and even a debug-gated
    // print could run under EDIT in a debug build. Return values and
    // callers are unchanged; only logging was removed.
    pub(crate) fn lookup_slot_cap(&self, root_cnode_id: u64, cptr: u64) -> Option<Capability> {
        let mut cnode_id = root_cnode_id;
        let mut bit_offset = 0u8;

        for _ in 0..MAX_CSPACE_WALK_DEPTH {
            let cnode = match self.cnode(cnode_id) {
                Some(c) => c,
                None => {
                    return None;
                }
            };

            let guard = match Self::cptr_extract(cptr, bit_offset, cnode.guard_bits()) {
                Some(g) => g,
                None => {
                    return None;
                }
            };
            if guard != cnode.guard() {
                return None;
            }
            bit_offset = bit_offset.checked_add(cnode.guard_bits())?;

            let slot_val = match Self::cptr_extract(cptr, bit_offset, cnode.radix_bits()) {
                Some(v) => v,
                None => {
                    return None;
                }
            };
            let slot = match usize::try_from(slot_val) {
                Ok(s) => s,
                Err(_) => {
                    return None;
                }
            };
            bit_offset = bit_offset.checked_add(cnode.radix_bits())?;

            let cap = match cnode.get(slot) {
                Some(c) => c.clone(),
                None => {
                    return None;
                }
            };
            if cap.cap_type != CapType::CNode || !Self::cptr_has_remaining_bits(cptr, bit_offset) {
                return Some(cap);
            }

            cnode_id = cap.object_ref;
        }
        None
    }

    /// Resolve sender CPtrs for IPC without mutating CSpace or CDT state.
    pub(crate) fn resolve_ipc_send_caps(
        &self,
        root_cnode_id: u64,
        cptrs: &[u64],
    ) -> Result<[Option<Capability>; 3], &'static str> {
        if cptrs.len() > 3 {
            return Err("too many extra caps (max 3)");
        }
        let mut caps = [None, None, None];
        for (index, cptr) in cptrs.iter().copied().enumerate() {
            let cap = self
                .lookup_slot_cap(root_cnode_id, cptr)
                .ok_or("invalid cap CPtr in IPC send")?;
            if cap.cap_type == CapType::Null {
                return Err("null capability in IPC cap transfer");
            }
            if !cap.has_right(CapRights::GRANT) {
                return Err("capability missing GRANT right for IPC transfer");
            }
            caps[index] = Some(cap);
        }
        Ok(caps)
    }

    fn validate_retype_request(
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<(), &'static str> {
        match object_type {
            CapType::Endpoint => {
                if count != 1 {
                    return Err("endpoint retype supports count=1 only");
                }
                if object_size_bits != ENDPOINT_OBJECT_SIZE_BITS {
                    return Err("endpoint retype expects size_bits=6");
                }
                Ok(())
            }
            CapType::Notification => {
                if count != 1 {
                    return Err("notification retype supports count=1 only");
                }
                if object_size_bits != NOTIFICATION_OBJECT_SIZE_BITS {
                    return Err("notification retype expects size_bits=6");
                }
                Ok(())
            }
            CapType::CNode => {
                if count != 1 {
                    return Err("CNode retype supports count=1 only");
                }
                if !(MIN_CNODE_RADIX_BITS..=MAX_CNODE_RADIX_BITS).contains(&object_size_bits) {
                    return Err("CNode retype expects size_bits in [4..12]");
                }
                Ok(())
            }
            CapType::Tcb => {
                if count != 1 {
                    return Err("TCB retype supports count=1 only");
                }
                if object_size_bits != TCB_OBJECT_SIZE_BITS {
                    return Err("TCB retype expects size_bits=11");
                }
                Ok(())
            }
            CapType::Frame => {
                if count != 1 {
                    return Err("Frame retype supports count=1 only");
                }
                if object_size_bits != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("Frame retype expects size_bits=12");
                }
                Ok(())
            }
            CapType::IoMem => {
                if count != 1 {
                    return Err("IoMem retype supports count=1 only");
                }
                if object_size_bits != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("IoMem retype expects size_bits=12");
                }
                Ok(())
            }
            _ => Err("object type not supported by SYS_RETYPE"),
        }
    }

    fn create_root_cspace(
        &mut self,
        profile: RootCspaceProfile,
    ) -> Result<Capability, &'static str> {
        // Wave47 lane3 refusal cleanup: root construction allocates
        // a registry CNode (slot-pool block), up to seven 4 MiB PMM
        // blocks, untyped registry entries, and one CDT root per
        // inserted cap, in sequence. Any refusal mid-sequence
        // (pool/registry/CDT exhaustion, PMM OOM) previously
        // orphaned everything allocated so far with no capability
        // published; repeated spawn refusals would drain PMM and
        // the registries admission depends on. Track every
        // allocation and roll the whole construction back on
        // refusal. MMIO/framebuffer untypeds (slots 20/21) name
        // reserved phys, not PMM blocks: their registry entries
        // roll back, their phys never returns to the PMM.
        let mut root_id: Option<u64> = None;
        let mut pmm_blocks = [(PhysAddr::ZERO, 0usize); 8];
        let mut pmm_count = 0usize;
        let mut untyped_ids = [0u64; 16];
        let mut untyped_count = 0usize;

        let constructed = (|| -> Result<Capability, &'static str> {
            let root_cnode = CNode::new(ROOT_CNODE_RADIX_BITS, 0, 0)
                .ok_or("failed to create root CNode (slots pool full)")?;
            let root_cnode_id = self.alloc_cnode(root_cnode)?;
            root_id = Some(root_cnode_id);
            let root_cap = Capability::new(CapType::CNode, CapRights::ALL, root_cnode_id);

            self.insert_cap_slot(root_cnode_id, ROOT_SELF_SLOT, root_cap.clone())?;

            let ut_base = crate::mm::pmm::PMM
                .lock()
                .allocate(BOOTSTRAP_UNTYPED_ORDER)
                .ok_or("failed to allocate bootstrap untyped memory")?;
            pmm_blocks[pmm_count] = (ut_base, BOOTSTRAP_UNTYPED_ORDER);
            pmm_count += 1;
            let ut_size_bits = (12 + BOOTSTRAP_UNTYPED_ORDER) as u8;
            let ut_id = self.alloc_untyped(UntypedMemory::new(ut_base, ut_size_bits))?;
            untyped_ids[untyped_count] = ut_id;
            untyped_count += 1;
            let ut_cap = Capability::new(CapType::Untyped, CapRights::ALL, ut_id);
            self.insert_cap_slot(root_cnode_id, ROOT_UNTYPED_SLOT, ut_cap)?;

            // ADR-0005: Minimal roots stop here — authority beyond the self
            // CNode and one bootstrap Untyped must arrive by explicit grant.
            if profile == RootCspaceProfile::Minimal {
                return Ok(root_cap);
            }

            // Dedicated RAM Untyped for transient frame-heavy validation paths.
            // This keeps the generic bootstrap Untyped available for endpoints,
            // CNodes, TCBs, and loader-owned objects without requiring a PMM block
            // larger than the current 4 MiB buddy maximum.
            let frame_ut_base = crate::mm::pmm::PMM
                .lock()
                .allocate(FRAME_UNTYPED_ORDER)
                .ok_or("failed to allocate frame untyped memory")?;
            pmm_blocks[pmm_count] = (frame_ut_base, FRAME_UNTYPED_ORDER);
            pmm_count += 1;
            let frame_ut_size_bits = (12 + FRAME_UNTYPED_ORDER) as u8;
            let frame_ut_id =
                self.alloc_untyped(UntypedMemory::new(frame_ut_base, frame_ut_size_bits))?;
            untyped_ids[untyped_count] = frame_ut_id;
            untyped_count += 1;
            let frame_ut_cap = Capability::new(CapType::Untyped, CapRights::ALL, frame_ut_id);
            self.insert_cap_slot(root_cnode_id, ROOT_FRAME_UNTYPED_SLOT, frame_ut_cap)?;

            // ADR-0005 memory-grant pool: five buddy-safe 4 MiB untypeds the
            // loader uses to pre-provision child heaps and worker stacks, so
            // children never need the uncapped anon-mapping concession.
            for &slot in veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.iter() {
                let base = crate::mm::pmm::PMM
                    .lock()
                    .allocate(FRAME_UNTYPED_ORDER)
                    .ok_or("failed to allocate agent-memory untyped")?;
                pmm_blocks[pmm_count] = (base, FRAME_UNTYPED_ORDER);
                pmm_count += 1;
                let id = self.alloc_untyped(UntypedMemory::new(base, frame_ut_size_bits))?;
                untyped_ids[untyped_count] = id;
                untyped_count += 1;
                let cap = Capability::new(CapType::Untyped, CapRights::ALL, id);
                self.insert_cap_slot(root_cnode_id, slot as usize, cap)?;
            }

            // Insert global IoPort capability (allows ports 0..65535)
            let ioport_cap = Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF0000u64);
            self.insert_cap_slot(root_cnode_id, ROOT_IOPORT_SLOT, ioport_cap)?;

            // Insert global Interrupt capability (allows IRQs 0..255)
            let interrupt_cap = Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000u64);
            self.insert_cap_slot(root_cnode_id, ROOT_INTERRUPT_SLOT, interrupt_cap)?;

            // Insert global Policy manager capability
            let policy_cap = Capability::new(CapType::Policy, CapRights::ALL, 0);
            self.insert_cap_slot(root_cnode_id, ROOT_POLICY_SLOT, policy_cap)?;

            // Expose a Reserved/MMIO physical region as Untyped at slot 20.
            // Selection is restricted to Mmio|Reserved (Lane 7 review):
            // any wider set can hand IoMem over ACPI tables or the kernel
            // image on another firmware map. Authority delta named: this
            // restriction (with the earlier BootloaderReclaimable skip)
            // changed slot 20's identity in the observed TCG boot from
            // phys 0x0 to phys 0x800000, and the Mmio|Reserved restriction
            // then to phys 0x1800000 kind=Reserved — the init-root holder
            // lost IoMem reach to the old pages and gained it to the
            // selected Reserved/MMIO page. The kind is logged so the
            // selected page is identifiable from serial alone. Device
            // provenance + lane3 rollback tracking both apply.
            let mut found_reserved = false;
            let boot_info = unsafe { crate::BOOT_INFO };
            if let Some(info) = boot_info {
                let regions = info.memory_map.regions();
                for region in regions {
                    if slot20_region_eligible(region.kind) {
                        let base = region.start;
                        let size_bits = 12; // 4 KiB
                        if let Ok(ut_id) = self.alloc_untyped(UntypedMemory::new_device(
                            crate::mm::address::PhysAddr::new(base),
                            size_bits,
                        )) {
                            let ut_cap = Capability::new(CapType::Untyped, CapRights::ALL, ut_id);
                            if self.insert_cap_slot(root_cnode_id, 20, ut_cap).is_ok() {
                                untyped_ids[untyped_count] = ut_id;
                                untyped_count += 1;
                                crate::serial_println!(
                                    "[CAP] Created MMIO/Reserved Untyped at slot 20 for phys {0:#x} kind={1:?}",
                                    base, region.kind
                                );
                                found_reserved = true;
                                break;
                            }
                            // Insert refused: free the registry entry
                            // instead of leaking it on the success path.
                            self.untypeds[(ut_id - 1) as usize] = None;
                        }
                    }
                }
            }
            if !found_reserved {
                let base = 0xFEC00000u64;
                let size_bits = 12;
                let ut_id = self.alloc_untyped(UntypedMemory::new_device(
                    crate::mm::address::PhysAddr::new(base),
                    size_bits,
                ))?;
                untyped_ids[untyped_count] = ut_id;
                untyped_count += 1;
                let ut_cap = Capability::new(CapType::Untyped, CapRights::ALL, ut_id);
                self.insert_cap_slot(root_cnode_id, 20, ut_cap)?;
                crate::serial_println!(
                    "[CAP] Created fallback MMIO/Reserved Untyped at slot 20 for phys {0:#x}",
                    base
                );
            }

            // Expose the UEFI Framebuffer as Untyped at slot 21
            if let Some(info) = boot_info {
                if let Some(fb_info) = info.framebuffer {
                    let base = fb_info.address;
                    let size = fb_info.size;
                    let size_bits = (size.next_power_of_two().trailing_zeros()) as u8;
                    if let Ok(ut_id) = self.alloc_untyped(UntypedMemory::new_device(
                        crate::mm::address::PhysAddr::new(base),
                        size_bits,
                    )) {
                        let ut_cap = Capability::new(CapType::Untyped, CapRights::ALL, ut_id);
                        if self.insert_cap_slot(root_cnode_id, 21, ut_cap).is_ok() {
                            untyped_ids[untyped_count] = ut_id;
                            untyped_count += 1;
                            crate::serial_println!(
                                "[CAP] Created Framebuffer Untyped at slot 21 for phys {0:#x} (size_bits={1})",
                                base,
                                size_bits
                            );
                        } else {
                            self.untypeds[(ut_id - 1) as usize] = None;
                        }
                    }
                }
            }

            Ok(root_cap)
        })();

        if constructed.is_err() {
            // Roll back in reverse ownership order: clear the root
            // slots (revoking each inserted cap's CDT root), free
            // the untyped registry entries, return the PMM blocks,
            // then free the root CNode (dropping it returns its
            // slot block to the pool).
            if let Some(root_cnode_id) = root_id {
                let mut cdt = CDT.lock();
                if let Some(cnode) = self.cnode_mut(root_cnode_id) {
                    for slot in 0..cnode.num_slots() {
                        if let Some(cap) = cnode.remove(slot) {
                            if cap.cdt_node != CDT_NODE_NONE {
                                cdt.revoke(cap.cdt_node);
                            }
                        }
                    }
                }
                drop(cdt);
            }
            for &id in untyped_ids[..untyped_count].iter() {
                if id != 0 {
                    self.untypeds[(id - 1) as usize] = None;
                }
            }
            for &(base, order) in pmm_blocks[..pmm_count].iter() {
                crate::mm::pmm::PMM.lock().free(base, order);
            }
            if let Some(root_cnode_id) = root_id {
                self.cnodes[(root_cnode_id - 1) as usize] = None;
            }
        }
        constructed
    }

    fn retype_into_slot(
        &mut self,
        root_cnode_id: u64,
        source_untyped_id: u64,
        dest_cptr: u64,
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<Capability, &'static str> {
        let dest_slot = usize::try_from(dest_cptr).map_err(|_| "invalid destination cptr")?;
        {
            let Some(cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid CNode object");
            };
            if dest_slot >= cnode.num_slots() {
                return Err("destination slot out of range");
            }
            if cnode.get(dest_slot).is_some() {
                return Err("destination slot already occupied");
            }
        }

        Self::validate_retype_request(object_type, object_size_bits, count)?;

        let (target_phys, watermark_before, source_is_device) = {
            let Some(untyped) = self.untyped(source_untyped_id) else {
                return Err("invalid Untyped object");
            };
            let object_size = 1u64 << object_size_bits;
            let aligned_watermark = (untyped.watermark + object_size - 1) & !(object_size - 1);
            (
                untyped.base.as_u64() + aligned_watermark,
                untyped.watermark,
                untyped.is_device(),
            )
        };
        // Provenance gate (primary): device untypeds yield only IoMem;
        // PMM-backed RAM untypeds never yield IoMem. This is what lets a
        // bootstrap untyped allocated from reclaimed bootloader frames
        // (BootInfo BootloaderReclaimable, PMM-owned after reclaim) carve
        // normal kernel objects, while reserved/MMIO ranges stay refused.
        let total_size = (1u64 << object_size_bits)
            .checked_mul(count as u64)
            .ok_or("retype size overflow")?;

        let in_usable = is_address_in_usable_ram(target_phys, total_size);
        if let Some(err) =
            retype_classification_refusal(source_is_device, object_type, in_usable)
        {
            return Err(err);
        }

        let retyped = {
            let Some(untyped) = self.untyped_mut(source_untyped_id) else {
                crate::serial_println!("[CAP] retype_into_slot: invalid Untyped object");
                return Err("invalid Untyped object");
            };
            match untyped.retype(object_type, object_size_bits, count) {
                Ok(result) => result,
                Err(err) => {
                    crate::serial_println!(
                        "[CAP] retype_into_slot: untyped failure source={} dest_slot={} requested_type={:?} size_bits={} count={} base={:#x} watermark={} size={} free={} error={}",
                        source_untyped_id,
                        dest_slot,
                        object_type,
                        object_size_bits,
                        count,
                        untyped.base.as_u64(),
                        untyped.watermark,
                        untyped.size(),
                        untyped.free_space(),
                        err,
                    );
                    return Err("untyped retype failed");
                }
            }
        };

        // Wave47 lane3 refusal cleanup: the untyped watermark has
        // already advanced, so every fallible step below (registry
        // or slot-pool exhaustion, CDT-root allocation inside the
        // insert) must roll it back. Otherwise a refused retype
        // permanently leaks untyped bytes with no capability to
        // show for them, and repeated refusals drain the bootstrap
        // untyped that spawn admission depends on. An allocated
        // registry object whose insert refuses is freed as well,
        // so no dead entry aliases the reclaimed physical range.
        let constructed = (|| -> Result<Capability, &'static str> {
            let new_cap = match object_type {
                CapType::Endpoint => {
                    let endpoint_id = self.alloc_endpoint(IpcEndpoint::new())?;
                    Capability::new(CapType::Endpoint, CapRights::ALL, endpoint_id)
                }
                CapType::Notification => {
                    let id = self.alloc_notification(Notification::new())?;
                    Capability::new(CapType::Notification, CapRights::ALL, id)
                }
                CapType::CNode => {
                    let cnode = CNode::new(object_size_bits, 0, 0)
                        .ok_or("failed to create CNode (slots pool full)")?;
                    let cnode_id = self.alloc_cnode(cnode)?;
                    Capability::new(CapType::CNode, CapRights::ALL, cnode_id)
                }
                CapType::Tcb => {
                    let tcb_id = self.alloc_tcb(TcbObject {
                        _phys_base: retyped.phys_base,
                        _size_bits: object_size_bits,
                        priority: 128,
                        bound_thread: None,
                    })?;
                    Capability::new(CapType::Tcb, CapRights::ALL, tcb_id)
                }
                CapType::Frame => {
                    let frame_id = self.alloc_frame(FrameObject {
                        phys_base: retyped.phys_base,
                        size_bits: object_size_bits,
                        owner_cspace_root: root_cnode_id,
                        mappings: [None; MAX_MAPPINGS],
                    })?;
                    Capability::new(CapType::Frame, CapRights::ALL, frame_id)
                }
                CapType::IoMem => {
                    let frame_id = self.alloc_frame(FrameObject {
                        phys_base: retyped.phys_base,
                        size_bits: object_size_bits,
                        owner_cspace_root: root_cnode_id,
                        mappings: [None; MAX_MAPPINGS],
                    })?;
                    Capability::new(CapType::IoMem, CapRights::ALL, frame_id)
                }
                _ => unreachable!("validated by validate_retype_request"),
            };
            if let Err(err) = self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone()) {
                self.free_retyped_object(new_cap.cap_type, new_cap.object_ref);
                return Err(err);
            }
            Ok(new_cap)
        })();
        if constructed.is_err() {
            if let Some(untyped) = self.untyped_mut(source_untyped_id) {
                untyped.watermark = watermark_before;
            }
        }
        constructed
    }

    fn resolve_dest_cnode(
        &self,
        root_cnode_id: u64,
        dest_cnode_cptr: u64,
    ) -> Result<Capability, &'static str> {
        let dest_cnode_cap = self
            .lookup_slot_cap(root_cnode_id, dest_cnode_cptr)
            .ok_or("invalid destination CNode capability pointer")?;
        if dest_cnode_cap.cap_type != CapType::CNode {
            return Err("destination capability is not a CNode");
        }
        if !destination_cnode_allows_insert(&dest_cnode_cap) {
            return Err("destination CNode capability missing WRITE right");
        }
        Ok(dest_cnode_cap)
    }

    fn resolve_source_grantable(
        &self,
        root_cnode_id: u64,
        source_cptr: u64,
    ) -> Result<Capability, &'static str> {
        let source_cap = self
            .lookup_slot_cap(root_cnode_id, source_cptr)
            .ok_or("invalid source capability pointer")?;
        if source_cap.cap_type == CapType::Null {
            return Err("source capability is null");
        }
        if !source_cap.has_right(CapRights::GRANT) {
            return Err("source capability missing GRANT right");
        }
        if source_cap.cdt_node == CDT_NODE_NONE {
            return Err("source capability missing CDT node");
        }
        Ok(source_cap)
    }

    fn copy_cap_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        let source_cap = self.resolve_source_grantable(root_cnode_id, source_cptr)?;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;

        let mut child = source_cap
            .mint(source_cap.rights, source_cap.badge)
            .ok_or("failed to mint derived capability")?;
        child.cdt_node = Self::derive_cdt_node(source_cap.cdt_node)?;

        // Wave47 lane3: a refused insert must not leak the derived
        // CDT node (prechecks make this unreachable under the
        // CAP_SPACE lock today; keep it structural, not assumed).
        let derived_node = child.cdt_node;
        if let Err(err) = self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child) {
            CDT.lock().revoke(derived_node);
            return Err(err);
        }
        Ok(())
    }

    fn mint_cap_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        new_rights: CapRights,
        badge: u64,
    ) -> Result<(), &'static str> {
        let source_cap = self.resolve_source_grantable(root_cnode_id, source_cptr)?;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;

        let mut child = source_cap
            .mint(new_rights, badge)
            .ok_or("failed to mint derived capability")?;
        child.cdt_node = Self::derive_cdt_node(source_cap.cdt_node)?;

        // Wave47 lane3: same derived-node rollback as copy.
        let derived_node = child.cdt_node;
        if let Err(err) = self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child) {
            CDT.lock().revoke(derived_node);
            return Err(err);
        }
        Ok(())
    }

    /// Broker-mediated VirtIO capability delivery (Phase 4 G3): constructs the
    /// capability through the broker handoff table (mint-once, authorization
    /// enforced there) and inserts it at `(dest_cnode, slot)`.
    #[cfg(feature = "virtio")]
    pub fn bind_virtio_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        device_handle: u64,
        rights: CapRights,
    ) -> Result<(), &'static str> {
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;
        let cnode = self
            .cnode_mut(dest_cnode_cap.object_ref)
            .ok_or("destination CNode object does not exist")?;
        crate::virtio::handoff::mint_device_capability(cnode, dest_slot, device_handle, rights)
            .map_err(|_| "broker handoff rejected capability bind")
    }

    fn move_cap_between_slots(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        let source_slot = usize::try_from(source_cptr).map_err(|_| "invalid source cptr")?;
        {
            let Some(root_cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid root CNode object");
            };
            if source_slot >= root_cnode.num_slots() {
                return Err("source slot out of range");
            }
            let Some(cap) = root_cnode.get(source_slot) else {
                return Err("source slot is empty");
            };
            if cap.cap_type == CapType::Null {
                return Err("source capability is null");
            }
        }

        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        let dest_cnode_id = dest_cnode_cap.object_ref;

        {
            let Some(dest_cnode) = self.cnode(dest_cnode_id) else {
                return Err("invalid destination CNode object");
            };
            if dest_slot >= dest_cnode.num_slots() {
                return Err("destination slot out of range");
            }
            if dest_cnode.get(dest_slot).is_some() {
                return Err("destination slot already occupied");
            }
        }

        let cap = self
            .cnode_mut(root_cnode_id)
            .and_then(|cn| cn.remove(source_slot))
            .ok_or("failed to remove source capability")?;

        // Wave47 lane3: never drop the removed cap on a refusal
        // after removal — restore it to the source slot.
        let Some(dest_cnode) = self.cnode_mut(dest_cnode_id) else {
            if let Some(root_cnode) = self.cnode_mut(root_cnode_id) {
                root_cnode.insert(source_slot, cap);
            }
            return Err("invalid destination CNode object");
        };
        dest_cnode.insert(dest_slot, cap);
        Ok(())
    }

    /// Compute the first four (start, end) I/O port ranges encoded in all
    /// IoPort capabilities present in the given CNode. Used to rebuild a
    /// thread's `allowed_io_ranges` after an IoPort cap is revoked.
    pub(crate) fn ioport_ranges_for_root(&self, root_cnode_id: u64) -> [(u16, u16); 4] {
        let mut ranges = [(0, 0); 4];
        if let Some(cnode) = self.cnode(root_cnode_id) {
            for slot_idx in 0..cnode.num_slots() {
                if let Some(cap) = cnode.get(slot_idx) {
                    if cap.cap_type == CapType::IoPort {
                        let start = (cap.object_ref & 0xFFFF) as u16;
                        let end = ((cap.object_ref >> 16) & 0xFFFF) as u16;
                        for i in 0..4 {
                            if ranges[i] == (0, 0) {
                                ranges[i] = (start, end);
                                break;
                            }
                        }
                    }
                }
            }
        }
        ranges
    }

    fn revoke_cap_in_slot(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
    ) -> Result<bool, &'static str> {
        let target_slot = usize::try_from(target_cptr).map_err(|_| "invalid target cptr")?;
        let cdt_node = {
            let Some(root_cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid root CNode object");
            };
            if target_slot >= root_cnode.num_slots() {
                return Err("target slot out of range");
            }
            let Some(cap) = root_cnode.get(target_slot) else {
                return Err("target slot is empty");
            };
            if cap.cdt_node == CDT_NODE_NONE {
                return Err("target capability has no CDT node");
            }
            cap.cdt_node
        };

        // One guard across revoke AND the sweep: revoke frees node ids onto
        // the CDT free list immediately, so a lock gap here would let a
        // concurrent derive() reallocate a just-freed id and make a stale
        // capability's is_valid() true again — it would survive the sweep
        // and alias the new derivation's node. All CDT mutations hold
        // CAP_SPACE (which our caller holds), but this single guard makes
        // the revoke+sweep atomic structurally instead of by convention.
        let mut cdt = CDT.lock();
        cdt.revoke(cdt_node);

        let mut removed_ioport = false;
        for cnode_opt in self.cnodes.iter_mut() {
            let Some(cnode) = cnode_opt.as_mut() else {
                continue;
            };
            for slot_idx in 0..cnode.num_slots() {
                if let Some(slot_cap) = cnode.get(slot_idx) {
                    if slot_cap.cdt_node != CDT_NODE_NONE && !cdt.is_valid(slot_cap.cdt_node) {
                        if slot_cap.cap_type == CapType::IoPort {
                            removed_ioport = true;
                        }
                        cnode.remove(slot_idx);
                    }
                }
            }
        }
        drop(cdt);

        Ok(removed_ioport)
    }

    /// Atomically derive and deposit up to three IPC capabilities.
    ///
    /// All structural, authority, destination, and CDT-capacity checks happen
    /// before any receiver slot becomes visible. SharedFrame is excluded here:
    /// its map/unmap side effects require a separate transaction protocol.
    pub(crate) fn deposit_ipc_caps_transactional(
        &mut self,
        receiver_root_id: u64,
        caps: &[Option<Capability>; 3],
        count: usize,
    ) -> Result<([u64; 3], usize), &'static str> {
        if count > caps.len() {
            return Err("too many IPC capabilities");
        }
        if count == 0 {
            return Ok(([0; 3], 0));
        }

        #[cfg(feature = "r01b-runtime-ipc")]
        if super::ipc_test::take(super::ipc_test::BEFORE_VALIDATE) {
            return Err("R0.1B.3 injected failure before IPC validation");
        }

        let receiver = self
            .cnode(receiver_root_id)
            .ok_or("invalid receiver root CNode")?;
        let mut slots = [0u64; 3];
        let mut next_slot = 16usize;
        for index in 0..count {
            let cap = caps[index]
                .as_ref()
                .ok_or("missing IPC capability during transfer")?;
            if cap.cap_type == CapType::Null {
                return Err("null IPC capability during transfer");
            }
            if !cap.has_right(CapRights::GRANT) {
                return Err("IPC capability missing GRANT right");
            }
            if cap.cap_type == CapType::SharedFrame {
                return Err("SharedFrame IPC transfer requires a separate transaction");
            }
            if cap.cap_type == CapType::Frame {
                let owner_root = self
                    .frame_owner_cspace_root(cap.object_ref)
                    .ok_or("invalid frame object in IPC transfer")?;
                if owner_root != receiver_root_id && !cap.has_right(CapRights::REVOKE) {
                    return Err("Frame IPC transfer across CSpaces requires REVOKE");
                }
            }

            while next_slot < receiver.num_slots() && !receiver.is_empty(next_slot) {
                next_slot += 1;
            }
            if next_slot >= receiver.num_slots() {
                return Err("receiver CSpace has no free IPC capability slot");
            }
            slots[index] = next_slot as u64;
            next_slot += 1;

            #[cfg(feature = "r01b-runtime-ipc")]
            {
                let point = match index {
                    0 => super::ipc_test::AFTER_VALIDATE_FIRST,
                    1 => super::ipc_test::AFTER_VALIDATE_SECOND,
                    _ => super::ipc_test::AFTER_VALIDATE_THIRD,
                };
                if super::ipc_test::take(point) {
                    return Err("R0.1B.3 injected failure after IPC validation");
                }
            }
        }

        let mut derived_nodes = [CDT_NODE_NONE; 3];
        {
            let mut cdt = CDT.lock();
            #[cfg(feature = "r01b-runtime-ipc")]
            if super::ipc_test::take(super::ipc_test::BEFORE_CDT_PREPARE) {
                return Err("R0.1B.3 injected failure before CDT preparation");
            }
            if cdt.available() < count || cdt.available() > MAX_CDT_NODES {
                return Err("CDT has insufficient capacity for IPC transfer");
            }
            for index in 0..count {
                let cap = caps[index].as_ref().expect("validated IPC cap");
                if cap.cdt_node != CDT_NODE_NONE && !cdt.is_valid(cap.cdt_node) {
                    return Err("IPC source capability has invalid CDT node");
                }
            }
            for index in 0..count {
                let cap = caps[index].as_ref().expect("validated IPC cap");
                let derived = if cap.cdt_node == CDT_NODE_NONE {
                    cdt.create_root()
                } else {
                    cdt.derive(cap.cdt_node)
                };
                // Wave47 lane3: capacity/validity prechecks make a
                // mid-loop refusal unreachable today, but a `?`
                // here would leak every node derived so far.
                let Some(node) = derived else {
                    for node in derived_nodes.iter().take(index).copied() {
                        if node != CDT_NODE_NONE {
                            cdt.revoke(node);
                        }
                    }
                    return Err("failed to derive IPC capability CDT node");
                };
                derived_nodes[index] = node;

                #[cfg(feature = "r01b-runtime-ipc")]
                if index == 0 && super::ipc_test::take(super::ipc_test::DURING_CDT_PREPARE) {
                    for node in derived_nodes.iter().take(index + 1).copied() {
                        if node != CDT_NODE_NONE {
                            cdt.revoke(node);
                        }
                    }
                    return Err("R0.1B.3 injected failure during CDT preparation");
                }
            }

            #[cfg(feature = "r01b-runtime-ipc")]
            if super::ipc_test::take(super::ipc_test::BEFORE_COMMIT) {
                for node in derived_nodes.iter().take(count).copied() {
                    if node != CDT_NODE_NONE {
                        cdt.revoke(node);
                    }
                }
                return Err("R0.1B.3 injected failure before IPC commit");
            }
        }

        let receiver = self
            .cnode_mut(receiver_root_id)
            .ok_or("receiver root CNode disappeared during IPC transfer")?;
        for index in 0..count {
            let mut derived = caps[index].as_ref().expect("validated IPC cap").clone();
            derived.cdt_node = derived_nodes[index];
            let replaced = receiver.insert(slots[index] as usize, derived);
            debug_assert!(replaced.is_none());
        }
        Ok((slots, count))
    }

    #[cfg(test)]
    pub(crate) fn test_create_cnode(&mut self, radix_bits: u8) -> Result<u64, &'static str> {
        self.alloc_cnode(CNode::new(radix_bits, 0, 0).ok_or("test CNode allocation failed")?)
    }

    #[cfg(test)]
    pub(crate) fn test_insert_cap(
        &mut self,
        cnode_id: u64,
        slot: usize,
        cap: Capability,
    ) -> Result<(), &'static str> {
        self.insert_cap_slot(cnode_id, slot, cap)
    }

    #[cfg(test)]
    pub(crate) fn test_slot_cap(&self, cnode_id: u64, slot: usize) -> Option<Capability> {
        self.cnode(cnode_id)?.get(slot)
    }

    #[cfg(test)]
    pub(crate) fn test_remove_cap(&mut self, cnode_id: u64, slot: usize) -> Option<Capability> {
        self.cnode_mut(cnode_id)?.remove(slot)
    }

    #[cfg(test)]
    pub(crate) fn test_copy_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        self.copy_cap_to_cnode_slot(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
    }

    #[cfg(test)]
    pub(crate) fn test_mint_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        rights: CapRights,
        badge: u64,
    ) -> Result<(), &'static str> {
        self.mint_cap_to_cnode_slot(
            root_cnode_id,
            source_cptr,
            dest_cnode_cptr,
            dest_slot,
            rights,
            badge,
        )
    }

    #[cfg(test)]
    pub(crate) fn test_move_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        self.move_cap_between_slots(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
    }

    #[cfg(test)]
    pub(crate) fn test_revoke_cap(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
    ) -> Result<(), &'static str> {
        self.revoke_cap_in_slot(root_cnode_id, target_cptr).map(|_| ())
    }

    pub(crate) fn tcb(&self, id: u64) -> Option<&TcbObject> {
        Self::get_object(&self.tcbs, id)
    }

    pub fn caller_has_tcb_write_cap_for_vspace(
        &self,
        caller_root_id: u64,
        target_vspace: PhysAddr,
    ) -> bool {
        let Some(root_cnode) = self.cnode(caller_root_id) else {
            return false;
        };
        for slot_idx in 0..root_cnode.num_slots() {
            if let Some(cap) = root_cnode.get(slot_idx) {
                if cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE) {
                    if let Some(tcb_obj) = self.tcb(cap.object_ref) {
                        if let Some(identity) = tcb_obj.bound_thread() {
                            let has_matching_vspace =
                                crate::sched::scheduler::with_tcb_mut(identity.index, |tcb| {
                                    tcb.generation == identity.generation
                                        && tcb.vspace_root == target_vspace
                                })
                                .unwrap_or(false);
                            if has_matching_vspace {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn remove_thread_from_ipc_queues(&mut self, thread_idx: usize) {
        for endpoint in self.endpoints.iter_mut().flatten() {
            endpoint.remove_thread(thread_idx);
        }
        for notification in self.notifications.iter_mut().flatten() {
            notification.remove_thread(thread_idx);
        }
    }
}

pub fn create_root_cspace(profile: RootCspaceProfile) -> Result<Capability, &'static str> {
    CAP_SPACE.lock().create_root_cspace(profile)
}

/// System-manager bootstrap root (ADR-0005): the kernel loader's
/// directly-loaded system process only.
pub fn create_process_root_cspace() -> Result<Capability, &'static str> {
    CAP_SPACE.lock().create_root_cspace(RootCspaceProfile::SystemManager)
}

/// Minimal bootstrap root (ADR-0005): self CNode + one bootstrap Untyped.
pub fn create_minimal_root_cspace() -> Result<Capability, &'static str> {
    CAP_SPACE.lock().create_root_cspace(RootCspaceProfile::Minimal)
}

pub fn lookup_cap(root_cnode_id: u64, cptr: u64) -> Option<Capability> {
    CAP_SPACE.lock().lookup_slot_cap(root_cnode_id, cptr)
}

pub fn cnode_radix_bits(cnode_id: u64) -> Option<u8> {
    CAP_SPACE.lock().cnode(cnode_id).map(|c| c.radix_bits())
}

pub fn with_endpoint_mut<F, R>(endpoint_id: u64, f: F) -> Option<R>
where
    F: FnOnce(&mut IpcEndpoint) -> R,
{
    let mut space = CAP_SPACE.lock();
    let endpoint = space.endpoint_mut(endpoint_id)?;
    Some(f(endpoint))
}

pub fn with_notification_mut<F, R>(notification_id: u64, f: F) -> Option<R>
where
    F: FnOnce(&mut Notification) -> R,
{
    let mut space = CAP_SPACE.lock();
    let notification = space.notification_mut(notification_id)?;
    Some(f(notification))
}

pub(crate) fn remove_thread_from_ipc_queues(thread_idx: usize) {
    CAP_SPACE.lock().remove_thread_from_ipc_queues(thread_idx);
}

pub fn retype_into_slot(
    root_cnode_id: u64,
    source_untyped_id: u64,
    dest_cptr: u64,
    object_type: CapType,
    object_size_bits: u8,
    count: usize,
) -> Result<Capability, &'static str> {
    CAP_SPACE.lock().retype_into_slot(
        root_cnode_id,
        source_untyped_id,
        dest_cptr,
        object_type,
        object_size_bits,
        count,
    )
}

pub fn copy_cap_to_cnode_slot(
    root_cnode_id: u64,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<(), &'static str> {
    CAP_SPACE
        .lock()
        .copy_cap_to_cnode_slot(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
}

pub fn mint_cap_to_cnode_slot(
    root_cnode_id: u64,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
    new_rights: CapRights,
    badge: u64,
) -> Result<(), &'static str> {
    CAP_SPACE.lock().mint_cap_to_cnode_slot(
        root_cnode_id,
        source_cptr,
        dest_cnode_cptr,
        dest_slot,
        new_rights,
        badge,
    )
}

pub fn move_cap_between_slots(
    root_cnode_id: u64,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<(), &'static str> {
    CAP_SPACE
        .lock()
        .move_cap_between_slots(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
}

pub fn revoke_cap_in_slot(root_cnode_id: u64, target_cptr: u64) -> Result<bool, &'static str> {
    CAP_SPACE
        .lock()
        .revoke_cap_in_slot(root_cnode_id, target_cptr)
}

pub fn with_frame_mut<F, R>(frame_id: u64, f: F) -> Option<R>
where
    F: FnOnce(&mut FrameObject) -> R,
{
    let mut space = CAP_SPACE.lock();
    let frame = space.frame_mut(frame_id)?;
    Some(f(frame))
}

pub(crate) fn with_tcb_object_mut<F, R>(tcb_id: u64, f: F) -> Option<R>
where
    F: FnOnce(&mut TcbObject) -> R,
{
    let mut space = CAP_SPACE.lock();
    let tcb = space.tcb_mut(tcb_id)?;
    Some(f(tcb))
}

/// Drop bindings that name a torn-down TCB occupant. A later slot occupant has
/// a different generation, so it can never inherit the old TCB object's rights.
pub(crate) fn unbind_tcb_objects_for(identity: TcbIdentity) {
    let mut space = CAP_SPACE.lock();
    for slot in space.tcbs.iter_mut().flatten() {
        if slot.bound_thread() == Some(identity) {
            slot.unbind_thread();
        }
    }
}

#[allow(dead_code)]
pub fn bootstrap_untyped_slot() -> u64 {
    ROOT_UNTYPED_SLOT as u64
}

/// Slot-20 eligibility: only genuine device/reserved labels may
/// back the hand-minted device Untyped. ACPI, kernel, framebuffer
/// and reclaimable labels never qualify (Lane 7 review item 1).
pub fn slot20_region_eligible(
    kind: veridian_shared::boot_info::MemoryRegionKind,
) -> bool {
    use veridian_shared::boot_info::MemoryRegionKind as Kind;
    matches!(kind, Kind::Mmio | Kind::Reserved)
}

/// Pure retype partition decision (Lane 7 checklist N7/N9/N12/N13):
/// provenance first (device yields only IoMem, RAM never yields
/// IoMem), then address classification must agree. `None` allows.
pub fn retype_classification_refusal(
    source_is_device: bool,
    object_type: CapType,
    in_ram: bool,
) -> Option<&'static str> {
    if source_is_device && object_type != CapType::IoMem {
        return Some("device Untyped can only be retyped to IoMem");
    }
    if !source_is_device && object_type == CapType::IoMem {
        return Some("RAM Untyped cannot be retyped to IoMem");
    }
    if object_type == CapType::IoMem {
        if in_ram {
            return Some("IoMem can only be retyped from non-RAM memory");
        }
    } else if !in_ram {
        return Some("normal kernel objects can only be retyped from RAM memory");
    }
    None
}

/// Pure map-door partition decision (N14): Frame caps map RAM,
/// IoMem caps map non-RAM, never the reverse.
pub fn frame_map_classification_refusal(
    cap_type: CapType,
    is_ram: bool,
) -> Option<&'static str> {
    if is_ram {
        if cap_type != CapType::Frame {
            return Some("RAM page must be mapped with Frame cap");
        }
    } else if cap_type != CapType::IoMem {
        return Some("MMIO page must be mapped with IoMem cap");
    }
    None
}

/// Cacheability class for a mapped frame page (N14): RAM is
/// cacheable; non-RAM is write-combining only when requested,
/// otherwise no-cache/write-through. Flags never cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameMapCacheability {
    Cacheable,
    WriteCombining,
    NoCacheWriteThrough,
}

pub fn frame_map_cacheability(is_ram: bool, write_combining: bool) -> FrameMapCacheability {
    if is_ram {
        FrameMapCacheability::Cacheable
    } else if write_combining {
        FrameMapCacheability::WriteCombining
    } else {
        FrameMapCacheability::NoCacheWriteThrough
    }
}

/// Pure RAM classification (Lane 7 checklist §2): `[phys, phys+size)`
/// is RAM iff it is non-empty, at/above 1 MiB (PMM never hands out the
/// legacy area), wholly contained in a `Usable` or
/// `BootloaderReclaimable` region, and intersects NO other-labelled
/// region and NO caller-reserved range — deny wins on overlap, so a
/// reclaimed span the PMM clipped out (reserved/other-label overlap)
/// still refuses. `AcpiReclaimable` is never RAM (PMM never imports
/// it). Overflow-safe on every range end.
pub fn ram_range_is_pmm_owned(
    regions: &[(u64, u64, veridian_shared::boot_info::MemoryRegionKind)],
    reserved: &[(u64, u64)],
    phys_addr: u64,
    size: u64,
) -> bool {
    use veridian_shared::boot_info::MemoryRegionKind as Kind;
    if size == 0 || phys_addr < 0x10_0000 {
        return false;
    }
    let Some(end) = phys_addr.checked_add(size) else {
        return false;
    };
    let overlaps = |start: u64, len: u64| -> bool {
        match start.checked_add(len) {
            Some(region_end) => phys_addr < region_end && start < end,
            None => true, // wrapping region: deny
        }
    };
    let mut contained = false;
    for &(start, len, kind) in regions {
        if matches!(kind, Kind::Usable | Kind::BootloaderReclaimable) {
            if let Some(region_end) = start.checked_add(len) {
                if phys_addr >= start && end <= region_end {
                    contained = true;
                }
            }
        } else if overlaps(start, len) {
            return false;
        }
    }
    if !contained {
        return false;
    }
    for &(start, reserved_end) in reserved {
        if reserved_end > start && phys_addr < reserved_end && start < end {
            return false;
        }
    }
    true
}

/// Whether `[phys_addr, phys_addr + size)` lies wholly inside RAM the
/// PMM can own (see `ram_range_is_pmm_owned`). BootInfo absent/empty
/// is false (fail-closed). The kernel image range is an explicit deny
/// on top of BootInfo `reserved_ranges`.
pub fn is_address_in_usable_ram(phys_addr: u64, size: u64) -> bool {
    let boot_info = unsafe { crate::BOOT_INFO };
    if let Some(info) = boot_info {
        let mut regions = [(0u64, 0u64, veridian_shared::boot_info::MemoryRegionKind::Reserved);
            256];
        let mut count = 0usize;
        for region in info.memory_map.regions() {
            if count < regions.len() {
                regions[count] = (region.start, region.size, region.kind);
                count += 1;
            }
        }
        // Host harness BootInfo stub lacks reserved/kernel fields; the
        // production kernel build always has them.
        #[cfg(not(test))]
        let reserved = {
            let reserved_count = core::cmp::min(
                info.reserved_count as usize,
                info.reserved_ranges.len(),
            );
            let mut reserved = [(0u64, 0u64); 25];
            reserved[..reserved_count]
                .copy_from_slice(&info.reserved_ranges[..reserved_count]);
            reserved[reserved_count] = (
                info.kernel_phys_start,
                info.kernel_phys_start.saturating_add(info.kernel_size),
            );
            reserved
        };
        #[cfg(test)]
        let reserved = [(0u64, 0u64); 25];
        #[cfg(not(test))]
        let reserved_len = core::cmp::min(
            info.reserved_count as usize,
            info.reserved_ranges.len(),
        ) + 1;
        #[cfg(test)]
        let reserved_len = 0usize;
        return ram_range_is_pmm_owned(
            &regions[..count],
            &reserved[..reserved_len],
            phys_addr,
            size,
        );
    }
    false
}

#[cfg(test)]
mod ram_classification_tests {
    use super::{
        frame_map_cacheability, frame_map_classification_refusal, ram_range_is_pmm_owned,
        retype_classification_refusal, slot20_region_eligible, FrameMapCacheability,
    };
    use super::CapType;
    use veridian_shared::boot_info::MemoryRegionKind as Kind;

    fn region(start: u64, size: u64, kind: Kind) -> (u64, u64, Kind) {
        (start, size, kind)
    }

    #[test]
    fn wave47_ram_classification_negative_table() {
        let mib = 0x10_0000u64;
        // Positive controls: Usable and reclaimed bootloader RAM.
        assert!(ram_range_is_pmm_owned(&[region(mib, mib, Kind::Usable)], &[], mib, 4096));
        assert!(ram_range_is_pmm_owned(
            &[region(mib, mib, Kind::BootloaderReclaimable)],
            &[],
            mib,
            4096
        ));
        // N1-N6: every non-RAM label refuses.
        for kind in [
            Kind::Reserved,
            Kind::Mmio,
            Kind::AcpiNvs,
            Kind::AcpiReclaimable,
            Kind::KernelAndModules,
            Kind::Framebuffer,
        ] {
            assert!(
                !ram_range_is_pmm_owned(&[region(mib, mib, kind)], &[], mib, 4096),
                "non-RAM kind must not classify as RAM"
            );
        }
        // N8/N11: deny wins — reserved/other-label overlap inside RAM.
        assert!(!ram_range_is_pmm_owned(
            &[region(mib, mib, Kind::BootloaderReclaimable)],
            &[(mib, mib + 4096)],
            mib,
            4096
        ));
        assert!(!ram_range_is_pmm_owned(
            &[
                region(mib, mib, Kind::Usable),
                region(mib, 4096, Kind::Reserved),
            ],
            &[],
            mib,
            4096
        ));
        // N10: straddle either direction refuses.
        assert!(!ram_range_is_pmm_owned(
            &[region(mib, 4096, Kind::Usable)],
            &[],
            mib + 2048,
            4096
        ));
        assert!(!ram_range_is_pmm_owned(
            &[region(mib + 4096, mib, Kind::Usable)],
            &[],
            mib + 2048,
            4096
        ));
        // N15/N16/N20: overflow, zero size, sub-1MiB, empty map refuse.
        assert!(!ram_range_is_pmm_owned(
            &[region(mib, u64::MAX, Kind::Usable)],
            &[],
            u64::MAX - 1024,
            4096
        ));
        assert!(!ram_range_is_pmm_owned(&[region(mib, mib, Kind::Usable)], &[], mib, 0));
        assert!(!ram_range_is_pmm_owned(
            &[region(0, mib, Kind::Usable)],
            &[],
            0,
            4096
        ));
        assert!(!ram_range_is_pmm_owned(&[], &[], mib, 4096));
    }

    #[test]
    fn wave47_retype_partition_negative_rows() {
        // N7: slot 20 eligibility per label — Mmio|Reserved only.
        for kind in [
            Kind::Usable,
            Kind::AcpiReclaimable,
            Kind::AcpiNvs,
            Kind::BootloaderReclaimable,
            Kind::KernelAndModules,
            Kind::Framebuffer,
        ] {
            assert!(!slot20_region_eligible(kind), "kind must not back slot 20");
        }
        assert!(slot20_region_eligible(Kind::Mmio));
        assert!(slot20_region_eligible(Kind::Reserved));
        // N7/N9: a device-provenance untyped refuses every normal
        // object even over a RAM-classified range (e.g. a
        // reclaimable-shaped page before/without PMM ownership:
        // provenance, not the label, decides).
        for ty in [
            CapType::Endpoint,
            CapType::Notification,
            CapType::CNode,
            CapType::Tcb,
            CapType::Frame,
        ] {
            assert!(retype_classification_refusal(true, ty, true).is_some());
            assert!(retype_classification_refusal(true, ty, false).is_some());
            // Positive controls: RAM provenance + RAM range allows;
            // RAM provenance + non-RAM range refuses (N1-N6 shape).
            assert!(retype_classification_refusal(false, ty, true).is_none());
            assert!(retype_classification_refusal(false, ty, false).is_some());
        }
        // N12: IoMem from RAM refuses under both provenances and
        // both address classifications; only device+non-RAM allows.
        assert!(retype_classification_refusal(false, CapType::IoMem, true).is_some());
        assert!(retype_classification_refusal(false, CapType::IoMem, false).is_some());
        assert!(retype_classification_refusal(true, CapType::IoMem, true).is_some());
        assert!(retype_classification_refusal(true, CapType::IoMem, false).is_none());
        // N13 is the Frame row above (device -> Frame refuses, so
        // no Frame cap over device phys can exist to map).
        // N14: map-door confusion both directions + cacheability.
        assert!(frame_map_classification_refusal(CapType::IoMem, true).is_some());
        assert!(frame_map_classification_refusal(CapType::Frame, false).is_some());
        assert!(frame_map_classification_refusal(CapType::Frame, true).is_none());
        assert!(frame_map_classification_refusal(CapType::IoMem, false).is_none());
        assert_eq!(
            frame_map_cacheability(true, true),
            FrameMapCacheability::Cacheable
        );
        assert_eq!(
            frame_map_cacheability(true, false),
            FrameMapCacheability::Cacheable
        );
        assert_eq!(
            frame_map_cacheability(false, true),
            FrameMapCacheability::WriteCombining
        );
        assert_eq!(
            frame_map_cacheability(false, false),
            FrameMapCacheability::NoCacheWriteThrough
        );
    }
}

// ─── CSpace teardown (A2, PLAN-PHASE7 7.2) ──────────────────────────────

/// Typed-registry occupancy snapshot for conservation assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryCounts {
    pub cnodes: usize,
    pub untypeds: usize,
    pub endpoints: usize,
    pub notifications: usize,
    pub tcbs: usize,
    pub frames: usize,
}

/// Current typed-registry occupancy (A2 conservation baseline).
pub fn registry_counts() -> RegistryCounts {
    let space = CAP_SPACE.lock();
    RegistryCounts {
        cnodes: space.cnodes.iter().flatten().count(),
        untypeds: space.untypeds.iter().flatten().count(),
        endpoints: space.endpoints.iter().flatten().count(),
        notifications: space.notifications.iter().flatten().count(),
        tcbs: space.tcbs.iter().flatten().count(),
        frames: space.frames.iter().flatten().count(),
    }
}

/// Reclaim report for A2 conservation assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DestroyCspaceReport {
    pub cnodes: usize,
    pub untypeds: usize,
    pub endpoints: usize,
    pub notifications: usize,
    pub tcbs: usize,
    pub frames: usize,
    /// Physical bytes returned to the PMM (untyped ranges + directly-owned
    /// frames not covered by a freed untyped).
    pub phys_bytes_freed: u64,
}

/// Dry-run used before process-exit mutates sibling threads: a CSpace that
/// still owns a TCB cap cannot be torn down by A3's ordering.
pub fn cspace_has_tcb_caps(root_cnode_id: u64) -> bool {
    let space = CAP_SPACE.lock();
    let Some(root) = space.cnode(root_cnode_id) else {
        return true;
    };
    let mut tree: heapless::Vec<u64, 64> = heapless::Vec::new();
    if tree.push(root_cnode_id).is_err() {
        return true;
    }
    let mut scan = 0usize;
    while scan < tree.len() {
        let id = tree[scan];
        scan += 1;
        let Some(cnode) = space.cnode(id) else { continue };
        for i in 0..cnode.num_slots() {
            if let Some(cap) = cnode.get(i) {
                if cap.cap_type == CapType::Tcb {
                    return true;
                }
                if cap.cap_type == CapType::CNode
                    && cap.object_ref != 0
                    && cap.object_ref != id
                    && !tree.contains(&cap.object_ref)
                    && tree.push(cap.object_ref).is_err()
                {
                    return true;
                }
            }
        }
    }
    let _ = root;
    false
}

/// Destroy a CSpace by root CNode id: walk the whole CNode tree (the root
/// plus any CNode caps it contains), revoke every capability's CDT node,
/// clear the slots, free every typed object that has no remaining
/// reference in ANY cnode, and return physical memory to the PMM:
/// each freed untyped's whole range (retyped children live inside it and
/// are NEVER freed separately — no double reclaim), plus frames not
/// covered by a freed untyped range.
///
/// CAP_SPACE is held across the walk and the frees (bounded: candidates
/// ≤ tree slots; the no-reference scan is registry-wide but read-only).
/// Fail-closed: unknown root, or a TCB object still installed in the
/// scheduler, refuses the destroy (A3 owns thread teardown ordering).
/// Releasable untyped ranges past the collector capacity likewise
/// refuse in the read-only preflight, before any slot is cleared
/// (wave-30 proc29).
/// Capacity of the Phase-3 freed-untyped-range collector in
/// destroy_cspace. The read-only preflight refuses before any
/// slot clearing when the releasable range count exceeds this.
const MAX_DESTROY_UNTYPED_RANGES: usize = 64;

pub fn destroy_cspace(root_cnode_id: u64) -> Result<DestroyCspaceReport, &'static str> {
    let mut space = CAP_SPACE.lock();
    if space.cnode(root_cnode_id).is_none() {
        return Err("unknown root CNode");
    }

    // Phase 1: collect the CNode tree (root + CNode caps found inside),
    // bounded by the registry size.
    let mut tree: heapless::Vec<u64, 64> = heapless::Vec::new();
    tree.push(root_cnode_id).map_err(|_| "cspace tree too deep")?;
    let mut scan = 0usize;
    while scan < tree.len() {
        let id = tree[scan];
        scan += 1;
        let Some(cnode) = space.cnode(id) else { continue };
        let slots = cnode.num_slots();
        for i in 0..slots {
            if let Some(cap) = cnode.get(i) {
                if cap.cap_type == CapType::CNode
                    && cap.object_ref != 0
                    && cap.object_ref != id
                    && !tree.contains(&cap.object_ref)
                {
                    tree.push(cap.object_ref)
                        .map_err(|_| "cspace tree too deep")?;
                }
            }
        }
    }

    // Preflight BEFORE any mutation: a CSpace that still owns a TCB object
    // must refuse with its slots intact (A3 owns thread teardown ordering).
    for &id in tree.iter() {
        let Some(cnode) = space.cnode(id) else { continue };
        for i in 0..cnode.num_slots() {
            if let Some(cap) = cnode.get(i) {
                if cap.cap_type == CapType::Tcb {
                    return Err("cspace still owns a TCB object (A3 ordering)");
                }
            }
        }
    }

    // Pre-collect object candidates read-only, then refuse a mapped
    // candidate BEFORE any slot is cleared (wave-26 proc25): a refused
    // destroy leaves every slot intact, so the caller can unmap the
    // frames and retry. Clearing first (the previous order) destroyed
    // the caps needed to unmap, and a retry then found an empty
    // candidate set, passed vacuously, and leaked every object while
    // the reaper freed leaf phys under any still-live peer mapping.
    // A mapped Frame's phys must never return to the PMM while a PTE
    // still names it (arg-block delivery copies through live PTEs).
    // Covers directly-owned Frame candidates and frames inside
    // candidate untyped ranges (freed wholesale below).
    // Dedupe on the distinct (type, id) pair, first occurrence wins:
    // minted aliases in several slots name one object, freed once in
    // Phase 3, so report counters must see it once. Phase 2 still
    // clears every slot, revoking every alias CDT node.
    let mut candidates: heapless::Vec<(CapType, u64), 256> = heapless::Vec::new();
    for &id in tree.iter() {
        let Some(cnode) = space.cnode(id) else { continue };
        let slots = cnode.num_slots();
        for i in 0..slots {
            if let Some(cap) = cnode.get(i) {
                if cap.object_ref != 0 && !candidates.contains(&(cap.cap_type, cap.object_ref)) {
                    candidates
                        .push((cap.cap_type, cap.object_ref))
                        .map_err(|_| "cspace object overflow")?;
                }
            }
        }
    }
    let mapped_frame =
        candidates
            .iter()
            .any(|(cap_type, obj_id)| match cap_type {
                CapType::Frame => space.frame_has_live_mappings(*obj_id),
                CapType::Untyped => space.untyped_has_mapped_frame(*obj_id),
                _ => false,
            });
    if mapped_frame {
        return Err("frame still mapped (unmap before cspace destroy)");
    }

    // Preflight BEFORE any mutation (wave-30 proc29): count the
    // distinct untyped ranges Phase 3 would collect (registry
    // extent present and no reference outside this tree, so the
    // Phase-3 releasability check passes after clearing). More
    // than the collector holds must refuse here with slots
    // intact: post-clear the same overflow aborted mid-free
    // after up to 64 wholesale range frees, stranding every
    // later object. Recovery: drop excess untyped caps from the
    // tree or tear down holder cspaces first, then retry.
    let mut range_count = 0usize;
    for (index, &(cap_type, obj_id)) in candidates.iter().enumerate() {
        if cap_type != CapType::Untyped {
            continue;
        }
        if candidates[..index]
            .iter()
            .any(|&(seen_type, seen_id)| seen_type == CapType::Untyped && seen_id == obj_id)
        {
            continue;
        }
        if space.untyped(obj_id).is_none() {
            continue;
        }
        if space.referenced_outside_tree(&tree, cap_type, obj_id) {
            continue;
        }
        range_count += 1;
    }
    if range_count > MAX_DESTROY_UNTYPED_RANGES {
        return Err("untyped range overflow");
    }

    // Phase 2: revoke CDT nodes + clear slots (candidates pre-collected
    // above; the root cnode itself is freed last).
    {
        let mut cdt = CDT.lock();
        for &id in tree.iter() {
            let Some(cnode) = space.cnode_mut(id) else { continue };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.remove(i) {
                    if cap.cdt_node != CDT_NODE_NONE {
                        cdt.revoke(cap.cdt_node);
                    }
                }
            }
        }
    }

    // PREFLIGHT (review hardening): a TCB object still installed in this
    // CSpace must refuse the destroy BEFORE any mutation — thread teardown
    // ordering belongs to A3. Checking here (after slot clearing but
    // before any registry free) keeps the failure state recoverable: the
    // slots are cleared but no object is freed and the root remains.
    if candidates
        .iter()
        .any(|(cap_type, _)| *cap_type == CapType::Tcb)
    {
        return Err("cspace still owns a TCB object (A3 ordering)");
    }

    let mut report = DestroyCspaceReport {
        cnodes: 0,
        untypeds: 0,
        endpoints: 0,
        notifications: 0,
        tcbs: 0,
        frames: 0,
        phys_bytes_freed: 0,
    };

    // Freed untyped ranges: retyped frames inside them are covered.
    let mut untyped_ranges: heapless::Vec<(u64, u64), MAX_DESTROY_UNTYPED_RANGES> =
        heapless::Vec::new();

    // Phase 3: free unreferenced objects, untypeds first (so their ranges
    // are known before frame phys handling).
    for &(cap_type, obj_id) in candidates.iter() {
        if cap_type != CapType::Untyped {
            continue;
        }
        // Still referenced anywhere (another cspace holds a cap to it)?
        if space.object_referenced(cap_type, obj_id) {
            continue;
        }
        // Copy the extent out before clearing the slot (borrow discipline).
        let extent = space
            .untyped(obj_id)
            .map(|ut| (ut.base, ut.size_bits()));
        if let Some((base, size_bits)) = extent {
            let len = 1u64 << size_bits;
            untyped_ranges
                .push((base.as_u64(), len))
                .map_err(|_| "untyped range overflow")?;
            space.untypeds[(obj_id - 1) as usize] = None;
            report.untypeds += 1;
            report.phys_bytes_freed += len;
            // The untyped's whole range returns to the PMM exactly once;
            // retyped children inside it are covered and never freed twice.
            crate::mm::pmm::PMM
                .lock()
                .free(base, (size_bits - 12) as usize);
        }
    }

    for &(cap_type, obj_id) in candidates.iter() {
        if space.object_referenced(cap_type, obj_id) {
            continue;
        }
        match cap_type {
            CapType::CNode => {
                if obj_id == root_cnode_id {
                    // Root freed below (it may still be referenced by its
                    // own self-cap removal order).
                    continue;
                }
                space.cnodes[(obj_id - 1) as usize] = None;
                report.cnodes += 1;
            }
            CapType::Untyped => {}
            CapType::Endpoint => {
                space.endpoints[(obj_id - 1) as usize] = None;
                report.endpoints += 1;
            }
            CapType::Notification => {
                space.notifications[(obj_id - 1) as usize] = None;
                report.notifications += 1;
            }
            CapType::Tcb => {
                // Unreachable: the preflight above refuses TCB-bearing
                // CSpaces before any free (A3 owns thread teardown).
                continue;
            }
            CapType::Frame => {
                // Copy the frame extent out before clearing the slot.
                let extent = space
                    .frames
                    .get((obj_id - 1) as usize)
                    .and_then(|f| f.as_ref())
                    .map(|frame| (frame.phys_base(), 1u64 << frame.size_bits()));
                if let Some((phys, len)) = extent {
                    // Overlap form, not strict containment (wave-28
                    // proc27, sibling of proc26): a frame straddling
                    // a freed untyped edge must read covered, or its
                    // phys takes a second PMM free over pages the
                    // wholesale range free already returned. Contained
                    // and disjoint verdicts are unchanged. Ends
                    // saturate at MAX (wave-29 proc28): reachable
                    // ends never overflow, so verdicts are unchanged
                    // there, and a wrapped plain end near MAX would
                    // invert this check into a second free.
                    let covered = untyped_ranges
                        .iter()
                        .any(|&(base, ulen)| {
                            phys.as_u64() < base.saturating_add(ulen)
                                && base < phys.as_u64().saturating_add(len)
                        });
                    space.frames[(obj_id - 1) as usize] = None;
                    report.frames += 1;
                    if !covered {
                        report.phys_bytes_freed += len;
                        // Directly-owned frame (provisioned by the kernel
                        // outside any untyped): return to the PMM.
                        let order = if len == 4096 { 0 } else { 9 };
                        crate::mm::pmm::PMM.lock().free(phys, order);
                    }
                }
            }
            _ => {
                // Virtio/other kernel-mediated objects: freed by their own
                // subsystems (S6 broker revocation), not here.
            }
        }
    }

    // Phase 4: free the root CNode (its self-cap was cleared in phase 2).
    if !space.object_referenced(CapType::CNode, root_cnode_id) {
        space.cnodes[(root_cnode_id - 1) as usize] = None;
        report.cnodes += 1;
    } else {
        return Err("root CNode still referenced after teardown");
    }

    Ok(report)
}

impl CapabilitySpace {
    /// True when any frame inside the untyped's range still has a live
    /// mapping (freeing the range would free mapped phys under live PTEs).
    fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool {
        let Some(extent) = self
            .untypeds
            .get((untyped_id - 1) as usize)
            .and_then(|ut| ut.as_ref())
            .map(|ut| (ut.base.as_u64(), 1u64 << ut.size_bits()))
        else {
            return false;
        };
        let (base, len) = extent;
        self.frames.iter().flatten().any(|frame| {
            let phys = frame.phys_base().as_u64();
            let flen = 1u64 << frame.size_bits();
            // Overlap form, not strict containment (wave-27 proc26):
            // a frame straddling either edge of the range must refuse
            // the free just like a contained frame. Reachable frames
            // are retype-confined inside their parent untyped, so this
            // is defense in depth; contained and disjoint verdicts are
            // unchanged (containment implies overlap, disjoint and
            // adjacent ranges overlap nothing). Ends saturate at
            // MAX (wave-29 proc28): reachable ends never overflow,
            // so verdicts are unchanged there, and a wrapped plain
            // end near MAX would invert this check into a missed
            // mapped frame.
            phys < base.saturating_add(len)
                && base < phys.saturating_add(flen)
                && frame.mappings().iter().any(|slot| slot.is_some())
        })
    }

    /// True when the frame still has a live mapping in any VSpace.
    fn frame_has_live_mappings(&self, frame_id: u64) -> bool {
        self.frames
            .get((frame_id - 1) as usize)
            .and_then(|frame| frame.as_ref())
            .map(|frame| frame.mappings().iter().any(|slot| slot.is_some()))
            .unwrap_or(false)
    }

    /// True when any cnode in the registry still holds a capability of the
    /// given type referencing `obj_id` (read-only registry scan).
    fn object_referenced(&self, cap_type: CapType, obj_id: u64) -> bool {
        for cnode in self.cnodes.iter().flatten() {
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if cap.cap_type == cap_type && cap.object_ref == obj_id {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// True when any cnode OUTSIDE `tree` still holds a capability
    /// of the given type referencing `obj_id` (read-only scan).
    /// Pre-clear counterpart of object_referenced for the
    /// destroy range-cap preflight: tree slots still hold their
    /// caps at preflight time, so only outside references survive
    /// Phase-2 clearing and skip the Phase-3 range collection.
    fn referenced_outside_tree(&self, tree: &[u64], cap_type: CapType, obj_id: u64) -> bool {
        for (index, cnode) in self.cnodes.iter().enumerate() {
            if tree.contains(&((index + 1) as u64)) {
                continue;
            }
            let Some(cnode) = cnode else { continue };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if cap.cap_type == cap_type && cap.object_ref == obj_id {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// A2 bringup evidence (PLAN-PHASE7 7.2 exit gate): build a self-contained
/// minimal CSpace (root CNode + bootstrap untyped), retype one frame from
/// the untyped, destroy the CSpace, and assert registry-count conservation
/// (objects_in == objects_out) plus PMM conservation (the untyped's whole
/// range returns exactly once — the retyped frame inside it is never
/// double-freed).
#[cfg(feature = "bringup-self-tests")]
pub fn a2_cspace_destroy_self_test() {
    let counts_before = registry_counts();
    let pmm_before = crate::mm::pmm::PMM.lock().free_frames();

    let Ok(root_cap) = create_minimal_root_cspace() else {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=create");
        return;
    };
    let root_id = root_cap.object_ref;

    // The bootstrap untyped lives at ROOT_UNTYPED_SLOT; retype one 4K
    // frame from it into slot 2.
    let ut_id = {
        let space = CAP_SPACE.lock();
        space
            .cnode(root_id)
            .and_then(|c| c.get(ROOT_UNTYPED_SLOT))
            .map(|cap| cap.object_ref)
            .unwrap_or(0)
    };
    if ut_id == 0 {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=no-untyped");
        return;
    }
    if retype_into_slot(root_id, ut_id, 2, CapType::Frame, 12, 1).is_err() {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=retype");
        return;
    }

    let counts_mid = registry_counts();
    let Ok(report) = destroy_cspace(root_id) else {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=destroy");
        return;
    };
    let counts_after = registry_counts();
    let pmm_after = crate::mm::pmm::PMM.lock().free_frames();

    if counts_after == counts_before
        && counts_mid.cnodes == counts_before.cnodes + 1
        && counts_mid.untypeds == counts_before.untypeds + 1
        && counts_mid.frames == counts_before.frames + 1
        && report.cnodes == 1
        && report.untypeds == 1
        && report.frames == 1
        && pmm_after == pmm_before
    {
        crate::serial_println!(
            "[A2] cspace destroy: PASS cnodes=1 untypeds=1 frames=1 phys_freed={} pmm_before={} pmm_after={}",
            report.phys_bytes_freed,
            pmm_before,
            pmm_after
        );
    } else {
        crate::serial_println!(
            "[A2] cspace destroy: FAIL before={:?} mid={:?} after={:?} report={:?} pmm {}->{}",
            counts_before,
            counts_mid,
            counts_after,
            report,
            pmm_before,
            pmm_after
        );
    }
}
