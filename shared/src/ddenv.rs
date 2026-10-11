//! # DDENV — the driver-domain environment block (R0.8 §3.1)
//!
//! Wire-level contract between `init` (the author), the loader (the
//! mapper), and ring-3 driver domains (the readers). The loader maps one
//! page of this layout read-only into a spawned driver domain's VSpace at
//! [`DDENV_MAP_VADDR`] and delivers the address through the initial-arg0
//! channel (`SYS_THREAD_ARG0`).
//!
//! Layout is contract-frozen like `slot_layout.rs`: versioned
//! ([`DDENV_VERSION`]), plain `repr(C)` fixed arrays, serde-free, never
//! silently extended. Every `cap_slot` value names a slot the claim
//! actually installed (§2.2 window order: MMIO caps 0..n, one Interrupt
//! singleton per declared ISA source, the DEVICE_DMA authority iff the
//! record's DMA scope is effective (declared ∧ covered), then the
//! device handle); a DDENV entry
//! without its cap present is a loader bug, fail-closed at the driver.
//! Freeze status: frozen at v2 — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

#![allow(dead_code)]

/// Magic tag at the head of the block — `"DDEV"` little-endian.
pub const DDENV_MAGIC: u32 = u32::from_le_bytes(*b"DDEV");
/// Layout version. Any field-level change is a new version.
/// 1 → 2 (A-38-1): `DdenvMmio` occupancy becomes per-chunk — the
/// claim mints one `IoMem` cap per admitted *chunk* of a declared
/// window, so `cap_slot` names the first chunk's slot and
/// `chunk_count` names the run. v1 readers decode `len / 4096`
/// occupancy instead and refuse v2 on the version check.
/// 2 → 3 (Track U Wave B1, SPAWN-RUNV): `Ddenv` gains the `args`
/// tail — the argv/envp block the `pm` door's RUNV stages for a
/// spawned program (`DdenvArgs`, always present on a v3 page;
/// `argc == envc == 0` is the honest no-argv record for RUN and
/// claim spawns). v2 readers refuse v3 on the version check.
pub const DDENV_VERSION: u32 = 3;

/// `DdenvArgs` block magic — `"ARGV"` little-endian, stamped on
/// every v3 page so the block's presence is detectable apart from
/// the header version.
pub const DDENV_ARGS_MAGIC: u32 = u32::from_le_bytes(*b"ARGV");
/// The args block's own layout version.
pub const DDENV_ARGS_VERSION: u32 = 1;

/// Maximum device entries one DDENV page carries.
pub const DDENV_MAX_DEVICES: usize = 8;
/// Maximum MMIO windows per device entry (the inventory bound).
pub const DDENV_MAX_MMIO: usize = 4;
/// Maximum declared IRQ sources per device entry (the inventory bound).
pub const DDENV_MAX_IRQ: usize = 2;

/// `cap_slot`/`handle_slot`/`dma_authority_slot` value meaning "not
/// installed" — never a valid CNode slot (child roots are radix-12).
pub const DDENV_SLOT_NONE: u16 = 0xFFFF;

/// Child-VSpace address the loader maps the DDENV page at. Chosen below
/// the telemetry band (`0x7FFF_FF00_0000`) and above every agent
/// image/heap region so it can never collide with a spawned ELF segment,
/// the agent heap (`0x5000_…`), or the provisioned stack
/// (`0x7FFF_FFFE_F000`..).
pub const DDENV_MAP_VADDR: u64 = 0x0000_7FFF_FD00_0000;

// ── `class` encoding (shared with the §3.2 inventory publication) ──────

/// Authority-record entry — `grant_class` names the issued cap's class;
/// `handle_slot` names the `Authority` cap's slot (for `VM_HOSTING` the
/// entry carries only that grant cap).
pub const DDENV_CLASS_AUTHORITY: u8 = 0;
/// `DeviceType::Display` records.
pub const DDENV_CLASS_DISPLAY: u8 = 1;
/// `DeviceType::Storage` records.
pub const DDENV_CLASS_STORAGE: u8 = 2;
/// `DeviceType::Input` records.
pub const DDENV_CLASS_INPUT: u8 = 3;
/// `DeviceType::Network` records.
pub const DDENV_CLASS_NETWORK: u8 = 4;
/// `DeviceType::Serial` records.
pub const DDENV_CLASS_SERIAL: u8 = 5;
/// `DeviceType::Generic(tag)` records — `class_tag` carries the tag.
pub const DDENV_CLASS_GENERIC: u8 = 6;

// ── A-38-1 (DQ-38-3(a)): claim-mint chunk enumeration ──────────────
// The single definition the kernel's claim plan, the DDENV
// occupancy writer, and every cap-slot consumer share — a window's
// mint count is THIS count, never a re-derived page count.

/// The admitted `IoMem` chunk granules, descending — one per
/// second-level leaf size: 1 GiB PDPTE-PS (30), 2 MiB PD-PS (21),
/// 4 KiB PT leaf (12). The claim mints the maximal *admitted*
/// aligned chunk of a declared window at every offset: an offset
/// whose true maximal power-of-two alignment exceeds the set is
/// covered by the largest smaller member (a 128 KiB window mints
/// per-page, its 2 MiB alignment never holding); an offset below the
/// smallest member's alignment degrades to page chunks honestly —
/// never a `size_bits` outside {12, 21, 30}, never a silent
/// coalescing.
pub const IOMEM_CHUNK_SIZE_BITS: [u8; 3] = [30, 21, 12];

/// The chunk size a window offset admits: the greatest member of
/// [`IOMEM_CHUNK_SIZE_BITS`] that divides `phys` and fits
/// `remaining` bytes. Declared windows are 4 KiB-aligned and
/// page-long (`MmioWindow`'s contract), so the `12` fallback is the
/// floor, not an error path.
pub const fn iomem_chunk_size_bits(phys: u64, remaining: u64) -> u8 {
    // corr-w25-shared (F-SHR-4): a phys off the 4 KiB grid is
    // refused, not floored — the `12` fallback was only ever honest
    // under `window_mintable`'s alignment gate, which in-crate
    // callers run first. On the pub boundary the fn defends itself.
    assert!(phys % 4096 == 0, "iomem_chunk_size_bits: phys off the 4KiB grid");
    let mut i = 0usize;
    while i < IOMEM_CHUNK_SIZE_BITS.len() {
        let bits = IOMEM_CHUNK_SIZE_BITS[i];
        if remaining >> bits != 0 && phys & ((1u64 << bits) - 1) == 0 {
            return bits;
        }
        i += 1;
    }
    12
}

/// The number of `IoMem` chunk caps a window's maximal admitted
/// decomposition mints — [`DdenvMmio::chunk_count`] and the claim
/// plan's mint budget count the same enumerator.
pub const fn window_chunk_count(phys: u64, len: u64) -> u64 {
    let mut count = 0u64;
    let mut cursor = 0u64;
    while cursor < len {
        // corr-w25-shared (F-SHR-4): the walk's own bound is checked —
        // `phys + cursor` wrapped unchecked before, so a raw record
        // span at the u64 edge minted a wrapped count. The cursor
        // advance is checked too: it can never leave the walk's grid.
        let at = match phys.checked_add(cursor) {
            Some(v) => v,
            None => panic!("window_chunk_count: phys + cursor wraps"),
        };
        let bits = iomem_chunk_size_bits(at, len - cursor);
        count += 1;
        cursor = match cursor.checked_add(1u64 << bits) {
            Some(v) => v,
            None => panic!("window_chunk_count: cursor wraps"),
        };
    }
    count
}

/// §2.2 window length a claim installs for a device record: one IoMem
/// cap per A-38-1 CHUNK of each declared MMIO window (33.3 minted
/// per-page, 38.1 lifted to maximal {12,21,30} chunks) + `irq_count`
/// Interrupt singletons + one DEVICE_DMA authority iff `has_dma_scope`
/// (the effective verdict — declared ∧ covered, A-M38-2 row 13)
/// + the device handle. `mmio` is the record's declared window list
/// (`mmio[0..mmio_count]`); each window contributes
/// [`window_chunk_count`] slots. Namespace-2 (authority-record)
/// claims always install exactly one slot — the grant cap — computed
/// by the caller, not here. Saturates rather than wraps: an
/// over-`u16` program can never alias a small claim window.
pub const fn device_window_len(mmio: &[crate::inventory::InvMmio], irq_count: u8, has_dma_scope: bool) -> u16 {
    let mut slots = irq_count as u16 + has_dma_scope as u16 + 1;
    let mut i = 0usize;
    while i < mmio.len() {
        let chunks = window_chunk_count(mmio[i].phys, mmio[i].len);
        let chunks16 = if chunks > u16::MAX as u64 {
            u16::MAX
        } else {
            chunks as u16
        };
        slots = slots.saturating_add(chunks16);
        i += 1;
    }
    slots
}

// ── A-M38-2: corroborate-vs-mint precondition single-source ────────
// The claim mint's structural record preconditions, published here so
// the inventory's corroborate path (`InventoryPage::resolve`) refuses
// exactly the record shapes `SYS_DEVICE_CLAIM`'s install plan refuses:
// a page entry can never corroborate a claim the mint cannot complete.

/// The claim mint's IoMem-chunk budget per claim — the kernel's
/// `MAX_CLAIM_IOMEM_MINTS` names this value. A record whose declared
/// windows decompose to more chunk caps than the budget is terminally
/// unsatisfiable: refused whole by both sides, never truncated.
pub const CLAIM_IOMEM_MINT_BUDGET: u64 = 192;

/// The claim-mint precondition for one declared window (A-M38-2):
/// nonzero length, 4 KiB-aligned base and length, and a
/// non-overflowing extent — the shape `MmioWindow` construction
/// guarantees and the mint plan belts per window. A window that fails
/// here can never produce an `IoMem` cap.
#[must_use]
pub const fn window_mintable(phys: u64, len: u64) -> bool {
    len != 0 && phys % 4096 == 0 && len % 4096 == 0 && phys.checked_add(len).is_some()
}

/// The claim mint's record precondition over the published inventory
/// shape (A-M38-2): the declared counts must name published entries —
/// `mmio_count` inside `mmio`'s bound (never clamped — a count beyond
/// the array corroborates nothing) and `irq_count` inside
/// [`DDENV_MAX_IRQ`] — every declared window must satisfy
/// [`window_mintable`], and the window set's total chunk mints must
/// fit [`CLAIM_IOMEM_MINT_BUDGET`] (the mint refuses mid-plan past it,
/// leaving a half-installed window otherwise). Coverage is not a
/// structural gate: `has_dma_scope` itself carries the effective
/// verdict — the fill joins `dma_scope_installable` before publishing
/// (A-M38-2 row 13, consumed at `impl/w10-ddenv-effective-scope`).
#[must_use]
pub const fn mint_precondition(
    mmio: &[crate::inventory::InvMmio],
    mmio_count: u8,
    irq_count: u8,
) -> bool {
    let mmio_n = mmio_count as usize;
    if mmio_n > mmio.len() || mmio_n > DDENV_MAX_MMIO {
        return false;
    }
    if irq_count as usize > DDENV_MAX_IRQ {
        return false;
    }
    let mut mints = 0u64;
    let mut i = 0usize;
    while i < mmio_n {
        let w = &mmio[i];
        if !window_mintable(w.phys, w.len) {
            return false;
        }
        mints += window_chunk_count(w.phys, w.len);
        if mints > CLAIM_IOMEM_MINT_BUDGET {
            return false;
        }
        i += 1;
    }
    true
}

/// One claimed MMIO window (§2.2 + A-38-1: one `IoMem` cap per
/// admitted CHUNK of the window — `cap_slot` names the first chunk's
/// slot and the run occupies `chunk_count` consecutive slots).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdenvMmio {
    /// Physical base of the window, exact from the inventory record.
    pub phys_base: u64,
    /// Window length in bytes.
    pub len: u64,
    /// Child-root slot the window's FIRST `IoMem` chunk cap was
    /// installed at.
    pub cap_slot: u16,
    /// Number of `IoMem` chunk caps the window occupies —
    /// [`window_chunk_count`] of `(phys_base, len)`.
    pub chunk_count: u16,
    pub _reserved: [u8; 4],
}

/// One claimed IRQ singleton (§2.2: one `Interrupt` cap per declared ISA
/// line; MSI/MSI-X sources install no cap — §5 deferral).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdenvIrq {
    /// The declared ISA line.
    pub line: u16,
    /// Child-root slot the singleton `Interrupt` cap was installed at.
    pub cap_slot: u16,
    pub _reserved: u32,
}

/// One claimed target — a device record (namespace 0/1) or an authority
/// record (namespace 2). For namespace-2 claims the window is a single
/// `Authority` cap: `handle_slot` names it, `grant_class` names its
/// grant class, and the resource arrays are empty.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdenvDevice {
    /// Record identifier inside `namespace` (PCI-BDF packed
    /// `bus<<16|dev<<11|fn<<8` for namespace 0; the platform/authority
    /// record id otherwise).
    pub device_id: u64,
    /// The claim generation the installed caps and ownership record
    /// share (`SYS_DEVICE_CLAIM` RDX return).
    pub claim_generation: u32,
    /// Claim namespace — `DEVICE_NS_*` (0=PCI-BDF, 1=platform, 2=authority).
    pub namespace: u8,
    /// `DDENV_CLASS_*` device class, or `DDENV_CLASS_AUTHORITY`.
    pub class: u8,
    /// `CLAIM_ACCESS_*` the claim was issued under.
    pub access: u8,
    /// `AUTHORITY_GRANT_*` when `class == DDENV_CLASS_AUTHORITY`; 0
    /// otherwise.
    pub grant_class: u8,
    /// Number of valid `mmio` entries.
    pub mmio_count: u8,
    /// Number of valid `irq` entries.
    pub irq_count: u8,
    /// `DeviceType::Generic` tag when `class == DDENV_CLASS_GENERIC`;
    /// 0 otherwise.
    pub class_tag: u16,
    /// Child-root slot of the `DEVICE_DMA` authority cap, or
    /// [`DDENV_SLOT_NONE`] when no authority installs (no effective
    /// DMA scope — declared but uncovered PCI records publish none).
    pub dma_authority_slot: u16,
    /// Child-root slot of the pure `VirtioDevice` handle for device
    /// claims; of the `Authority` grant cap for namespace-2 claims;
    /// [`DDENV_SLOT_NONE`] when neither was installed.
    pub handle_slot: u16,
    /// Declared MMIO windows, `mmio[0..mmio_count]` valid.
    pub mmio: [DdenvMmio; DDENV_MAX_MMIO],
    /// Claimed IRQ singletons, `irq[0..irq_count]` valid.
    pub irq: [DdenvIrq; DDENV_MAX_IRQ],
}

/// The environment block — one read-only page at [`DDENV_MAP_VADDR`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ddenv {
    /// [`DDENV_MAGIC`].
    pub magic: u32,
    /// [`DDENV_VERSION`].
    pub version: u32,
    /// Number of valid `devices` entries (≤ [`DDENV_MAX_DEVICES`]).
    pub device_count: u32,
    pub _reserved: u32,
    /// Claimed targets in spawn-declaration order.
    pub devices: [DdenvDevice; DDENV_MAX_DEVICES],
    /// Track U Wave B1 (SPAWN-RUNV / DDENV v3): the argv/envp the
    /// spawn door staged for this domain. Always present on a v3
    /// page — `argc == envc == 0` is the no-argv record (RUN spawns,
    /// claim domains); a SPAWN_OP_RUNV spawn fills it verbatim.
    pub args: DdenvArgs,
}

// ── DDENV v3 args block (Track U Wave B1 — SPAWN-RUNV) ────────────
//
// The argv/envp a `SPAWN_OP_RUNV` staged for the spawned domain,
// delivered through the channel the domain already reads (the DDENV
// page at arg0) — never a parallel side-channel. The wire bounds are
// the spawn contract's own (`SPAWN_ARGV_MAX`/`SPAWN_ENVP_MAX`/
// `SPAWN_ARG_BYTES`); every field is a fixed 32-byte NUL-terminated
// bounded string, zero-padded past the text.

/// The v3 args block — `argc`/`envc` are the populated counts; argv
/// entries land in `argv[0..argc]` (argv[0] = the program name,
/// POSIX convention), envp in `envp[0..envc]` (`NAME=value`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdenvArgs {
    /// [`DDENV_ARGS_MAGIC`].
    pub magic: u32,
    /// [`DDENV_ARGS_VERSION`].
    pub version: u32,
    /// Populated argv entries (≤ `crate::spawn_contract::SPAWN_ARGV_MAX`).
    pub argc: u32,
    /// Populated envp entries (≤ `crate::spawn_contract::SPAWN_ENVP_MAX`).
    pub envc: u32,
    /// Fixed-width NUL-terminated argv fields — `argv[0]` is the
    /// program name.
    pub argv: [[u8; crate::spawn_contract::SPAWN_ARG_BYTES]; crate::spawn_contract::SPAWN_ARGV_MAX],
    /// Fixed-width NUL-terminated envp fields — each `NAME=value`.
    pub envp: [[u8; crate::spawn_contract::SPAWN_ARG_BYTES]; crate::spawn_contract::SPAWN_ENVP_MAX],
}

/// Read one fixed-width entry field as a `str` — text runs to the
/// first NUL (`None` on a field that isn't UTF-8 before it).
fn field_str(field: &[u8; crate::spawn_contract::SPAWN_ARG_BYTES]) -> Option<&str> {
    let len = field
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(crate::spawn_contract::SPAWN_ARG_BYTES);
    core::str::from_utf8(&field[..len]).ok()
}

impl DdenvArgs {
    /// A stamped-but-empty block — `argc`/`envc` zero. Every v3 page
    /// carries this block; a RUN or claim spawn's zero counts are
    /// the honest no-argv record, not a missing field.
    pub const fn new() -> Self {
        Self {
            magic: DDENV_ARGS_MAGIC,
            version: DDENV_ARGS_VERSION,
            argc: 0,
            envc: 0,
            argv: [[0; crate::spawn_contract::SPAWN_ARG_BYTES]; crate::spawn_contract::SPAWN_ARGV_MAX],
            envp: [[0; crate::spawn_contract::SPAWN_ARG_BYTES]; crate::spawn_contract::SPAWN_ENVP_MAX],
        }
    }

    /// `argv[i]` — `None` past `argc` (a corrupt or v2-shaped page
    /// reads `None`, never a panic). argv[0] is the program name.
    pub fn arg(&self, i: u32) -> Option<&str> {
        if i >= self.argc {
            return None;
        }
        field_str(self.argv.get(i as usize)?)
    }

    /// `envp[i]` — `None` past `envc`.
    pub fn env(&self, i: u32) -> Option<&str> {
        if i >= self.envc {
            return None;
        }
        field_str(self.envp.get(i as usize)?)
    }
}

impl Default for DdenvArgs {
    fn default() -> Self {
        Self::new()
    }
}

impl DdenvMmio {
    const EMPTY: Self = Self {
        phys_base: 0,
        len: 0,
        cap_slot: DDENV_SLOT_NONE,
        chunk_count: 0,
        _reserved: [0; 4],
    };
}

impl DdenvIrq {
    const EMPTY: Self = Self {
        line: 0,
        cap_slot: DDENV_SLOT_NONE,
        _reserved: 0,
    };
}

impl DdenvDevice {
    const EMPTY: Self = Self {
        device_id: 0,
        claim_generation: 0,
        namespace: 0,
        class: 0,
        access: 0,
        grant_class: 0,
        mmio_count: 0,
        irq_count: 0,
        class_tag: 0,
        dma_authority_slot: DDENV_SLOT_NONE,
        handle_slot: DDENV_SLOT_NONE,
        mmio: [DdenvMmio::EMPTY; DDENV_MAX_MMIO],
        irq: [DdenvIrq::EMPTY; DDENV_MAX_IRQ],
    };
}

impl Ddenv {
    /// A zeroed block with the header stamped — the author fills
    /// `device_count` and the entries.
    pub const fn new() -> Self {
        Self {
            magic: DDENV_MAGIC,
            version: DDENV_VERSION,
            device_count: 0,
            _reserved: 0,
            devices: [DdenvDevice::EMPTY; DDENV_MAX_DEVICES],
            // v3: the args block is always stamped — the spawned
            // domain can tell a stamped-empty argv from a pre-v3
            // page by the header version it already checks.
            args: DdenvArgs::new(),
        }
    }
}

impl Default for Ddenv {
    fn default() -> Self {
        Self::new()
    }
}

impl Ddenv {
    /// Write `devices[i]` corroborating a successful claim — every
    /// `cap_slot` names the slot the claim actually installed (§2.2
    /// window order: MMIO caps at `base+0..n`, IRQ singletons next,
    /// the DEVICE_DMA authority when the record's effective
    /// `has_dma_scope` bit is set, the handle last). For
    /// `ResolvedClaim::Authority` the window is the
    /// single grant cap and `handle_slot` names it.
    ///
    /// `i` must be `< DDENV_MAX_DEVICES` and `resolved` must have come
    /// from `page` — mismatched inputs are a caller bug.
    pub fn corroborate(
        &mut self,
        i: usize,
        page: &crate::inventory::InventoryPage,
        resolved: crate::inventory::ResolvedClaim,
        namespace: u8,
        record_id: u64,
        class: u8,
        access: u8,
        base_slot: u16,
        generation: u32,
    ) {
        let entry = &mut self.devices[i];
        *entry = DdenvDevice::EMPTY;
        entry.device_id = record_id;
        entry.namespace = namespace;
        entry.class = class;
        entry.access = access;
        entry.claim_generation = generation;
        match resolved {
            crate::inventory::ResolvedClaim::Authority { index } => {
                let rec = &page.authorities[index];
                entry.grant_class = rec.grant_class;
                entry.handle_slot = base_slot;
            }
            crate::inventory::ResolvedClaim::Device { index, .. } => {
                let rec = &page.devices[index];
                entry.class_tag = rec.class_tag;
                // a-shared-corr (F-SHARED-1-6): the declared counts can
                // exceed either array's bound — clamp to BOTH bounds
                // (the inventory.rs:269 shape) and publish the CLAMPED
                // counts so a corrupt record count never reaches a
                // panic index on write or read.
                let mmio_n = (rec.mmio_count as usize)
                    .min(rec.mmio.len())
                    .min(DDENV_MAX_MMIO);
                let irq_n = (rec.irq_count as usize)
                    .min(rec.irq_lines.len())
                    .min(DDENV_MAX_IRQ);
                entry.mmio_count = mmio_n as u8;
                entry.irq_count = irq_n as u8;
                let mut slot = base_slot;
                // corr-w25-shared (F-SHR-5): the whole slot run is
                // refused on the u16 ceiling, never saturated — the
                // old saturating advance stamped 0xFFFF
                // (DDENV_SLOT_NONE, "not installed") into live cap
                // fields or aliased two caps onto one index once
                // `base_slot + chunks` crossed the ceiling. Every
                // step is checked; a run that cannot land whole
                // installs nothing (the entry keeps EMPTY's
                // none-sentinel fields under zeroed counts).
                let refuse = |e: &mut DdenvDevice| {
                    e.mmio_count = 0;
                    e.irq_count = 0;
                };
                for (j, window) in rec.mmio[..mmio_n].iter().enumerate() {
                    // A-38-1: the claim installs one IoMem cap per
                    // admitted CHUNK of the window — the entry's
                    // cap_slot is the first chunk's slot and the run
                    // extends `chunk_count` slots; the next resource
                    // lands after the whole run.
                    let chunks = window_chunk_count(window.phys, window.len);
                    let chunk_count = u16::try_from(chunks).unwrap_or(u16::MAX);
                    if slot == DDENV_SLOT_NONE {
                        refuse(entry);
                        return;
                    }
                    entry.mmio[j] = DdenvMmio {
                        phys_base: window.phys,
                        len: window.len,
                        cap_slot: slot,
                        chunk_count,
                        _reserved: [0; 4],
                    };
                    let Some(next) = slot.checked_add(chunk_count) else {
                        refuse(entry);
                        return;
                    };
                    slot = next;
                }
                for (k, &line) in rec.irq_lines[..irq_n].iter().enumerate() {
                    if slot == DDENV_SLOT_NONE {
                        refuse(entry);
                        return;
                    }
                    entry.irq[k] = DdenvIrq {
                        line,
                        cap_slot: slot,
                        _reserved: 0,
                    };
                    let Some(next) = slot.checked_add(1) else {
                        refuse(entry);
                        return;
                    };
                    slot = next;
                }
                if rec.has_dma_scope != 0 {
                    if slot == DDENV_SLOT_NONE {
                        refuse(entry);
                        return;
                    }
                    entry.dma_authority_slot = slot;
                    let Some(next) = slot.checked_add(1) else {
                        refuse(entry);
                        return;
                    };
                    slot = next;
                }
                if slot == DDENV_SLOT_NONE {
                    refuse(entry);
                    return;
                }
                entry.handle_slot = slot;
            }
        }
    }
}

// Frozen-layout pins — the page must fit and every offset must be the
// contract the readers' (driver-side) decode assumes.
const _: () = assert!(core::mem::size_of::<DdenvMmio>() == 24);
const _: () = assert!(core::mem::size_of::<DdenvIrq>() == 8);
const _: () = assert!(core::mem::size_of::<DdenvDevice>() == 136);
const _: () = assert!(core::mem::size_of::<DdenvArgs>() == 16 + 512);
const _: () = assert!(core::mem::size_of::<Ddenv>() == 16 + 8 * 136 + 528);
const _: () = assert!(core::mem::size_of::<Ddenv>() <= 4096);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_offsets_are_frozen() {
        // v3: `Ddenv` = header (16) + devices (8×136) + args (528).
        assert_eq!(core::mem::size_of::<DdenvArgs>(), 528);
        assert_eq!(core::mem::size_of::<Ddenv>(), 1632);
        assert_eq!(core::mem::align_of::<Ddenv>(), 8);
        assert_eq!(DDENV_MAP_VADDR & 0xFFF, 0);
        assert!(DDENV_MAP_VADDR < 0x0000_7FFF_FFFF_FFFF);
    }

    #[test]
    fn window_len_matches_install_order() {
        let one = [crate::inventory::InvMmio {
            phys: 0xFE80_0000,
            len: 0x1000,
        }];
        // TCG test device: 1 page of MMIO + 1 IRQ + no DMA + handle = 3.
        assert_eq!(device_window_len(&one, 1, false), 3);
        // Framebuffer: 1 page of MMIO + handle.
        assert_eq!(device_window_len(&one, 0, false), 2);
        // Multi-page (33.3): one 4-page window = 4 IoMem caps.
        let four_page = [crate::inventory::InvMmio {
            phys: 0xFE80_0000,
            len: 0x4000,
        }];
        assert_eq!(device_window_len(&four_page, 0, false), 5);
        // Worst case: 4 windows of 1 page + 2 IRQ + DMA + handle = 8.
        let four = [crate::inventory::InvMmio {
            phys: 0xFE80_0000,
            len: 0x1000,
        }; 4];
        assert_eq!(device_window_len(&four, 2, true), 8);
    }

    fn sample_page() -> crate::inventory::InventoryPage {
        let mut page = crate::inventory::InventoryPage::new();
        page.devices[0] = crate::inventory::InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            mmio_count: 1,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [
                crate::inventory::InvMmio {
                    phys: 0xFE80_0000,
                    len: 0x1000,
                },
                crate::inventory::InvMmio { phys: 0, len: 0 },
                crate::inventory::InvMmio { phys: 0, len: 0 },
                crate::inventory::InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [11, 0],
            overflow: 0,
        };
        page.device_count = 1;
        page.authorities[0] = crate::inventory::InvAuthority {
            record_id: 0,
            grant_class: 1,
            _reserved: [0; 7],
        };
        page.authority_count = 1;
        page
    }

    #[test]
    fn corroborate_device_names_installed_slots() {
        let page = sample_page();
        let res = page
            .resolve(1, 0, DDENV_CLASS_GENERIC, 0x10)
            .unwrap();
        let mut env = Ddenv::new();
        env.device_count = 1;
        env.corroborate(
            0,
            &page,
            res,
            1,
            0,
            DDENV_CLASS_GENERIC,
            0,
            64,
            7,
        );
        let d = &env.devices[0];
        assert_eq!(d.device_id, 0);
        assert_eq!(d.namespace, 1);
        assert_eq!(d.class, DDENV_CLASS_GENERIC);
        assert_eq!(d.claim_generation, 7);
        assert_eq!(d.mmio_count, 1);
        assert_eq!(d.mmio[0].phys_base, 0xFE80_0000);
        assert_eq!(d.mmio[0].len, 0x1000);
        assert_eq!(d.mmio[0].cap_slot, 64);
        assert_eq!(d.irq_count, 1);
        assert_eq!(d.irq[0].line, 11);
        assert_eq!(d.irq[0].cap_slot, 65);
        assert_eq!(d.dma_authority_slot, DDENV_SLOT_NONE);
        assert_eq!(d.handle_slot, 66);
    }

    #[test]
    fn corroborate_dma_device_places_authority_before_handle() {
        let mut page = sample_page();
        page.devices[0].has_dma_scope = 1;
        let res = page
            .resolve(1, 0, DDENV_CLASS_GENERIC, 0x10)
            .unwrap();
        assert_eq!(
            res,
            crate::inventory::ResolvedClaim::Device {
                index: 0,
                window_len: 4
            }
        );
        let mut env = Ddenv::new();
        env.corroborate(0, &page, res, 1, 0, DDENV_CLASS_GENERIC, 0, 64, 1);
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, 66);
        assert_eq!(d.handle_slot, 67);
    }

    #[test]
    fn corroborate_authority_claim_names_single_slot() {
        let page = sample_page();
        let res = page
            .resolve(2, 0, DDENV_CLASS_AUTHORITY, 1)
            .unwrap();
        let mut env = Ddenv::new();
        env.corroborate(0, &page, res, 2, 0, DDENV_CLASS_AUTHORITY, 0, 32, 3);
        let d = &env.devices[0];
        assert_eq!(d.namespace, 2);
        assert_eq!(d.class, DDENV_CLASS_AUTHORITY);
        assert_eq!(d.grant_class, 1);
        assert_eq!(d.claim_generation, 3);
        // The window is exactly the grant cap — no fabricated device
        // resources.
        assert_eq!(d.handle_slot, 32);
        assert_eq!(d.mmio_count, 0);
        assert_eq!(d.irq_count, 0);
        assert_eq!(d.dma_authority_slot, DDENV_SLOT_NONE);
    }
}
