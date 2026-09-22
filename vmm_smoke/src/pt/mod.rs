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

/// A claim-minted IoMem window as the DDENV publishes it, EXPANDED to
/// page granularity (33.3 / DQ-33-3): the claim installs one
/// `size_bits == 12` IoMem cap per 4 KiB page of each declared window,
/// so each `ClaimedWindow` is one page — `phys_base` the page's
/// physical base, `cap_slot` its child-root slot. The model maps these
/// pages only — the kernel's `owner_cspace_root` gate does the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimedWindow {
    /// Physical base of the page.
    pub phys_base: u64,
    /// Child-root slot of the page's `IoMem` cap.
    pub cap_slot: u64,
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
    /// Up to [`MAX_CLAIM_WINDOWS`] declared IoMem windows.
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

/// Claimed-page capacity (33.3 / DQ-33-3): one entry per IoMem cap the
/// claim can install — sized to the claim plan's page budget (the
/// e1000's BAR0 32 + BAR1 32 + BAR3 4 = 68 pages, plus slack), not the
/// inventory's per-record window count.
pub const MAX_CLAIM_WINDOWS: usize = 72;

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
