//! `pt` — the Phase 32 passthrough device model (P32-R3..R7).
//!
//! The VMM's model of a claimed PCI endpoint: once `SYS_DEVICE_CLAIM`
//! has minted the endpoint's resource set into the `vmm` domain's
//! CSpace (DDENV `mmio[]` IoMem caps + `irq[]` Interrupt singleton +
//! DEVICE_DMA authority + device handle), the guest sees a virtual
//! function whose config space is a 256 B shadow built from
//! `SYS_DEVICE_CFG` reads, whose memory BARs mirror pages of the
//! claimed IoMem set through `SYS_GMEM_MAP_IOMEM` leaves, and whose
//! INTx line is a RAM-backed IOAPIC page feeding
//! `SYS_VM_INJECT_INTERRUPT`.
//!
//! # Module map
//!
//! - [`cfgshadow`] — the 256 B guest-visible config image (P32-R3
//!   shadow + P32-R4 write whitelist and drop histogram).
//! - [`barmirror`] — guest BAR programming → per-page `GMEM_MAP_IOMEM`
//!   of the declared windows (P32-R3 mirror leg).
//! - [`ioapic`] — the RAM-backed 24-pin redirection table at guest GPA
//!   `0xFEC0_0000` and the Interrupt-cap → inject → EOI → `IRQ_ACK`
//!   chain machinery (P32-R6).
//! - [`msi`] — the message-signaled delivery model (36.4 / A-36-2's
//!   vmm half): per-vector row-77 binds → the authored remappable pair
//!   → notify → `VM_INJECT` of the guest's programmed vector.
//! - [`bookkeep`] — INV-PT-1 bookkeeping: the `dma_map == gmem_map`
//!   attach gate and the unmap-order witness (P32-R5).
//! - [`teardown`] — the `QUIESCE → DETACH → DMA_UNMAP → GMEM_UNMAP
//!   (IoMem first) → Frame free → anchor revoke` orderer.
//!
//! # The door surface (`PtDoor`)
//!
//! Every model method that reaches the kernel takes `&mut impl
//! PtDoor`; each trait method issues exactly one syscall door. The
//! production binding is a thin libveridian shim the K-phase wires at
//! runtime; the r32_3 host pins drive a journaling mock that records a
//! [`DoorEvent`] per call — the ordering evidence is the journal, not
//! trusting the model's word for it.
//!
//! # Interpretation note — the IOAPIC page layout
//!
//! P32-R6 names the contract "the `IOREGSEL`/`IOWIN` page → RTE
//! reconstruction". A real IOAPIC's select+window interface cannot be
//! served from a guest-RAM page: `IOWIN` reads require the select
//! register's effect to persist, and two RAM cells carry only the last
//! transaction — a lo-then-hi RTE program burst between read points
//! would lose the lo half, contradicting DQ-32-1's own boot-safety
//! argument. The page is therefore the **indirect register file laid
//! flat**: register index `i` lives at byte offset `i * 4` (RTE pin n
//! lo/hi at `0x40 + 8n` / `0x44 + 8n` — indices `0x10+2n`/`0x11+2n`
//! verbatim). The architectural cell offsets (IOREGSEL at `0x00`,
//! IOWIN at `0x10`) remain guest-visible scratch; writes there are
//! inert. Every injection/EOI re-decodes the RTE from the page —
//! nothing is cached — honoring "reconstruct on every inject/EOI" and
//! DQ-32-1's one-stale-injection lag literally. Flagged for the
//! architect: if a literal select+window transcription model was
//! intended, this layer changes, not the doors.
//!
//! No `alloc`, no `unsafe`, no guest instruction executed — same
//! discipline as `virtio/`. Every guest write is hostile input
//! (R-LDD-6): models return typed errors, never panic, never silently
//! succeed.

#![forbid(unsafe_code)]

pub mod barmirror;
pub mod bookkeep;
pub mod cfgshadow;
pub mod ioapic;
pub mod msi;
pub mod teardown;

/// One inventory MMIO window as the DDENV publishes it —
/// `(phys_base, len)` verbatim (33.4): bounds a BAR's advertised run
/// when a sibling BAR's pages are physically contiguous with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryMmio {
    /// Window physical base.
    pub phys_base: u64,
    /// Window length in bytes.
    pub len: u64,
}

/// Inventory windows per claimable record — `INVENTORY_MAX_MMIO` (the
/// inventory contract's bound; re-declared here to keep the model
/// free of libveridian types the host harness doesn't link).
pub const INVENTORY_MAX_MMIO: usize = 4;

/// A claim-minted IoMem window as DDENV v2 publishes it — the
/// DECLARED window record verbatim (38.1 / A-38-1): the claim
/// installs one `IoMem` cap per maximal *admitted* aligned CHUNK of
/// the window (granules drawn from {12, 21, 30}), `cap_slot` naming
/// the first chunk's slot and the run occupying `chunk_count`
/// consecutive slots. The window records are the claim's occupancy
/// unit — consumers walk CHUNKS via [`for_each_chunk`], never a
/// re-derived page count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimedWindow {
    /// Physical base of the window.
    pub phys_base: u64,
    /// Window length in bytes (the authored extent).
    pub len: u64,
    /// Child-root slot of the window's FIRST chunk cap.
    pub cap_slot: u64,
    /// Number of `IoMem` chunk caps the window occupies —
    /// `window_chunk_count(phys_base, len)` as the kernel minted it.
    pub chunk_count: u16,
}

/// One minted `IoMem` chunk — the leaf granularity of every door that
/// maps claimed memory (`SYS_GMEM_MAP_IOMEM` maps the OBJECT's own
/// granule; `SYS_VSPACE_MAP_FRAME` accepts `size_bits == 12` only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimChunk {
    /// Physical base of the chunk.
    pub phys_base: u64,
    /// Child-root slot of the chunk's `IoMem` cap.
    pub cap_slot: u64,
    /// The chunk's `size_bits` — its leaf granule (12 → 4 KiB PT
    /// leaf, 21 → 2 MiB PD-PS, 30 → 1 GiB PDPTE-PS).
    pub size_bits: u8,
}

/// The admitted chunk granules, descending — the shared contract's
/// lattice, re-declared so the model stays free of libveridian types
/// the host harness doesn't link (byte-exact mirror of
/// `shared::ddenv::IOMEM_CHUNK_SIZE_BITS`).
const PT_CHUNK_SIZE_BITS: [u8; 3] = [30, 21, 12];

/// The chunk size a window offset admits — the greatest lattice
/// member dividing `phys` and fitting `remaining` bytes (byte-exact
/// mirror of `shared::ddenv::iomem_chunk_size_bits`; the claim mints
/// by the same enumerator, so this reproduces the minted layout).
const fn pt_chunk_size_bits(phys: u64, remaining: u64) -> u8 {
    let mut i = 0usize;
    while i < PT_CHUNK_SIZE_BITS.len() {
        let bits = PT_CHUNK_SIZE_BITS[i];
        if remaining >> bits != 0 && phys & ((1u64 << bits) - 1) == 0 {
            return bits;
        }
        i += 1;
    }
    12
}

/// Enumerate a window record's minted chunks in slot order —
/// `f(phys_base, cap_slot, size_bits)` per chunk; returns the count
/// walked (== `w.chunk_count` under the contract).
pub fn for_each_chunk(w: &ClaimedWindow, mut f: impl FnMut(u64, u64, u8)) -> usize {
    let mut i = 0usize;
    let mut phys = w.phys_base;
    let mut slot = w.cap_slot;
    while i < usize::from(w.chunk_count) {
        let bits = pt_chunk_size_bits(phys, w.phys_base + w.len - phys);
        f(phys, slot, bits);
        phys += 1u64 << bits;
        slot += 1;
        i += 1;
    }
    i
}

/// Resolve the `IoMem` chunk cap covering `phys` inside `windows` —
/// the cap's own granule (carried in `size_bits`). `None` when no
/// declared window covers it.
pub fn chunk_covering(windows: &[ClaimedWindow], phys: u64) -> Option<ClaimChunk> {
    let mut hit = None;
    for w in windows {
        if hit.is_some() {
            break;
        }
        for_each_chunk(w, |cphys, slot, bits| {
            if hit.is_none() && phys >= cphys && phys < cphys + (1u64 << bits) {
                hit = Some(ClaimChunk {
                    phys_base: cphys,
                    cap_slot: slot,
                    size_bits: bits,
                });
            }
        });
    }
    hit
}

/// A claimed Interrupt singleton: the declared ISA/GSI line and its
/// cap slot in the claiming domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimedIrq {
    /// Declared ISA line (GSI under identity mapping → IOAPIC pin).
    pub line: u16,
    /// Child-root slot of the singleton `Interrupt` cap.
    pub cap_slot: u64,
}

/// The claim set the pt model consumes — the corroborated DDENV view
/// plus the slots the teardown legs need.
#[derive(Clone, Copy, Debug)]
pub struct ClaimSet {
    /// The device handle cptr (`DEVICE_CFG` door target).
    pub device_handle: u64,
    /// Up to [`MAX_CLAIM_WINDOWS`] declared IoMem window records.
    pub windows: [ClaimedWindow; MAX_CLAIM_WINDOWS],
    /// Number of valid `windows` entries.
    pub window_count: usize,
    /// The INTx Interrupt singleton, if the record authored a line.
    pub irq: Option<ClaimedIrq>,
    /// The DEVICE_DMA authority cptr, if the claim carried a scope.
    pub dma_authority: Option<u64>,
    /// The claim anchor cptr — the teardown's last revoke target.
    pub anchor: Option<u64>,
    /// The claim generation (DDENV `claim_generation`).
    pub generation: u32,
    /// The inventory's per-window extents (`DDENV mmio[0..]` verbatim):
    /// BARs whose phys runs are contiguous with a sibling BAR's pages
    /// still advertise only their own authored extent (33.4).
    pub inventory_mmio: [InventoryMmio; INVENTORY_MAX_MMIO],
    /// Number of valid `inventory_mmio` entries.
    pub inventory_mmio_count: usize,
}

/// Window-record capacity (38.1 / A-38-1): one entry per declared
/// window record the DDENV publishes — the inventory's per-record
/// bound, not a mint count. (The claim's mint budget lives kernel-
/// side in `MAX_CLAIM_IOMEM_MINTS` — 38.2's records walk their chunk
/// occupancy via [`for_each_chunk`].)
pub const MAX_CLAIM_WINDOWS: usize = INVENTORY_MAX_MMIO;

/// `GMAP_PERM_READ | GMAP_PERM_WRITE` — the only legal perms for an
/// IoMem leaf (`SYS_GMEM_MAP_IOMEM` refuses EXEC).
pub const GMAP_RW: u64 = 0b011;

/// Guest GPA of the IOAPIC page — the architectural PC-compat base.
pub const IOAPIC_GPA: u64 = 0xFEC0_0000;

/// One syscall-door invocation, as the test mock journals it. The pin
/// oracle asserts on these sequences — the enum is the contract
/// vocabulary for what each model leg emits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorEvent {
    /// `SYS_DEVICE_CFG` read of one config dword.
    CfgRead { offset: u16 },
    /// `SYS_DEVICE_CFG` masked write of the PCI_COMMAND word.
    CfgWriteCommand { command: u16 },
    /// `SYS_GMEM_MAP_IOMEM` — one IoMem page into the guest NPT.
    GmemMapIoMem { iomem: u64, gpa: u64, perms: u64 },
    /// `SYS_GMEM_UNMAP` — one leaf by GPA.
    GmemUnmap { gpa: u64 },
    /// `SYS_DMA_DOMAIN_CREATE` over the DEVICE_DMA authority.
    DmaDomainCreate { authority: u64 },
    /// `SYS_DMA_MAP` — one guest-RAM frame at an IOVA.
    DmaMap {
        domain: u64,
        iova: u64,
        frame: u64,
        len: u64,
    },
    /// `SYS_DMA_UNMAP`.
    DmaUnmap { domain: u64, iova: u64, len: u64 },
    /// `SYS_DMA_ATTACH_DEVICE` — bind the endpoint to its domain.
    DmaAttach { domain: u64, device: u64 },
    /// `SYS_DMA_DETACH_DEVICE`.
    DmaDetach { domain: u64, device: u64 },
    /// `SYS_DMA_DOMAIN_QUIESCE` — drain in-flight DMA.
    DmaQuiesce { domain: u64 },
    /// `SYS_INTERRUPT_BIND` — singleton → notification/badge.
    InterruptBind { irq: u64, notification: u64, badge: u64 },
    /// `SYS_IRQ_ACK` — EOI leg closes the hardware line.
    IrqAck { irq: u64 },
    /// `SYS_VM_INJECT_INTERRUPT` — guest IDT vector.
    VmInject { vector: u8 },
    /// Frame cap free — the backing returns to the untyped watermark.
    FrameFree { frame: u64 },
    /// Claim-anchor revoke — ownership release, last leg.
    AnchorRevoke { anchor: u64 },
    /// `SYS_DEVICE_CFG` write — the MSI-X message-control dword
    /// (36.4: Enable + Function Mask only, masked door-side).
    CfgWriteMsixMc { offset: u16, mc: u32 },
    /// `SYS_INTERRUPT_MSI_BIND` — the row-77 lazy per-vector mint.
    InterruptMsiBind {
        table_index: u64,
        notification: u64,
        badge: u64,
        out_slot: u64,
    },
}

/// The passthrough door surface — one method per ratified door call.
///
/// `Err` values are the raw typed door codes (`SYS_ERR_*`); the models
/// never translate them — a door refusal surfaces verbatim so the
/// caller can journal and react.
pub trait PtDoor {
    /// `SYS_DEVICE_CFG` read — dword at `offset` (`< 0x1000`, aligned).
    fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64>;
    /// `SYS_DEVICE_CFG` write — the PCI_COMMAND masked-write door
    /// (offset `0x04`, `command` already masked to `0x0407`).
    fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64>;
    /// `SYS_DEVICE_CFG` write — the MSI-X message-control dword at
    /// `offset` (the walked cap-`0x11` base), `mc` already masked to
    /// Enable + Function Mask (36.4's bounded extension — the kernel
    /// refuses any other bits).
    fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64>;
    /// `SYS_INTERRUPT_MSI_BIND` — mint the lazy per-vector singleton
    /// `Interrupt` cap for `table_index` of this door's claimed
    /// device into `out_slot`, bound to `notification`/`badge`.
    /// Returns the authored remappable `(addr, data)` pair the caller
    /// publishes into the device's MSI/MSI-X entry.
    fn interrupt_msi_bind(
        &mut self,
        table_index: u64,
        notification: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<(u32, u32), u64>;
    /// `SYS_GMEM_MAP_IOMEM` — one claimed page at `gpa`.
    fn gmem_map_iomem(&mut self, iomem_cptr: u64, gpa: u64, perms: u64) -> Result<(), u64>;
    /// `SYS_GMEM_UNMAP` — remove the leaf at `gpa`.
    fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64>;
    /// `SYS_DMA_DOMAIN_CREATE` over the claimed authority — returns the
    /// minted domain cptr.
    fn dma_domain_create(&mut self, authority_cptr: u64) -> Result<u64, u64>;
    /// `SYS_DMA_MAP` — `frame` backing at device-side `iova`.
    fn dma_map(
        &mut self,
        domain: u64,
        iova: u64,
        frame_cptr: u64,
        len: u64,
        perms: u64,
    ) -> Result<(), u64>;
    /// `SYS_DMA_UNMAP` — `[iova, iova + len)`.
    fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64>;
    /// `SYS_DMA_ATTACH_DEVICE` — endpoint → domain.
    fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64>;
    /// `SYS_DMA_DETACH_DEVICE`.
    fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64>;
    /// `SYS_DMA_DOMAIN_QUIESCE`.
    fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64>;
    /// `SYS_INTERRUPT_BIND` — singleton `irq` fires `notification` with
    /// `badge`.
    fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64>;
    /// `SYS_IRQ_ACK` — re-arm the singleton after guest EOI.
    fn irq_ack(&mut self, irq: u64) -> Result<(), u64>;
    /// `SYS_VM_INJECT_INTERRUPT` — deliver `vector` to the guest.
    fn vm_inject(&mut self, vector: u8) -> Result<(), u64>;
    /// Frame free — the cap whose revoke returns the backing page to
    /// the untyped watermark (`CNODE_REVOKE` leg at bind time).
    fn frame_free(&mut self, frame_cptr: u64) -> Result<(), u64>;
    /// Claim-anchor revoke — `CNODE_REVOKE` on the anchor.
    fn anchor_revoke(&mut self, anchor_cptr: u64) -> Result<(), u64>;
}

/// A typed refusal common to the pt layer — guest-visible model errors
/// keep the hostile-input contract (R-LDD-6): named variants, never
/// panics.
pub trait PtError: core::fmt::Debug + core::fmt::Display {}
